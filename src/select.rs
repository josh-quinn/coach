//! Planner mode, step 1: the user ticks which unplanned tasks to work on.
//! Design: docs/adr/0010-add-a-planner-mode-to-plan.md. Evidence: docs/research/adhd-planner-evidence.md
//! row 4 (working memory is limited; the number 3 is coach's choice, not a finding).

use crate::planner_prompts::SHORT_LIST_NOTE;
use crate::store::Task;

/// More ticked tasks than this asks for confirmation. It matches the default `focus_count`.
pub const WARN_ABOVE: usize = 3;

/// How the user picks. The real one draws a terminal menu; tests use a fake.
pub trait Chooser {
    /// Shows `options`; returns the ticked positions, or `None` if the user cancelled.
    fn pick(&self, options: &[String]) -> Result<Option<Vec<usize>>, String>;
    /// Asks a yes/no question after printing `note`; Enter and cancelling both mean no.
    fn confirm(&self, note: &str) -> Result<bool, String>;
}

fn label(task: &Task) -> String {
    match &task.group {
        Some(group) => format!("{}  {}  ({group})", task.id, task.text),
        None => format!("{}  {}", task.id, task.text),
    }
}

/// Lets the user tick tasks. More than [`WARN_ABOVE`] asks first and, on "no", shows the list
/// again. Cancelling or ticking nothing returns an empty list.
pub fn choose_tasks(tasks: &[Task], chooser: &dyn Chooser) -> Result<Vec<Task>, String> {
    let options: Vec<String> = tasks.iter().map(label).collect();
    loop {
        let Some(mut ticked) = chooser.pick(&options)? else {
            return Ok(Vec::new());
        };
        ticked.sort_unstable();
        ticked.dedup();
        let chosen = ticked
            .iter()
            .map(|&i| {
                tasks
                    .get(i)
                    .cloned()
                    .ok_or("the menu returned an unknown task")
            })
            .collect::<Result<Vec<Task>, _>>()?;
        if chosen.len() <= WARN_ABOVE || chooser.confirm(SHORT_LIST_NOTE)? {
            return Ok(chosen);
        }
    }
}

/// The real menus, drawn with the `inquire` crate. Needs a terminal.
pub struct Terminal;

impl Chooser for Terminal {
    fn pick(&self, options: &[String]) -> Result<Option<Vec<usize>>, String> {
        let menu =
            inquire::MultiSelect::new("Which tasks do you want to work on?", options.to_vec())
                .with_help_message("space ticks, Enter confirms, Esc cancels");
        match menu.raw_prompt() {
            Ok(items) => Ok(Some(items.into_iter().map(|item| item.index).collect())),
            Err(e) => cancelled_or_error(e).map(|()| None),
        }
    }

    fn confirm(&self, note: &str) -> Result<bool, String> {
        println!("{note}");
        match inquire::Confirm::new("Are you sure?")
            .with_default(false)
            .prompt()
        {
            Ok(answer) => Ok(answer),
            Err(e) => cancelled_or_error(e).map(|()| false),
        }
    }
}

fn cancelled_or_error(e: inquire::InquireError) -> Result<(), String> {
    use inquire::InquireError::{OperationCanceled, OperationInterrupted};
    match e {
        OperationCanceled | OperationInterrupted => Ok(()),
        other => Err(format!("could not show the menu: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Status;
    use std::cell::RefCell;

    fn task(id: i64, group: Option<&str>) -> Task {
        Task {
            id,
            text: format!("task {id}"),
            created_at: 0,
            status: Status::Open,
            slot: None,
            actual_min: None,
            skip_reason: None,
            priority: None,
            estimate_min: None,
            planned_at: None,
            group: group.map(String::from),
        }
    }

    /// Plays back picks and confirm answers, and records what it was shown.
    struct Fake {
        picks: RefCell<Vec<Option<Vec<usize>>>>,
        answers: RefCell<Vec<bool>>,
        shown: RefCell<Vec<Vec<String>>>,
        notes: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(picks: Vec<Option<Vec<usize>>>, answers: Vec<bool>) -> Fake {
            Fake {
                picks: RefCell::new(picks),
                answers: RefCell::new(answers),
                shown: RefCell::default(),
                notes: RefCell::default(),
            }
        }
    }

    impl Chooser for Fake {
        fn pick(&self, options: &[String]) -> Result<Option<Vec<usize>>, String> {
            self.shown.borrow_mut().push(options.to_vec());
            Ok(self.picks.borrow_mut().remove(0))
        }
        fn confirm(&self, note: &str) -> Result<bool, String> {
            self.notes.borrow_mut().push(note.to_string());
            Ok(self.answers.borrow_mut().remove(0))
        }
    }

    fn ids(tasks: &[Task]) -> Vec<i64> {
        tasks.iter().map(|t| t.id).collect()
    }

    fn six() -> Vec<Task> {
        (1..=6).map(|id| task(id, None)).collect()
    }

    #[test]
    fn the_menu_shows_id_text_and_group() {
        let fake = Fake::new(vec![None], vec![]);
        choose_tasks(&[task(4, Some("work/x")), task(5, None)], &fake).unwrap();
        assert_eq!(fake.shown.borrow()[0], ["4  task 4  (work/x)", "5  task 5"]);
    }

    #[test]
    fn up_to_three_ticked_tasks_are_returned_without_asking() {
        let fake = Fake::new(vec![Some(vec![4, 0, 2])], vec![]);
        let got = choose_tasks(&six(), &fake).unwrap();
        assert_eq!(ids(&got), [1, 3, 5]);
        assert!(fake.notes.borrow().is_empty());
    }

    #[test]
    fn cancelling_or_ticking_nothing_returns_an_empty_list() {
        assert!(
            choose_tasks(&six(), &Fake::new(vec![None], vec![]))
                .unwrap()
                .is_empty()
        );
        assert!(
            choose_tasks(&six(), &Fake::new(vec![Some(vec![])], vec![]))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn more_than_three_asks_with_the_explanation_and_yes_continues() {
        let fake = Fake::new(vec![Some(vec![0, 1, 2, 3])], vec![true]);
        let got = choose_tasks(&six(), &fake).unwrap();
        assert_eq!(ids(&got), [1, 2, 3, 4]);
        assert_eq!(fake.notes.borrow().as_slice(), [SHORT_LIST_NOTE]);
    }

    #[test]
    fn no_shows_the_list_again_so_the_user_can_trim_it() {
        let fake = Fake::new(vec![Some(vec![0, 1, 2, 3]), Some(vec![0, 1])], vec![false]);
        let got = choose_tasks(&six(), &fake).unwrap();
        assert_eq!(ids(&got), [1, 2]);
        assert_eq!(fake.shown.borrow().len(), 2);
    }

    #[test]
    fn a_position_the_menu_should_not_return_is_an_error() {
        let err = choose_tasks(&six(), &Fake::new(vec![Some(vec![9])], vec![])).unwrap_err();
        assert!(err.contains("unknown task"), "{err}");
    }
}
