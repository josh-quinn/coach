//! The terminal side of the planner interview: questions, the proposal and editing it.
//! The loop itself, and everything testable, lives in interview.rs.

use inquire::{InquireError, Select, Text};

use crate::interview::{Proposal, Review, Ui};
use crate::plan::MAX_STEP_CHARS;

pub struct Terminal;

const SAVE: &str = "Save this plan";
const EDIT: &str = "Edit it";
const SKIP: &str = "Skip this task for now";
const STOP: &str = "Stop here";

/// How a proposal looks before the user decides.
pub fn render(proposal: &Proposal) -> String {
    let plan = &proposal.plan;
    let steps: Vec<String> = plan
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| format!("  {}. {s}", i + 1))
        .collect();
    format!(
        "\nHere is a plan to start from. You can change any of it.\n\
         if-then:          {}\n\
         if it goes wrong: {}\n\
         steps:\n{}\n\
         estimate: ~{} min   priority: P{}   slot: {}\n",
        proposal.notes.if_then,
        proposal.notes.obstacle_plan,
        steps.join("\n"),
        plan.estimate_min,
        plan.priority,
        plan.slot.as_str()
    )
}

/// Reads the estimate the user typed.
pub fn parse_estimate(text: &str) -> Result<i64, String> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| format!("{:?} is not a whole number of minutes", text.trim()))
}

/// The steps after editing: blank ones are dropped, and the rest are trimmed.
pub fn clean_steps(edited: Vec<String>) -> Vec<String> {
    edited
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// `Ok(None)` means the user pressed Esc: leave the proposal as it was.
fn cancelled<T>(result: Result<T, InquireError>) -> Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => Ok(None),
        Err(other) => Err(format!("could not show the prompt: {other}")),
    }
}

fn edit_text(label: &str, current: &str) -> Result<Option<String>, String> {
    cancelled(
        Text::new(label)
            .with_initial_value(current)
            .with_help_message("edit, then Enter. Esc keeps the plan as it was")
            .prompt(),
    )
}

/// Walks through every field with its current value filled in. `None` means Esc.
fn edit(proposal: &Proposal) -> Result<Option<Proposal>, String> {
    let mut next = proposal.clone();
    let Some(if_then) = edit_text("If-then plan", &proposal.notes.if_then)? else {
        return Ok(None);
    };
    next.notes.if_then = if_then;
    let mut steps = Vec::new();
    for (i, step) in proposal.plan.steps.iter().enumerate() {
        let label = format!(
            "Step {} (blank removes it, up to {MAX_STEP_CHARS} characters)",
            i + 1
        );
        let Some(text) = edit_text(&label, step)? else {
            return Ok(None);
        };
        steps.push(text);
    }
    next.plan.steps = clean_steps(steps);
    let Some(estimate) = edit_text(
        "Estimate in minutes",
        &proposal.plan.estimate_min.to_string(),
    )?
    else {
        return Ok(None);
    };
    next.plan.estimate_min = parse_estimate(&estimate)?;
    let Some(obstacle) = edit_text("If it goes wrong", &proposal.notes.obstacle_plan)? else {
        return Ok(None);
    };
    next.notes.obstacle_plan = obstacle;
    let priorities = vec![1_i64, 2, 3];
    let start = usize::try_from(proposal.plan.priority - 1)
        .unwrap_or(0)
        .min(2);
    let Some(priority) = cancelled(
        Select::new("Priority (1 is most important)", priorities)
            .with_starting_cursor(start)
            .prompt(),
    )?
    else {
        return Ok(None);
    };
    next.plan.priority = priority;
    Ok(Some(next))
}

impl Ui for Terminal {
    fn thinking(&self) {
        println!("Thinking... this can take a few seconds.");
    }

    fn ask(&self, question: &str) -> Result<Option<String>, String> {
        cancelled(
            Text::new(question)
                .with_help_message("Enter to answer. A blank answer is fine. Esc stops.")
                .prompt(),
        )
    }

    fn review(
        &self,
        proposal: &Proposal,
        check: &dyn Fn(&Proposal) -> Result<(), String>,
    ) -> Result<Review, String> {
        let mut current = proposal.clone();
        loop {
            println!("{}", render(&current));
            let options = vec![SAVE, EDIT, SKIP, STOP];
            let Some(choice) = cancelled(Select::new("What now?", options).prompt())? else {
                return Ok(Review::Stop);
            };
            match choice {
                SAVE => match check(&current) {
                    Ok(()) => return Ok(Review::Save(current)),
                    Err(why) => println!("That plan cannot be saved yet: {why}"),
                },
                EDIT => match edit(&current) {
                    Ok(Some(edited)) => {
                        if let Err(why) = check(&edited) {
                            println!("That change cannot be used: {why}");
                        } else {
                            current = edited;
                        }
                    }
                    Ok(None) => {}
                    Err(why) => println!("{why}"),
                },
                SKIP => return Ok(Review::Skip),
                _ => return Ok(Review::Stop),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{PlanNotes, PlannedTask, Slot};

    fn proposal() -> Proposal {
        Proposal {
            plan: PlannedTask {
                id: 3,
                priority: 2,
                slot: Slot::After,
                estimate_min: 25,
                steps: vec!["open the app".into(), "pay".into(), "save receipt".into()],
            },
            notes: PlanNotes {
                if_then: "If it is 7pm, then I open the app.".into(),
                obstacle_plan: "If I drift, then I set a timer.".into(),
            },
        }
    }

    #[test]
    fn the_proposal_shows_every_field() {
        assert_eq!(
            render(&proposal()),
            "\nHere is a plan to start from. You can change any of it.\n\
             if-then:          If it is 7pm, then I open the app.\n\
             if it goes wrong: If I drift, then I set a timer.\n\
             steps:\n  1. open the app\n  2. pay\n  3. save receipt\n\
             estimate: ~25 min   priority: P2   slot: after\n"
        );
    }

    #[test]
    fn estimates_must_be_whole_numbers() {
        assert_eq!(parse_estimate(" 40 "), Ok(40));
        for bad in ["", "ten", "1.5", "-"] {
            assert!(
                parse_estimate(bad).unwrap_err().contains("whole number"),
                "{bad}"
            );
        }
    }

    #[test]
    fn blank_steps_are_dropped_and_the_rest_trimmed() {
        let got = clean_steps(vec![" a ".into(), "  ".into(), "b".into(), String::new()]);
        assert_eq!(got, ["a", "b"]);
    }
}
