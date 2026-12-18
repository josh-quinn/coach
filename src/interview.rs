//! Planner mode, step 2: coach interviews the user about one task, one question per turn,
//! and proposes a plan the user can edit. Design: docs/adr/0010 and docs/adr/0012.
//! Evidence rows are in docs/research/adhd-planner-evidence.md.
//!
//! coach owns the conversation and sends the whole transcript on every turn, so the claude
//! backend and the API backend share one code path (ADR 0012).

use serde_json::{Value, json};

use crate::plan;
use crate::store::{PlanNotes, PlannedTask, Task};

/// Most questions asked per task. Then the model must propose.
pub const MAX_QUESTIONS: usize = 5;
/// Longest if-then cue or obstacle plan, in characters.
pub const MAX_NOTE_CHARS: usize = 240;
/// Longest answer sent to the model, in characters.
const MAX_ANSWER_CHARS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    Coach,
    Person,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub from: Speaker,
    pub text: String,
}

/// Asks the model for the next turn. The real ones call Claude; tests use a fake.
pub trait Conversation {
    /// Returns the model's reply for this task so far: JSON matching [`turn_schema`].
    fn next(&self, task: &Task, turns: &[Turn], questions_left: usize) -> Result<String, String>;
}

/// A proposed plan with its notes, before and after the user edits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub plan: PlannedTask,
    pub notes: PlanNotes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Question(String),
    Proposal(Proposal),
}

/// What the user decided about a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Review {
    Save(Proposal),
    Skip,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Save(Proposal),
    Skip,
    Stop,
}

/// What the person sees and types. The real one uses the terminal; tests use a fake.
pub trait Ui {
    /// Shown before each call to the model, which can take several seconds.
    fn thinking(&self);
    /// Shows a question and returns the answer, or `None` if the user stops.
    fn ask(&self, question: &str) -> Result<Option<String>, String>;
    /// Shows the proposal and lets the user save, edit, skip or stop. `check` says whether an
    /// edited proposal is acceptable; the review keeps asking until it is.
    fn review(
        &self,
        proposal: &Proposal,
        check: &dyn Fn(&Proposal) -> Result<(), String>,
    ) -> Result<Review, String>;
}

pub fn turn_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": {"type": "string", "enum": ["question", "proposal"]},
            "question": {"type": "string"},
            "priority": {"type": "integer"},
            "slot": {"type": "string", "enum": ["work", "after", "weekend"]},
            "estimate_min": {"type": "integer"},
            "steps": {"type": "array", "items": {"type": "string"}},
            "if_then": {"type": "string"},
            "obstacle_plan": {"type": "string"}
        },
        "required": ["kind", "question", "priority", "slot", "estimate_min", "steps", "if_then", "obstacle_plan"],
        "additionalProperties": false
    })
}

/// The only data sent each turn: the task id and text, and the conversation so far.
pub fn user_message(task: &Task, turns: &[Turn], questions_left: usize) -> String {
    let turns: Vec<Value> = turns
        .iter()
        .map(|t| {
            let from = match t.from {
                Speaker::Coach => "coach",
                Speaker::Person => "person",
            };
            json!({"from": from, "text": t.text})
        })
        .collect();
    json!({
        "task": {"id": task.id, "text": task.text},
        "conversation": turns,
        "questions_left": questions_left
    })
    .to_string()
}

/// Reads one reply. A question must have text; a proposal must pass [`check_proposal`].
pub fn parse_step(text: &str, task: &Task) -> Result<Step, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("the reply was not valid JSON ({e})"))?;
    match value.get("kind").and_then(Value::as_str) {
        Some("question") => {
            let question = value
                .get("question")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|q| !q.is_empty())
                .ok_or("the reply asked an empty question")?;
            Ok(Step::Question(question.to_string()))
        }
        Some("proposal") => {
            let mut with_id = value.clone();
            with_id["id"] = json!(task.id);
            let plan = plan::parse_one(&with_id)?;
            let note = |key: &str| {
                value
                    .get(key)
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string())
                    .ok_or_else(|| format!("the proposal is missing \"{key}\""))
            };
            let proposal = Proposal {
                plan,
                notes: PlanNotes {
                    if_then: note("if_then")?,
                    obstacle_plan: note("obstacle_plan")?,
                },
            };
            check_proposal(&proposal, task)?;
            Ok(Step::Proposal(proposal))
        }
        _ => Err("the reply has no kind of question or proposal".to_string()),
    }
}

/// The same checks as default mode, plus the two notes. Used for the model's proposal and for
/// every edit the user makes.
pub fn check_proposal(proposal: &Proposal, task: &Task) -> Result<(), String> {
    plan::validate(
        std::slice::from_ref(&proposal.plan),
        std::slice::from_ref(task),
    )?;
    for (name, text) in [
        ("the if-then plan", &proposal.notes.if_then),
        ("the plan for the obstacle", &proposal.notes.obstacle_plan),
    ] {
        if text.trim().is_empty() {
            return Err(format!("{name} is empty"));
        }
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(format!("{name} is over {MAX_NOTE_CHARS} characters"));
        }
    }
    Ok(())
}

fn clip_answer(answer: &str) -> String {
    let answer = answer.trim();
    if answer.is_empty() {
        return "(no answer)".to_string();
    }
    answer.chars().take(MAX_ANSWER_CHARS).collect()
}

/// Interviews the user about one task. Asks at most [`MAX_QUESTIONS`] questions: the model is
/// told how many are left, and a question after the last one is an error.
pub fn interview_task(
    task: &Task,
    conversation: &dyn Conversation,
    ui: &dyn Ui,
) -> Result<Outcome, String> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut asked = 0;
    loop {
        let left = MAX_QUESTIONS - asked;
        ui.thinking();
        let reply = conversation.next(task, &turns, left)?;
        match parse_step(&reply, task)? {
            Step::Question(_) if left == 0 => {
                return Err(format!(
                    "Claude kept asking after {MAX_QUESTIONS} questions, so nothing was saved for task {}",
                    task.id
                ));
            }
            Step::Question(question) => {
                let Some(answer) = ui.ask(&question)? else {
                    return Ok(Outcome::Stop);
                };
                turns.push(Turn {
                    from: Speaker::Coach,
                    text: question,
                });
                turns.push(Turn {
                    from: Speaker::Person,
                    text: clip_answer(&answer),
                });
                asked += 1;
            }
            Step::Proposal(proposal) => {
                let check = |p: &Proposal| check_proposal(p, task);
                return Ok(match ui.review(&proposal, &check)? {
                    Review::Save(edited) => {
                        check_proposal(&edited, task)?;
                        Outcome::Save(edited)
                    }
                    Review::Skip => Outcome::Skip,
                    Review::Stop => Outcome::Stop,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Slot, Status};
    use std::cell::RefCell;

    fn task() -> Task {
        Task {
            id: 7,
            text: "pay the electricity bill".into(),
            created_at: 0,
            status: Status::Open,
            slot: None,
            actual_min: None,
            skip_reason: None,
            priority: None,
            estimate_min: None,
            planned_at: None,
            group: None,
        }
    }

    fn question(q: &str) -> String {
        json!({"kind": "question", "question": q, "priority": 0, "slot": "work",
               "estimate_min": 0, "steps": [], "if_then": "", "obstacle_plan": ""})
        .to_string()
    }

    fn proposal_json() -> Value {
        json!({"kind": "proposal", "question": "", "priority": 2, "slot": "after",
               "estimate_min": 20,
               "steps": ["open the bank app", "find the bill", "pay it"],
               "if_then": "If it is 7pm and I sit on the sofa, then I open the bank app.",
               "obstacle_plan": "If I get distracted, then I set a 5 minute timer."})
    }

    fn proposal() -> String {
        proposal_json().to_string()
    }

    /// Plays back replies and records what it was asked.
    struct Script {
        replies: RefCell<Vec<String>>,
        seen: RefCell<Vec<(Vec<Turn>, usize)>>,
    }

    impl Script {
        fn new(replies: Vec<String>) -> Script {
            Script {
                replies: RefCell::new(replies),
                seen: RefCell::default(),
            }
        }
    }

    impl Conversation for Script {
        fn next(&self, _: &Task, turns: &[Turn], left: usize) -> Result<String, String> {
            self.seen.borrow_mut().push((turns.to_vec(), left));
            let mut replies = self.replies.borrow_mut();
            Ok(if replies.len() > 1 {
                replies.remove(0)
            } else {
                replies[0].clone()
            })
        }
    }

    struct Person {
        answers: RefCell<Vec<Option<String>>>,
        asked: RefCell<Vec<String>>,
        review: RefCell<Option<Review>>,
        thinking: RefCell<usize>,
        shown: RefCell<Vec<Proposal>>,
    }

    impl Person {
        fn new(answers: &[Option<&str>], review: Review) -> Person {
            Person {
                answers: RefCell::new(answers.iter().map(|a| a.map(String::from)).collect()),
                asked: RefCell::default(),
                review: RefCell::new(Some(review)),
                thinking: RefCell::new(0),
                shown: RefCell::default(),
            }
        }
    }

    impl Ui for Person {
        fn thinking(&self) {
            *self.thinking.borrow_mut() += 1;
        }
        fn ask(&self, q: &str) -> Result<Option<String>, String> {
            self.asked.borrow_mut().push(q.to_string());
            Ok(self.answers.borrow_mut().remove(0))
        }
        fn review(
            &self,
            p: &Proposal,
            _: &dyn Fn(&Proposal) -> Result<(), String>,
        ) -> Result<Review, String> {
            self.shown.borrow_mut().push(p.clone());
            Ok(self.review.borrow_mut().take().unwrap())
        }
    }

    fn saved(outcome: Outcome) -> Proposal {
        match outcome {
            Outcome::Save(p) => p,
            other => panic!("expected a save, got {other:?}"),
        }
    }

    #[test]
    fn a_question_then_a_proposal_is_reviewed_and_saved_with_the_history_sent_back() {
        let script = Script::new(vec![
            question("What is the first thing you would do?"),
            proposal(),
        ]);
        let person = Person::new(&[Some("open my bank app")], Review::Stop);
        // Save what the model proposed.
        let model_proposal = match parse_step(&proposal(), &task()).unwrap() {
            Step::Proposal(p) => p,
            _ => unreachable!(),
        };
        *person.review.borrow_mut() = Some(Review::Save(model_proposal.clone()));
        let got = saved(interview_task(&task(), &script, &person).unwrap());
        assert_eq!(got, model_proposal);
        assert_eq!(got.plan.id, 7);
        assert_eq!(got.plan.slot, Slot::After);
        let seen = script.seen.borrow();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], (vec![], MAX_QUESTIONS));
        assert_eq!(seen[1].1, MAX_QUESTIONS - 1);
        assert_eq!(
            seen[1].0,
            [
                Turn {
                    from: Speaker::Coach,
                    text: "What is the first thing you would do?".into()
                },
                Turn {
                    from: Speaker::Person,
                    text: "open my bank app".into()
                },
            ]
        );
        assert_eq!(*person.thinking.borrow(), 2);
        assert_eq!(person.shown.borrow().len(), 1);
    }

    #[test]
    fn a_blank_answer_is_sent_as_no_answer_and_long_ones_are_cut() {
        assert_eq!(clip_answer("  \n"), "(no answer)");
        assert_eq!(
            clip_answer(&"x".repeat(900)).chars().count(),
            MAX_ANSWER_CHARS
        );
    }

    #[test]
    fn the_user_can_stop_at_a_question_or_skip_or_stop_at_the_proposal() {
        let script = Script::new(vec![question("When?")]);
        let person = Person::new(&[None], Review::Skip);
        assert_eq!(
            interview_task(&task(), &script, &person).unwrap(),
            Outcome::Stop
        );
        for (review, want) in [(Review::Skip, Outcome::Skip), (Review::Stop, Outcome::Stop)] {
            let script = Script::new(vec![proposal()]);
            let person = Person::new(&[], review);
            assert_eq!(interview_task(&task(), &script, &person).unwrap(), want);
        }
    }

    #[test]
    fn a_model_that_never_stops_asking_is_cut_off_after_the_cap() {
        let script = Script::new(vec![question("And then?")]);
        let answers = vec![Some("ok"); MAX_QUESTIONS];
        let person = Person::new(&answers, Review::Skip);
        let err = interview_task(&task(), &script, &person).unwrap_err();
        assert!(err.contains("kept asking"), "{err}");
        assert_eq!(person.asked.borrow().len(), MAX_QUESTIONS);
        assert_eq!(
            script.seen.borrow().len(),
            MAX_QUESTIONS + 1,
            "no call after the error"
        );
        assert_eq!(script.seen.borrow().last().unwrap().1, 0);
    }

    #[test]
    fn a_proposal_that_fails_the_checks_is_an_error_and_is_never_shown() {
        let mut bad = proposal_json();
        bad["steps"] = json!(["only one", "two"]);
        let person = Person::new(&[], Review::Skip);
        let err =
            interview_task(&task(), &Script::new(vec![bad.to_string()]), &person).unwrap_err();
        assert!(err.contains("steps"), "{err}");
        assert!(person.shown.borrow().is_empty());
    }

    #[test]
    fn an_edit_that_fails_the_checks_is_refused_even_if_the_ui_lets_it_through() {
        let mut edited = match parse_step(&proposal(), &task()).unwrap() {
            Step::Proposal(p) => p,
            _ => unreachable!(),
        };
        edited.plan.estimate_min = 9999;
        let person = Person::new(&[], Review::Save(edited));
        let err = interview_task(&task(), &Script::new(vec![proposal()]), &person).unwrap_err();
        assert!(err.contains("estimate"), "{err}");
    }

    #[test]
    fn replies_are_checked() {
        let t = task();
        let cases: [(String, &str); 7] = [
            ("nonsense".into(), "not valid JSON"),
            (json!({"kind": "chat"}).to_string(), "no kind"),
            (question("   "), "empty question"),
            (json!({"kind": "proposal"}).to_string(), "is missing"),
            (
                {
                    let mut v = proposal_json();
                    v["if_then"] = json!("  ");
                    v.to_string()
                },
                "if-then plan is empty",
            ),
            (
                {
                    let mut v = proposal_json();
                    v["obstacle_plan"] = json!("x".repeat(MAX_NOTE_CHARS + 1));
                    v.to_string()
                },
                "obstacle is over",
            ),
            (
                {
                    let mut v = proposal_json();
                    v["priority"] = json!(5);
                    v.to_string()
                },
                "priority",
            ),
        ];
        for (reply, want) in cases {
            let err = parse_step(&reply, &t).unwrap_err();
            assert!(err.contains(want), "{reply}: {err}");
        }
        assert!(
            matches!(parse_step(&question("When?"), &t), Ok(Step::Question(q)) if q == "When?")
        );
    }

    #[test]
    fn the_message_has_the_task_the_conversation_and_the_questions_left_and_nothing_else() {
        let turns = [
            Turn {
                from: Speaker::Coach,
                text: "When?".into(),
            },
            Turn {
                from: Speaker::Person,
                text: "after dinner".into(),
            },
        ];
        let got: Value = serde_json::from_str(&user_message(&task(), &turns, 3)).unwrap();
        assert_eq!(
            got,
            json!({
                "task": {"id": 7, "text": "pay the electricity bill"},
                "conversation": [
                    {"from": "coach", "text": "When?"},
                    {"from": "person", "text": "after dinner"}
                ],
                "questions_left": 3
            })
        );
    }

    #[test]
    fn the_schema_requires_every_field() {
        let schema = turn_schema();
        let required = schema["required"].as_array().unwrap().len();
        assert_eq!(required, schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], false);
    }
}
