use std::collections::BTreeMap;

use crate::config::FocusSettings;
use crate::store::{Checkin, OpenPlannedTask, SkipReason, Slot, Status, Store};
use crate::style::Style;

const SECONDS_PER_DAY: i64 = 86_400;
const HISTORY_DAYS: i64 = 14;
const BURNOUT_DAYS: i64 = 7;
const LOW_SCORE: u8 = 2;
const BURNOUT_CHECKIN_DAYS: usize = 3;
const MIN_CALIBRATION_SAMPLES: usize = 3;
const MIN_SAME_SKIPS: usize = 2;
const MAX_NOTES: usize = 3;
const LOW_DAY_COUNT: usize = 2;

const EMPTY: &str = "Nothing planned for today. Add tasks with coach add, then run coach plan.";
const BURNOUT_NOTE: &str = "Energy has been low for a few days. Today is a light day: one task is plenty, and rest counts too.";
const NO_CHECKIN_NOTE: &str = "No check-in yet today. coach morning takes under a minute.";

/// The day number of `unix` in the owner's day: UTC shifted by the configured offset.
pub fn day_number(unix: i64, utc_offset_minutes: i32) -> i64 {
    (unix + i64::from(utc_offset_minutes) * 60).div_euclid(SECONDS_PER_DAY)
}

/// The unix time at which the owner's day `day` starts.
pub fn day_start(day: i64, utc_offset_minutes: i32) -> i64 {
    day * SECONDS_PER_DAY - i64::from(utc_offset_minutes) * 60
}

/// The first day of the 14-day window that ends on `now_day`.
pub fn history_start(now_day: i64) -> i64 {
    now_day - (HISTORY_DAYS - 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    /// Day 0 is Thursday 1970-01-01.
    pub fn of_day(day: i64) -> Self {
        match (day + 3).rem_euclid(7) {
            0 => Weekday::Mon,
            1 => Weekday::Tue,
            2 => Weekday::Wed,
            3 => Weekday::Thu,
            4 => Weekday::Fri,
            5 => Weekday::Sat,
            _ => Weekday::Sun,
        }
    }

    fn is_weekend(self) -> bool {
        matches!(self, Weekday::Sat | Weekday::Sun)
    }

    fn allows(self, slot: Slot) -> bool {
        match slot {
            Slot::Work => !self.is_weekend(),
            Slot::After => true,
            Slot::Weekend => self.is_weekend(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckinDay {
    pub day: i64,
    pub sleep: u8,
    pub energy: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    pub status: Status,
    pub skip_reason: Option<SkipReason>,
    pub estimate_min: Option<i64>,
    pub actual_min: Option<i64>,
    pub day: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickInput {
    pub now_day: i64,
    pub weekday: Weekday,
    pub config: FocusSettings,
    pub today_checkin: Option<CheckinDay>,
    pub recent_checkins: Vec<CheckinDay>,
    pub open_tasks: Vec<OpenPlannedTask>,
    pub waiting_for_plan: usize,
    pub closed: Vec<Closed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub id: i64,
    pub text: String,
    pub first_step: String,
    pub estimate_min: i64,
    pub usual_min: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    Burnout,
    NoCheckin,
    SkipHint(SkipReason),
    WaitingForPlan(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focus {
    pub picks: Vec<Pick>,
    pub notes: Vec<Note>,
}

/// True when the last three check-in days all had low energy and skips are at least completions.
fn is_burnout(checkins: &[&CheckinDay], closed: &[&Closed], now_day: i64) -> bool {
    let mut latest_per_day: BTreeMap<i64, u8> = BTreeMap::new();
    for c in checkins {
        latest_per_day.insert(c.day, c.energy);
    }
    let last_days: Vec<u8> = latest_per_day
        .values()
        .rev()
        .take(BURNOUT_CHECKIN_DAYS)
        .copied()
        .collect();
    let low_energy =
        last_days.len() == BURNOUT_CHECKIN_DAYS && last_days.iter().all(|e| *e <= LOW_SCORE);
    let first_day = now_day - (BURNOUT_DAYS - 1);
    let count = |status| {
        closed
            .iter()
            .filter(|c| c.status == status && c.day >= first_day)
            .count()
    };
    low_energy && count(Status::Skipped) >= count(Status::Done)
}

/// The median of actual/estimate over done tasks, or `None` with too few samples.
fn median_ratio(closed: &[&Closed]) -> Option<f64> {
    let mut ratios: Vec<f64> = closed
        .iter()
        .filter(|c| c.status == Status::Done)
        .filter_map(|c| match (c.estimate_min, c.actual_min) {
            (Some(e), Some(a)) if e > 0 && a > 0 => Some(a as f64 / e as f64),
            _ => None,
        })
        .collect();
    if ratios.len() < MIN_CALIBRATION_SAMPLES {
        return None;
    }
    ratios.sort_by(f64::total_cmp);
    let mid = ratios.len() / 2;
    Some(if ratios.len() % 2 == 1 {
        ratios[mid]
    } else {
        (ratios[mid - 1] + ratios[mid]) / 2.0
    })
}

/// The minutes the owner usually needs, when that differs from `estimate` by a quarter or more.
fn usual_minutes(estimate: i64, ratio: Option<f64>) -> Option<i64> {
    let usual = (estimate as f64 * ratio?).round() as i64;
    ((usual - estimate).abs() * 4 >= estimate).then_some(usual)
}

fn skip_hint(closed: &[&Closed]) -> Option<SkipReason> {
    let mut best: Option<(SkipReason, usize)> = None;
    for reason in SkipReason::ALL {
        let n = closed
            .iter()
            .filter(|c| c.status == Status::Skipped && c.skip_reason == Some(reason))
            .count();
        if n >= MIN_SAME_SKIPS && best.is_none_or(|(_, top)| n > top) {
            best = Some((reason, n));
        }
    }
    best.map(|(reason, _)| reason)
        .filter(|r| *r != SkipReason::Other)
}

/// Reads everything `pick` needs from the store.
pub fn gather(
    store: &Store,
    now_unix: i64,
    config: FocusSettings,
    group: Option<&str>,
) -> Result<PickInput, String> {
    let offset = config.utc_offset_minutes;
    let now_day = day_number(now_unix, offset);
    let since = day_start(history_start(now_day), offset);
    let to_day = |unix| day_number(unix, offset);
    let summary = |c: &Checkin| CheckinDay {
        day: to_day(c.created_at),
        sleep: c.entry.sleep.get(),
        energy: c.entry.energy.get(),
    };
    let closed = store
        .closed_since(since)?
        .into_iter()
        .map(|c| Closed {
            status: c.status,
            skip_reason: c.skip_reason,
            estimate_min: c.estimate_min,
            actual_min: c.actual_min,
            day: to_day(c.closed_at),
        })
        .collect();
    Ok(PickInput {
        now_day,
        weekday: Weekday::of_day(now_day),
        config,
        today_checkin: store
            .latest_checkin()?
            .map(|c| summary(&c))
            .filter(|c| c.day == now_day),
        recent_checkins: store.checkins_since(since)?.iter().map(summary).collect(),
        open_tasks: store.open_planned_tasks_with_first_step(group)?,
        waiting_for_plan: store.unplanned(group)?.len(),
        closed,
    })
}

/// Chooses today's focus. Pure: everything it reads is in `input`.
pub fn pick(input: &PickInput) -> Focus {
    let first_day = history_start(input.now_day);
    let in_window = |day: i64| (first_day..=input.now_day).contains(&day);
    let checkins: Vec<&CheckinDay> = input
        .recent_checkins
        .iter()
        .filter(|c| in_window(c.day))
        .collect();
    let closed: Vec<&Closed> = input.closed.iter().filter(|c| in_window(c.day)).collect();

    let burnout = is_burnout(&checkins, &closed, input.now_day);
    let low_day = input
        .today_checkin
        .is_some_and(|c| c.energy <= LOW_SCORE || c.sleep <= LOW_SCORE);
    let limit = input.config.focus_count;
    let count = if burnout {
        1
    } else if low_day {
        limit.min(LOW_DAY_COUNT)
    } else {
        limit
    };
    let light = burnout || low_day;

    let mut eligible: Vec<&OpenPlannedTask> = input
        .open_tasks
        .iter()
        .filter(|t| input.weekday.allows(t.slot))
        .collect();
    eligible.sort_by_key(|t| {
        if light {
            (t.estimate_min, t.priority, t.id)
        } else {
            (t.priority, t.estimate_min, t.id)
        }
    });

    let ratio = median_ratio(&closed);
    let picks: Vec<Pick> = eligible
        .into_iter()
        .take(count)
        .map(|t| Pick {
            id: t.id,
            text: t.text.clone(),
            first_step: t.first_step.clone(),
            estimate_min: t.estimate_min,
            usual_min: usual_minutes(t.estimate_min, ratio),
        })
        .collect();

    let notes = if picks.is_empty() {
        Vec::new()
    } else {
        notes(input, burnout, &closed)
    };
    Focus { picks, notes }
}

fn notes(input: &PickInput, burnout: bool, closed: &[&Closed]) -> Vec<Note> {
    [
        burnout.then_some(Note::Burnout),
        input.today_checkin.is_none().then_some(Note::NoCheckin),
        skip_hint(closed).map(Note::SkipHint),
        (input.waiting_for_plan > 0).then_some(Note::WaitingForPlan(input.waiting_for_plan)),
    ]
    .into_iter()
    .flatten()
    .take(MAX_NOTES)
    .collect()
}

impl Note {
    fn text(self) -> String {
        match self {
            Note::Burnout => BURNOUT_NOTE.to_string(),
            Note::NoCheckin => NO_CHECKIN_NOTE.to_string(),
            Note::SkipHint(reason) => skip_hint_text(reason).to_string(),
            Note::WaitingForPlan(1) => "1 task is waiting for coach plan".to_string(),
            Note::WaitingForPlan(n) => format!("{n} tasks are waiting for coach plan"),
        }
    }
}

fn skip_hint_text(reason: SkipReason) -> &'static str {
    match reason {
        SkipReason::Frozen => {
            "Tasks have felt heavy lately. Aim for \"good enough\" and stop after 10 minutes."
        }
        SkipReason::CantStart => {
            "Starting has been hard lately. Today's first steps are the smallest ones; do just step 1."
        }
        SkipReason::Distracted => {
            "Other things have pulled at you. Try one 10-minute chunk, ideally with someone nearby (body doubling)."
        }
        SkipReason::LowEnergy => {
            "Energy has been low lately. Check sleep and water, and keep the day light."
        }
        SkipReason::NoTime => {
            "Time has been tight lately. Pick one task and protect 15 minutes for it."
        }
        SkipReason::Other => "",
    }
}

fn estimate_text(pick: &Pick) -> String {
    match pick.usual_min {
        Some(usual) => format!(
            "~{} min (you often need about {usual} min)",
            pick.estimate_min
        ),
        None => format!("~{} min", pick.estimate_min),
    }
}

pub fn render(focus: &Focus, style: &Style) -> String {
    let mut blocks: Vec<String> = Vec::new();
    if focus.picks.is_empty() {
        blocks.push(EMPTY.to_string());
    } else {
        blocks.push(style.heading(&format!("Today's focus ({})", focus.picks.len())));
        blocks.extend(focus.picks.iter().map(|p| {
            format!(
                "{}  {}\n  {} {}\n  {}",
                style.id(&p.id.to_string()),
                p.text,
                style.hint("first step:"),
                p.first_step,
                style.meta(&estimate_text(p))
            )
        }));
    }
    if !focus.notes.is_empty() {
        let notes: Vec<String> = focus.notes.iter().map(|n| style.note(&n.text())).collect();
        blocks.push(notes.join("\n"));
    }
    blocks.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Slot;

    const MON: i64 = 10_959;

    fn weekday(offset: i64) -> Weekday {
        [
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
            Weekday::Sat,
            Weekday::Sun,
        ][usize::try_from(offset).unwrap()]
    }

    fn task(id: i64, slot: Slot, priority: i64, estimate: i64) -> OpenPlannedTask {
        OpenPlannedTask {
            id,
            text: format!("task {id}"),
            slot,
            priority,
            estimate_min: estimate,
            first_step: format!("step {id}"),
        }
    }

    fn checkin(day: i64, sleep: u8, energy: u8) -> CheckinDay {
        CheckinDay { day, sleep, energy }
    }

    fn done(day: i64, estimate: Option<i64>, actual: Option<i64>) -> Closed {
        Closed {
            status: Status::Done,
            skip_reason: None,
            estimate_min: estimate,
            actual_min: actual,
            day,
        }
    }

    fn skipped(day: i64, reason: SkipReason) -> Closed {
        Closed {
            status: Status::Skipped,
            skip_reason: Some(reason),
            estimate_min: None,
            actual_min: None,
            day,
        }
    }

    fn input(tasks: Vec<OpenPlannedTask>) -> PickInput {
        PickInput {
            now_day: MON,
            weekday: Weekday::Mon,
            config: FocusSettings {
                utc_offset_minutes: 0,
                focus_count: 3,
            },
            today_checkin: Some(checkin(MON, 3, 3)),
            recent_checkins: vec![checkin(MON, 3, 3)],
            open_tasks: tasks,
            waiting_for_plan: 0,
            closed: Vec::new(),
        }
    }

    fn five() -> Vec<OpenPlannedTask> {
        (1..=5).map(|id| task(id, Slot::After, 1, 10)).collect()
    }

    fn ids(focus: &Focus) -> Vec<i64> {
        focus.picks.iter().map(|p| p.id).collect()
    }

    fn with_checkin(sleep: u8, energy: u8) -> PickInput {
        let mut i = input(five());
        i.today_checkin = Some(checkin(MON, sleep, energy));
        i.recent_checkins = vec![checkin(MON, sleep, energy)];
        i
    }

    fn burnout_input() -> PickInput {
        let mut i = input(five());
        i.recent_checkins = vec![
            checkin(MON - 2, 3, 1),
            checkin(MON - 1, 3, 2),
            checkin(MON, 3, 2),
        ];
        i.today_checkin = Some(checkin(MON, 3, 2));
        i.closed = vec![skipped(MON - 1, SkipReason::Frozen)];
        i
    }

    #[test]
    fn the_day_changes_at_utc_midnight_with_offset_zero() {
        assert_eq!(day_number(0, 0), 0);
        assert_eq!(day_number(86_399, 0), 0);
        assert_eq!(day_number(86_400, 0), 1);
        assert_eq!(day_number(-1, 0), -1);
    }

    #[test]
    fn the_day_changes_an_hour_early_with_offset_sixty() {
        assert_eq!(day_number(82_799, 60), 0);
        assert_eq!(day_number(82_800, 60), 1);
        assert_eq!(day_number(86_399, 60), 1);
        assert_eq!(day_number(3_599, -60), -1);
        assert_eq!(day_number(3_600, -60), 0);
    }

    #[test]
    fn weekdays_follow_from_the_day_number() {
        let cases = [
            (0, Weekday::Thu),
            (-1, Weekday::Wed),
            (10_957, Weekday::Sat),
            (MON, Weekday::Mon),
            (MON + 6, Weekday::Sun),
            (MON + 7, Weekday::Mon),
            (20_798, Weekday::Fri),
        ];
        for (day, expected) in cases {
            assert_eq!(Weekday::of_day(day), expected, "day {day}");
        }
    }

    #[test]
    fn slots_follow_the_weekday() {
        let tasks = vec![
            task(1, Slot::Work, 1, 10),
            task(2, Slot::After, 1, 10),
            task(3, Slot::Weekend, 1, 10),
        ];
        let expected: [(i64, &[i64]); 7] = [
            (0, &[1, 2]),
            (1, &[1, 2]),
            (2, &[1, 2]),
            (3, &[1, 2]),
            (4, &[1, 2]),
            (5, &[2, 3]),
            (6, &[2, 3]),
        ];
        for (offset, want) in expected {
            let mut i = input(tasks.clone());
            i.now_day = MON + offset;
            i.weekday = weekday(offset);
            i.today_checkin = None;
            assert_eq!(ids(&pick(&i)), want, "weekday offset {offset}");
        }
    }

    #[test]
    fn normal_days_order_by_priority_then_smaller_estimate_then_older_id() {
        let tasks = vec![
            task(4, Slot::After, 1, 10),
            task(1, Slot::After, 2, 5),
            task(2, Slot::After, 1, 30),
            task(3, Slot::After, 1, 10),
        ];
        let mut i = input(tasks);
        i.config.focus_count = 5;
        assert_eq!(ids(&pick(&i)), [3, 4, 2, 1]);
    }

    #[test]
    fn low_days_order_by_smaller_estimate_then_priority_then_older_id() {
        let tasks = vec![
            task(1, Slot::After, 1, 30),
            task(2, Slot::After, 3, 5),
            task(3, Slot::After, 2, 5),
            task(4, Slot::After, 1, 30),
        ];
        let mut i = input(tasks);
        i.config.focus_count = 5;
        i.today_checkin = Some(checkin(MON, 3, 2));
        i.recent_checkins = vec![checkin(MON, 3, 2)];
        assert_eq!(ids(&pick(&i)), [3, 2]);
    }

    #[test]
    fn the_count_follows_the_check_in() {
        let cases: [(&str, u8, u8, usize, usize); 9] = [
            ("normal", 3, 3, 3, 3),
            ("low sleep", 2, 3, 3, 2),
            ("low energy", 3, 2, 3, 2),
            ("very low both", 1, 1, 3, 2),
            ("just above low", 3, 3, 5, 5),
            ("low day with a setting of 1", 1, 1, 1, 1),
            ("low day with a setting of 2", 2, 2, 2, 2),
            ("high with a setting of 4", 5, 5, 4, 4),
            ("low day with a setting of 5", 3, 1, 5, 2),
        ];
        for (name, sleep, energy, setting, want) in cases {
            let mut i = with_checkin(sleep, energy);
            i.config.focus_count = setting;
            let focus = pick(&i);
            assert_eq!(focus.picks.len(), want, "{name}");
            assert!(!focus.notes.contains(&Note::Burnout), "{name}");
            assert!(!focus.notes.contains(&Note::NoCheckin), "{name}");
        }
    }

    #[test]
    fn fewer_tasks_than_the_count_is_fine() {
        let mut i = input(vec![
            task(1, Slot::After, 1, 10),
            task(2, Slot::After, 2, 10),
        ]);
        i.config.focus_count = 5;
        assert_eq!(ids(&pick(&i)), [1, 2]);
    }

    #[test]
    fn no_check_in_today_keeps_the_count_and_adds_one_gentle_note() {
        let mut i = input(five());
        i.today_checkin = None;
        i.recent_checkins = Vec::new();
        let focus = pick(&i);
        assert_eq!(focus.picks.len(), 3);
        assert_eq!(focus.notes, [Note::NoCheckin]);
        assert_eq!(
            render(&focus, &Style::PLAIN).lines().last(),
            Some("No check-in yet today. coach morning takes under a minute.")
        );
    }

    #[test]
    fn three_low_energy_days_with_skips_at_least_completions_means_one_task_and_a_note() {
        let focus = pick(&burnout_input());
        assert_eq!(focus.picks.len(), 1);
        assert_eq!(focus.notes, [Note::Burnout]);
    }

    #[test]
    fn burnout_holds_without_a_check_in_today() {
        let mut i = burnout_input();
        i.today_checkin = None;
        i.recent_checkins = vec![
            checkin(MON - 4, 3, 2),
            checkin(MON - 3, 3, 1),
            checkin(MON - 1, 3, 2),
        ];
        let focus = pick(&i);
        assert_eq!(focus.picks.len(), 1);
        assert_eq!(focus.notes, [Note::Burnout, Note::NoCheckin]);
    }

    #[test]
    fn burnout_needs_every_condition() {
        let mut cases: Vec<(&str, PickInput)> = Vec::new();

        let mut i = burnout_input();
        i.recent_checkins[0] = checkin(MON - 2, 3, 3);
        cases.push(("one of three days has energy 3", i));

        let mut i = burnout_input();
        i.recent_checkins = vec![checkin(MON - 1, 3, 1), checkin(MON, 3, 2)];
        cases.push(("only two days", i));

        let mut i = burnout_input();
        i.recent_checkins = vec![
            checkin(MON - 1, 3, 1),
            checkin(MON - 1, 3, 1),
            checkin(MON, 3, 2),
        ];
        cases.push(("three check-ins on two days", i));

        let mut i = burnout_input();
        i.recent_checkins = vec![
            checkin(MON - 2, 3, 1),
            checkin(MON - 1, 3, 1),
            checkin(MON - 1, 3, 4),
            checkin(MON, 3, 2),
        ];
        cases.push(("the latest check-in of a day decides", i));

        let mut i = burnout_input();
        i.closed = vec![
            skipped(MON - 1, SkipReason::Frozen),
            done(MON - 1, None, None),
            done(MON, None, None),
        ];
        cases.push(("completions outnumber skips", i));

        let mut i = burnout_input();
        i.closed = vec![skipped(MON - 7, SkipReason::Frozen); 5];
        i.closed.push(done(MON, None, None));
        cases.push(("skips fall outside the last 7 days", i));

        for (name, i) in cases {
            let focus = pick(&i);
            assert!(!focus.notes.contains(&Note::Burnout), "{name}");
            assert_eq!(
                focus.picks.len(),
                2,
                "{name}: falls back to the low-day rule"
            );
        }
    }

    #[test]
    fn burnout_counts_skips_from_the_last_seven_days_and_ties_count() {
        let mut i = burnout_input();
        i.closed = vec![
            skipped(MON - 6, SkipReason::Frozen),
            done(MON - 3, None, None),
        ];
        assert!(pick(&i).notes.contains(&Note::Burnout));
        i.closed = Vec::new();
        assert!(pick(&i).notes.contains(&Note::Burnout));
        i.recent_checkins = vec![
            checkin(MON - 2, 3, 1),
            checkin(MON - 1, 3, 5),
            checkin(MON - 1, 3, 1),
            checkin(MON, 3, 2),
        ];
        assert!(pick(&i).notes.contains(&Note::Burnout));
    }

    #[test]
    fn burnout_also_orders_by_the_smallest_estimate() {
        let mut i = burnout_input();
        i.open_tasks = vec![task(1, Slot::After, 1, 30), task(2, Slot::After, 3, 5)];
        assert_eq!(ids(&pick(&i)), [2]);
    }

    fn calibrated(samples: &[(i64, i64)], estimate: i64) -> Option<i64> {
        let mut i = input(vec![task(1, Slot::After, 1, estimate)]);
        i.closed = samples
            .iter()
            .map(|(e, a)| done(MON - 1, Some(*e), Some(*a)))
            .collect();
        pick(&i).picks[0].usual_min
    }

    #[test]
    fn calibration_needs_three_samples() {
        assert_eq!(calibrated(&[(10, 30), (10, 30)], 10), None);
        assert_eq!(calibrated(&[(10, 30), (10, 30), (10, 30)], 10), Some(30));
    }

    #[test]
    fn calibration_is_shown_only_when_it_differs_by_a_quarter_or_more() {
        let within = [(10, 12), (10, 12), (10, 12)];
        assert_eq!(calibrated(&within, 10), None);
        let exactly = [(8, 10), (8, 10), (8, 10)];
        assert_eq!(calibrated(&exactly, 8), Some(10));
        let faster = [(20, 10), (20, 10), (20, 10)];
        assert_eq!(calibrated(&faster, 20), Some(10));
        let tiny = [(1, 1), (1, 1), (1, 1)];
        assert_eq!(calibrated(&tiny, 1), None);
    }

    #[test]
    fn calibration_uses_the_median_ratio_applied_to_each_estimate() {
        let odd = [(10, 10), (10, 20), (10, 90)];
        assert_eq!(calibrated(&odd, 30), Some(60));
        let even = [(10, 10), (10, 30), (10, 40), (10, 100)];
        assert_eq!(calibrated(&even, 10), Some(35));
    }

    #[test]
    fn calibration_ignores_skips_missing_minutes_and_old_tasks() {
        let mut i = input(vec![task(1, Slot::After, 1, 10)]);
        i.closed = vec![
            done(MON - 1, Some(10), Some(30)),
            done(MON - 1, Some(10), Some(30)),
            done(MON - 1, Some(10), None),
            done(MON - 1, None, Some(30)),
            done(MON - 14, Some(10), Some(30)),
            Closed {
                actual_min: Some(30),
                estimate_min: Some(10),
                ..skipped(MON - 1, SkipReason::Other)
            },
        ];
        assert_eq!(pick(&i).picks[0].usual_min, None);
        i.closed.push(done(MON - 13, Some(10), Some(30)));
        assert_eq!(pick(&i).picks[0].usual_min, Some(30));
    }

    fn hint(skips: &[SkipReason]) -> Vec<Note> {
        let mut i = input(five());
        i.closed = skips.iter().map(|r| skipped(MON - 1, *r)).collect();
        pick(&i).notes
    }

    #[test]
    fn each_skip_reason_seen_twice_adds_its_hint() {
        for reason in SkipReason::ALL {
            let notes = hint(&[reason, reason]);
            if reason == SkipReason::Other {
                assert!(notes.is_empty(), "other has no line");
            } else {
                assert_eq!(notes, [Note::SkipHint(reason)], "{reason:?}");
            }
        }
    }

    #[test]
    fn one_skip_is_not_a_pattern_and_the_most_frequent_reason_wins() {
        assert!(hint(&[SkipReason::Frozen]).is_empty());
        assert!(hint(&[SkipReason::Frozen, SkipReason::CantStart]).is_empty());
        let notes = hint(&[
            SkipReason::CantStart,
            SkipReason::Frozen,
            SkipReason::Frozen,
            SkipReason::Frozen,
            SkipReason::CantStart,
        ]);
        assert_eq!(notes, [Note::SkipHint(SkipReason::Frozen)]);
        let tie = hint(&[
            SkipReason::NoTime,
            SkipReason::NoTime,
            SkipReason::Frozen,
            SkipReason::Frozen,
        ]);
        assert_eq!(tie, [Note::SkipHint(SkipReason::Frozen)]);
        let other_leads = hint(&[SkipReason::Other; 3]);
        assert!(other_leads.is_empty());
    }

    #[test]
    fn skips_older_than_fourteen_days_do_not_count() {
        let mut i = input(five());
        i.closed = vec![
            skipped(MON - 14, SkipReason::Frozen),
            skipped(MON - 14, SkipReason::Frozen),
            skipped(MON - 13, SkipReason::Frozen),
        ];
        assert!(pick(&i).notes.is_empty());
        i.closed.push(skipped(MON, SkipReason::Frozen));
        assert_eq!(pick(&i).notes, [Note::SkipHint(SkipReason::Frozen)]);
    }

    #[test]
    fn notes_keep_their_priority_and_stop_at_three() {
        let mut i = burnout_input();
        i.today_checkin = None;
        i.closed = vec![skipped(MON - 1, SkipReason::Frozen); 2];
        i.waiting_for_plan = 4;
        assert_eq!(
            pick(&i).notes,
            [
                Note::Burnout,
                Note::NoCheckin,
                Note::SkipHint(SkipReason::Frozen)
            ]
        );
        let mut j = input(five());
        j.today_checkin = None;
        j.closed = vec![skipped(MON - 1, SkipReason::Frozen); 2];
        j.waiting_for_plan = 4;
        assert_eq!(
            pick(&j).notes,
            [
                Note::NoCheckin,
                Note::SkipHint(SkipReason::Frozen),
                Note::WaitingForPlan(4)
            ]
        );
    }

    #[test]
    fn the_waiting_note_appears_only_when_something_waits() {
        assert!(pick(&input(five())).notes.is_empty());
        let mut i = input(five());
        i.waiting_for_plan = 1;
        assert_eq!(pick(&i).notes, [Note::WaitingForPlan(1)]);
    }

    #[test]
    fn nothing_eligible_prints_one_kind_line() {
        let focus = pick(&input(Vec::new()));
        assert!(focus.picks.is_empty());
        assert_eq!(
            render(&focus, &Style::PLAIN),
            "Nothing planned for today. Add tasks with coach add, then run coach plan."
        );
        let mut i = input(vec![task(1, Slot::Work, 1, 10)]);
        i.now_day = MON + 5;
        i.weekday = Weekday::Sat;
        assert!(pick(&i).picks.is_empty());
    }

    #[test]
    fn with_nothing_eligible_there_are_no_notes() {
        let mut i = burnout_input();
        i.open_tasks = Vec::new();
        i.today_checkin = None;
        i.waiting_for_plan = 3;
        i.closed = vec![skipped(MON - 1, SkipReason::Frozen); 2];
        assert_eq!(pick(&i).notes, []);
    }

    #[test]
    fn render_prints_the_header_tasks_and_notes() {
        let mut i = input(vec![
            task(7, Slot::After, 1, 10),
            task(9, Slot::After, 2, 20),
        ]);
        i.closed = vec![
            done(MON - 1, Some(20), Some(40)),
            done(MON - 1, Some(20), Some(40)),
            done(MON - 1, Some(20), Some(40)),
            skipped(MON - 1, SkipReason::CantStart),
            skipped(MON - 2, SkipReason::CantStart),
        ];
        i.waiting_for_plan = 2;
        let want = "Today's focus (2)

7  task 7
  first step: step 7
  ~10 min (you often need about 20 min)

9  task 9
  first step: step 9
  ~20 min (you often need about 40 min)

Starting has been hard lately. Today's first steps are the smallest ones; do just step 1.
2 tasks are waiting for coach plan";
        assert_eq!(render(&pick(&i), &Style::PLAIN), want);
    }

    fn sample_pick() -> Pick {
        Pick {
            id: 1,
            text: "task 1".into(),
            first_step: "step 1".into(),
            estimate_min: 10,
            usual_min: None,
        }
    }

    #[test]
    fn render_words_each_note_in_the_fixed_table() {
        let texts: [(Note, &str); 8] = [
            (
                Note::NoCheckin,
                "No check-in yet today. coach morning takes under a minute.",
            ),
            (
                Note::SkipHint(SkipReason::Frozen),
                "Tasks have felt heavy lately. Aim for \"good enough\" and stop after 10 minutes.",
            ),
            (
                Note::SkipHint(SkipReason::CantStart),
                "Starting has been hard lately. Today's first steps are the smallest ones; do just step 1.",
            ),
            (
                Note::SkipHint(SkipReason::Distracted),
                "Other things have pulled at you. Try one 10-minute chunk, ideally with someone nearby (body doubling).",
            ),
            (
                Note::SkipHint(SkipReason::LowEnergy),
                "Energy has been low lately. Check sleep and water, and keep the day light.",
            ),
            (
                Note::SkipHint(SkipReason::NoTime),
                "Time has been tight lately. Pick one task and protect 15 minutes for it.",
            ),
            (
                Note::WaitingForPlan(3),
                "3 tasks are waiting for coach plan",
            ),
            (Note::WaitingForPlan(1), "1 task is waiting for coach plan"),
        ];
        for (note, text) in texts {
            let focus = Focus {
                picks: vec![sample_pick()],
                notes: vec![note],
            };
            assert!(render(&focus, &Style::PLAIN).ends_with(text), "{note:?}");
        }
        let burnout = render(
            &Focus {
                picks: vec![sample_pick()],
                notes: vec![Note::Burnout],
            },
            &Style::PLAIN,
        );
        assert!(burnout.contains("light"), "{burnout}");
    }

    fn temp_store(name: &str) -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("coach-focus-{name}-{}", std::process::id())); // nosemgrep
        let _ = std::fs::remove_dir_all(&dir);
        (Store::open(&dir.join("coach.db")).unwrap(), dir)
    }

    fn now() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    fn seeded(store: &Store) {
        use crate::store::{NewCheckin, PlannedTask, Score, SelfCare};
        for text in ["one", "two", "three", "four"] {
            store.add(text, None).unwrap();
        }
        let plan = |id| PlannedTask {
            id,
            priority: 1,
            slot: Slot::After,
            estimate_min: 15,
            steps: vec![format!("first {id}"), "next".into()],
        };
        store.save_plans(&[plan(1), plan(2), plan(3)]).unwrap();
        store.complete(2, Some(20)).unwrap();
        store.skip(3, SkipReason::Frozen).unwrap();
        let score = |n| Score::new(n).unwrap();
        store
            .add_checkin(&NewCheckin {
                sleep: score(4),
                energy: score(2),
                mood: score(3),
                note: None,
                self_care: SelfCare::default(),
            })
            .unwrap();
    }

    #[test]
    fn gather_collects_the_inputs_from_the_store() {
        let (store, dir) = temp_store("gather");
        seeded(&store);
        let config = FocusSettings {
            utc_offset_minutes: 0,
            focus_count: 3,
        };
        let at = now();
        let input = gather(&store, at, config, None).unwrap();
        let day = day_number(at, 0);
        assert_eq!(input.now_day, day);
        assert_eq!(input.weekday, Weekday::of_day(day));
        assert_eq!(input.today_checkin, Some(checkin(day, 4, 2)));
        assert_eq!(input.recent_checkins, [checkin(day, 4, 2)]);
        assert_eq!(input.open_tasks.len(), 1);
        assert_eq!(input.open_tasks[0].first_step, "first 1");
        assert_eq!(input.waiting_for_plan, 1);
        let mut closed = input.closed.clone();
        closed.sort_by_key(|c| c.skip_reason.is_some());
        assert_eq!(
            closed,
            [
                done(day, Some(15), Some(20)),
                Closed {
                    estimate_min: Some(15),
                    ..skipped(day, SkipReason::Frozen)
                }
            ]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn gather_uses_the_offset_for_the_day_and_a_later_day_has_no_check_in_today() {
        let (store, dir) = temp_store("gather_days");
        seeded(&store);
        let at = now();
        let config = FocusSettings {
            utc_offset_minutes: 60,
            focus_count: 3,
        };
        let input = gather(&store, at, config, None).unwrap();
        assert_eq!(input.now_day, day_number(at, 60));
        assert_eq!(input.today_checkin.map(|c| c.day), Some(day_number(at, 60)));
        let tomorrow = gather(&store, at + 2 * SECONDS_PER_DAY, config, None).unwrap();
        assert_eq!(tomorrow.today_checkin, None);
        assert_eq!(tomorrow.recent_checkins.len(), 1);
        assert_eq!(tomorrow.closed.len(), 2);
        let much_later = gather(&store, at + 20 * SECONDS_PER_DAY, config, None).unwrap();
        assert!(much_later.recent_checkins.is_empty() && much_later.closed.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn colour_marks_the_header_ids_labels_estimates_and_notes() {
        let mut i = input(vec![task(7, Slot::After, 1, 10)]);
        i.waiting_for_plan = 2;
        let focus = pick(&i);
        let on = Style::new(true);
        let coloured = render(&focus, &on);
        let want = [
            "\x1b[1;36mToday's focus (1)\x1b[0m",
            "",
            "\x1b[1;33m7\x1b[0m  task 7",
            "  \x1b[2mfirst step:\x1b[0m step 7",
            "  \x1b[2;34m~10 min\x1b[0m",
            "",
            "\x1b[36m2 tasks are waiting for coach plan\x1b[0m",
        ]
        .join("\n");
        assert_eq!(coloured, want);
        assert_eq!(
            crate::style::strip_ansi(&coloured),
            render(&focus, &Style::PLAIN)
        );
    }

    #[test]
    fn the_burnout_note_is_in_the_note_colour_never_red() {
        let focus = Focus {
            picks: vec![sample_pick()],
            notes: vec![Note::Burnout],
        };
        let coloured = render(&focus, &Style::new(true));
        let note = coloured.lines().last().unwrap();
        assert!(
            note.starts_with("\x1b[36m") && note.ends_with("\x1b[0m"),
            "{note}"
        );
        assert!(!coloured.contains("\x1b[31m") && !coloured.contains("1;31m"));
    }
}
