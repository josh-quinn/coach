use std::io::{self, BufRead, Write};

use crate::store::{NewCheckin, Score, SelfCare, Store};
use crate::style::Style;

const NOTE_MAX_CHARS: usize = 500;
const SCORE_ATTEMPTS: usize = 3;
const YES_NO_ATTEMPTS: usize = 2;

#[derive(Debug, PartialEq, Eq)]
pub enum MorningError {
    /// The answers were unusable or ran out. Nothing was saved.
    Input(String),
    Failed(String),
}

impl From<io::Error> for MorningError {
    fn from(e: io::Error) -> Self {
        MorningError::Failed(e.to_string())
    }
}

const SCORE_HINT: &str = "No rush. A whole number from 1 to 5 works, where 1 is low and 5 is high.";
const YES_NO_HINT: &str = "y or n works, or Enter to skip.";
const SAVED: &str = "Saved. See your tasks with coach list.";

const LIGHT_DAY: &str = "A lighter day is fine. Pick the smallest tasks.";
const GOOD_DAY: &str = "Good day to start the task you've been avoiding. One small step is enough.";
const STEADY_DAY: &str = "Whatever you get done today counts.";

/// Asks the questions and returns the answers. Reads one line per answer.
pub fn collect(
    input: &mut impl BufRead,
    out: &mut impl Write,
    style: &Style,
) -> Result<NewCheckin, MorningError> {
    let sleep = ask_score(input, out, style, "Sleep last night, 1-5?", "sleep")?;
    let energy = ask_score(input, out, style, "Energy now, 1-5?", "energy")?;
    let mood = ask_score(input, out, style, "Mood now, 1-5?", "mood")?;
    writeln!(
        out,
        "{}",
        style.bold("How did yesterday go? (one line, Enter to skip)")
    )?;
    let note = read_line(input)?.and_then(|line| clip_note(&line));
    writeln!(
        out,
        "{}",
        style.bold("Self-care check, optional. Press Enter to skip any.")
    )?;
    let mut care = [None; 5];
    for (answer, label) in care.iter_mut().zip(SELF_CARE_LABELS) {
        *answer = ask_yes_no(input, out, style, label)?;
    }
    let [food, rest, exercise, enjoyment, social] = care;
    Ok(NewCheckin {
        sleep,
        energy,
        mood,
        note,
        self_care: SelfCare {
            food,
            rest,
            exercise,
            enjoyment,
            social,
        },
    })
}

const SELF_CARE_LABELS: [&str; 5] = ["Food?", "Rest?", "Exercise?", "Enjoyment?", "Socialising?"];

/// Reads one line without its line ending. `None` means the input has ended.
fn read_line(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    match input.read_line(&mut line)? {
        0 => Ok(None),
        _ => Ok(Some(line.trim().to_string())),
    }
}

fn ask_score(
    input: &mut impl BufRead,
    out: &mut impl Write,
    style: &Style,
    prompt: &str,
    name: &str,
) -> Result<Score, MorningError> {
    for _ in 0..SCORE_ATTEMPTS {
        writeln!(out, "{}", style.bold(prompt))?;
        out.flush()?;
        let Some(line) = read_line(input)? else {
            return Err(MorningError::Input(format!(
                "nothing saved, the answers ended before {name}"
            )));
        };
        if let Some(score) = line.parse::<i64>().ok().and_then(Score::new) {
            return Ok(score);
        }
        writeln!(out, "{}", style.hint(SCORE_HINT))?;
    }
    Err(MorningError::Input(format!(
        "nothing saved, {name} needs a whole number from 1 to 5"
    )))
}

fn ask_yes_no(
    input: &mut impl BufRead,
    out: &mut impl Write,
    style: &Style,
    prompt: &str,
) -> Result<Option<bool>, MorningError> {
    for _ in 0..YES_NO_ATTEMPTS {
        writeln!(out, "{}", style.bold(prompt))?;
        out.flush()?;
        let Some(line) = read_line(input)? else {
            return Ok(None);
        };
        match line.to_lowercase().as_str() {
            "" => return Ok(None),
            "y" | "yes" => return Ok(Some(true)),
            "n" | "no" => return Ok(Some(false)),
            _ => writeln!(out, "{}", style.hint(YES_NO_HINT))?,
        }
    }
    Ok(None)
}

fn clip_note(line: &str) -> Option<String> {
    let note: String = line.chars().take(NOTE_MAX_CHARS).collect();
    let note = note.trim_end();
    (!note.is_empty()).then(|| note.to_string())
}

/// The warm reply: one kind line, at most one suggestion, then the saved line.
pub fn reply(entry: &NewCheckin) -> String {
    let (sleep, energy, mood) = (entry.sleep.get(), entry.energy.get(), entry.mood.get());
    let (warm, suggestion) = if energy <= 2 || sleep <= 2 {
        (
            "Thanks for checking in. Some mornings start slowly.",
            LIGHT_DAY,
        )
    } else if energy >= 4 && mood >= 4 {
        ("Thanks for checking in. You sound ready to go.", GOOD_DAY)
    } else {
        ("Thanks for checking in.", STEADY_DAY)
    };
    format!("{warm}\n{suggestion}\n{SAVED}")
}

/// Asks the questions, stores the answers and prints the reply. Stores nothing on failure.
pub fn run(
    store: &Store,
    input: &mut impl BufRead,
    out: &mut impl Write,
    style: &Style,
) -> Result<(), MorningError> {
    let entry = collect(input, out, style)?;
    store.add_checkin(&entry).map_err(MorningError::Failed)?;
    let kind: Vec<String> = reply(&entry).lines().map(|l| style.ok(l)).collect();
    writeln!(out, "\n{}", kind.join("\n"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::path::PathBuf;

    fn flow(input: &str) -> (Result<NewCheckin, MorningError>, String) {
        let mut out = Vec::new();
        let result = collect(&mut Cursor::new(input.to_string()), &mut out, &Style::PLAIN);
        (result, String::from_utf8(out).unwrap())
    }

    fn score(n: i64) -> Score {
        Score::new(n).unwrap()
    }

    fn entry(sleep: i64, energy: i64, mood: i64) -> NewCheckin {
        NewCheckin {
            sleep: score(sleep),
            energy: score(energy),
            mood: score(mood),
            note: None,
            self_care: SelfCare::default(),
        }
    }

    fn temp_store(name: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("coach-morning-{name}-{}", std::process::id())); // nosemgrep
        let _ = std::fs::remove_dir_all(&dir);
        (Store::open(&dir.join("coach.db")).unwrap(), dir)
    }

    #[test]
    fn a_full_run_collects_every_answer_and_asks_in_order() {
        let (result, out) = flow("4\n3\n5\nslow start\ny\nn\nYES\nNo\ny\n");
        let got = result.unwrap();
        assert_eq!(got.sleep, score(4));
        assert_eq!(got.energy, score(3));
        assert_eq!(got.mood, score(5));
        assert_eq!(got.note.as_deref(), Some("slow start"));
        assert_eq!(
            got.self_care,
            SelfCare {
                food: Some(true),
                rest: Some(false),
                exercise: Some(true),
                enjoyment: Some(false),
                social: Some(true),
            }
        );
        let prompts = [
            "Sleep last night, 1-5?",
            "Energy now, 1-5?",
            "Mood now, 1-5?",
            "How did yesterday go? (one line, Enter to skip)",
            "Self-care check, optional. Press Enter to skip any.",
            "Food?",
            "Rest?",
            "Exercise?",
            "Enjoyment?",
            "Socialising?",
        ];
        let mut at = 0;
        for prompt in prompts {
            let found = out[at..].find(prompt);
            assert!(
                found.is_some(),
                "{prompt:?} missing or out of order in {out}"
            );
            at += found.unwrap() + prompt.len();
        }
    }

    #[test]
    fn an_invalid_answer_gets_a_hint_and_is_asked_again() {
        let (result, out) = flow("9\nabc\n3\n4\n5\n\n\n\n\n\n\n");
        let got = result.unwrap();
        assert_eq!(got.sleep, score(3));
        assert_eq!(out.matches("Sleep last night, 1-5?").count(), 3);
        assert_eq!(out.matches("whole number from 1 to 5").count(), 2);
    }

    #[test]
    fn three_invalid_answers_end_the_run() {
        for input in ["0\nx\n6\n", "3\n3\nx\n99\n-1\n"] {
            let (result, _) = flow(input);
            assert!(matches!(result, Err(MorningError::Input(_))), "{input:?}");
        }
        let (result, _) = flow("1\n1\n1\n");
        assert!(result.is_ok());
    }

    #[test]
    fn running_out_of_input_before_the_three_numbers_ends_the_run() {
        for input in ["", "3\n", "3\n4", "3\n4\n"] {
            let (result, _) = flow(input);
            assert!(matches!(result, Err(MorningError::Input(_))), "{input:?}");
        }
    }

    #[test]
    fn input_ending_after_the_numbers_skips_every_optional_answer() {
        for input in ["3\n3\n3", "3\n3\n3\n", "3\n3\n3\n\n\n\n\n\n\n"] {
            assert_eq!(flow(input).0.unwrap(), entry(3, 3, 3), "{input:?}");
        }
    }

    #[test]
    fn the_note_is_trimmed_and_an_empty_one_is_none() {
        let note = |text: &str| flow(&format!("3\n3\n3\n{text}\n")).0.unwrap().note;
        assert_eq!(note("  fine  "), Some("fine".to_string()));
        assert_eq!(note("   "), None);
        assert_eq!(note(""), None);
    }

    #[test]
    fn a_long_note_is_cut_to_500_characters() {
        let long = "a".repeat(600);
        let note = flow(&format!("3\n3\n3\n{long}\n")).0.unwrap().note.unwrap();
        assert_eq!(note, "a".repeat(500));
    }

    #[test]
    fn a_multibyte_note_is_cut_on_a_character_boundary() {
        let emoji = "😀".repeat(501);
        let note = flow(&format!("3\n3\n3\n{emoji}\n"))
            .0
            .unwrap()
            .note
            .unwrap();
        assert_eq!(note, "😀".repeat(500));
        let mixed = format!("{}é{}", "a".repeat(499), "é".repeat(5));
        let note = flow(&format!("3\n3\n3\n{mixed}\n"))
            .0
            .unwrap()
            .note
            .unwrap();
        assert_eq!(note, format!("{}é", "a".repeat(499)));
    }

    #[test]
    fn a_note_of_exactly_500_characters_is_kept_whole() {
        let exact = "é".repeat(500);
        let note = flow(&format!("3\n3\n3\n{exact}\n"))
            .0
            .unwrap()
            .note
            .unwrap();
        assert_eq!(note, exact);
    }

    #[test]
    fn an_unclear_yes_no_is_asked_once_more_then_counts_as_not_answered() {
        let (result, out) = flow("3\n3\n3\n\nmaybe\ny\nperhaps\nsure\nn\n\n\n");
        let care = result.unwrap().self_care;
        assert_eq!(care.food, Some(true));
        assert_eq!(care.rest, None);
        assert_eq!(care.exercise, Some(false));
        assert_eq!(care.enjoyment, None);
        assert_eq!(care.social, None);
        assert_eq!(out.matches("Food?").count(), 2);
        assert_eq!(out.matches("Rest?").count(), 2);
        assert_eq!(out.matches("Exercise?").count(), 1);
    }

    #[test]
    fn yes_and_no_are_case_insensitive_and_accept_the_short_forms() {
        let (result, _) = flow("3\n3\n3\n\ny\nYes\nN\nnO\nyEs\n");
        let care = result.unwrap().self_care;
        assert_eq!(
            [
                care.food,
                care.rest,
                care.exercise,
                care.enjoyment,
                care.social
            ],
            [Some(true), Some(true), Some(false), Some(false), Some(true)]
        );
    }

    #[test]
    fn the_reply_table_picks_one_suggestion() {
        let light = "A lighter day is fine. Pick the smallest tasks.";
        let good = "Good day to start the task you've been avoiding. One small step is enough.";
        let steady = "Whatever you get done today counts.";
        let suggestion = |s, e, m| {
            let text = reply(&entry(s, e, m));
            [light, good, steady]
                .into_iter()
                .filter(|line| text.contains(line))
                .collect::<Vec<_>>()
        };
        assert_eq!(suggestion(3, 2, 3), [light]);
        assert_eq!(suggestion(2, 3, 3), [light]);
        assert_eq!(suggestion(1, 5, 5), [light]);
        assert_eq!(suggestion(5, 1, 1), [light]);
        assert_eq!(suggestion(3, 4, 4), [good]);
        assert_eq!(suggestion(5, 5, 5), [good]);
        assert_eq!(suggestion(3, 4, 3), [steady]);
        assert_eq!(suggestion(3, 3, 5), [steady]);
        assert_eq!(suggestion(3, 3, 3), [steady]);
    }

    #[test]
    fn every_reply_is_kind_short_and_ends_with_the_saved_line() {
        let banned = [
            "streak",
            "missed",
            "overdue",
            "late",
            "since",
            "behind",
            "again",
            "days in a row",
        ];
        for s in 1..=5 {
            for e in 1..=5 {
                for m in 1..=5 {
                    let text = reply(&entry(s, e, m));
                    assert!(
                        text.ends_with("Saved. See your tasks with coach list."),
                        "{text}"
                    );
                    assert!(text.lines().count() <= 3, "{text}");
                    let lower = text.to_lowercase();
                    for word in banned {
                        assert!(!lower.contains(word), "{word} in {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn run_stores_one_checkin_and_prints_the_reply() {
        let (store, dir) = temp_store("run");
        let mut out = Vec::new();
        run(
            &store,
            &mut Cursor::new("2\n2\n3\nrough\n"),
            &mut out,
            &Style::PLAIN,
        )
        .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("A lighter day is fine"), "{out}");
        assert!(
            out.ends_with("Saved. See your tasks with coach list.\n"),
            "{out}"
        );
        let saved = store.latest_checkin().unwrap().unwrap();
        assert_eq!(saved.id, 1);
        assert_eq!(saved.entry.note.as_deref(), Some("rough"));
        assert_eq!(saved.entry.energy, score(2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn run_stores_nothing_when_the_answers_fail() {
        let (store, dir) = temp_store("run-fail");
        for input in ["", "3\n3\n", "x\ny\nz\n"] {
            let mut out = Vec::new();
            let result = run(&store, &mut Cursor::new(input), &mut out, &Style::PLAIN);
            assert!(matches!(result, Err(MorningError::Input(_))), "{input:?}");
            assert!(!String::from_utf8(out).unwrap().contains("Saved."));
        }
        assert_eq!(store.latest_checkin().unwrap(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn colour_makes_questions_bold_hints_dim_and_the_reply_green() {
        let on = Style::new(true);
        let input = "9\n2\n2\n3\nrough\n\n\n\n\n\n";
        let (store, dir) = temp_store("colour");
        let mut out = Vec::new();
        run(&store, &mut Cursor::new(input), &mut out, &on).unwrap();
        let coloured = String::from_utf8(out).unwrap();
        for want in [
            "\x1b[1mSleep last night, 1-5?\x1b[0m\n",
            "\x1b[2m",
            "\x1b[1mHow did yesterday go? (one line, Enter to skip)\x1b[0m\n",
            "\x1b[1mFood?\x1b[0m\n",
            "\x1b[32mThanks for checking in. Some mornings start slowly.\x1b[0m\n",
            "\x1b[32mSaved. See your tasks with coach list.\x1b[0m\n",
        ] {
            assert!(
                coloured.contains(want),
                "{want:?} missing from {coloured:?}"
            );
        }
        let hint = format!("\x1b[2m{SCORE_HINT}\x1b[0m\n");
        assert!(coloured.contains(&hint), "{coloured:?}");
        std::fs::remove_dir_all(dir).unwrap();

        let (store, dir) = temp_store("colour-plain");
        let mut plain = Vec::new();
        run(&store, &mut Cursor::new(input), &mut plain, &Style::PLAIN).unwrap();
        let plain = String::from_utf8(plain).unwrap();
        assert_eq!(crate::style::strip_ansi(&coloured), plain);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
