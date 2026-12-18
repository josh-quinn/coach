//! The question `coach plan` asks at a terminal: planner mode or default mode.
//! Design: docs/adr/0010-add-a-planner-mode-to-plan.md.

use std::io::{self, BufRead, Write};

/// Which way `plan` works. Default mode is the one-call batch plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanMode {
    Default,
    Planner,
}

impl PlanMode {
    pub const CHOICES: [&'static str; 2] = ["default", "planner"];

    pub fn name(self) -> &'static str {
        match self {
            PlanMode::Default => Self::CHOICES[0],
            PlanMode::Planner => Self::CHOICES[1],
        }
    }

    /// Reads a typed answer or a flag value: the full word or its first letter, any case.
    pub fn parse(word: &str) -> Option<PlanMode> {
        match word.trim().to_ascii_lowercase().as_str() {
            "d" | "default" => Some(PlanMode::Default),
            "p" | "planner" => Some(PlanMode::Planner),
            _ => None,
        }
    }
}

/// Picks the mode. `--mode` wins. Without a terminal there is nobody to ask, so default mode
/// runs and `ask` is never called. At a terminal `ask` gets the configured default answer.
pub fn choose(
    flag: Option<PlanMode>,
    configured: PlanMode,
    is_terminal: bool,
    ask: impl FnOnce(PlanMode) -> io::Result<PlanMode>,
) -> io::Result<PlanMode> {
    match (flag, is_terminal) {
        (Some(mode), _) => Ok(mode),
        (None, false) => Ok(PlanMode::Default),
        (None, true) => ask(configured),
    }
}

const ASK_ATTEMPTS: usize = 3;

/// Asks the question. Enter takes `configured`; end of input (Ctrl-D) takes default mode;
/// three unreadable answers in a row is an error.
pub fn ask(
    input: &mut impl BufRead,
    out: &mut impl Write,
    configured: PlanMode,
) -> io::Result<PlanMode> {
    for _ in 0..ASK_ATTEMPTS {
        write!(
            out,
            "Planner mode or default mode? [p/d] (Enter for {}): ",
            configured.name()
        )?;
        out.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            writeln!(out)?;
            return Ok(PlanMode::Default);
        }
        if line.trim().is_empty() {
            return Ok(configured);
        }
        if let Some(mode) = PlanMode::parse(&line) {
            return Ok(mode);
        }
        writeln!(out, "Type p for planner mode or d for default mode.")?;
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "no usable answer; run coach plan --mode default or --mode planner",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use PlanMode::{Default, Planner};

    fn answer(typed: &str, configured: PlanMode) -> (io::Result<PlanMode>, String) {
        let mut out = Vec::new();
        let got = ask(&mut typed.as_bytes(), &mut out, configured);
        (got, String::from_utf8(out).unwrap())
    }

    #[test]
    fn parse_takes_the_word_or_its_first_letter_in_any_case() {
        for (word, want) in [
            ("planner", Some(Planner)),
            ("P", Some(Planner)),
            (" Default\n", Some(Default)),
            ("d", Some(Default)),
            ("", None),
            ("both", None),
        ] {
            assert_eq!(PlanMode::parse(word), want, "{word:?}");
        }
    }

    #[test]
    fn the_flag_wins_even_without_a_terminal() {
        let never = |_| panic!("must not ask");
        assert_eq!(
            choose(Some(Planner), Default, false, never).unwrap(),
            Planner
        );
        assert_eq!(
            choose(Some(Default), Planner, true, never).unwrap(),
            Default
        );
    }

    #[test]
    fn without_a_terminal_default_mode_runs_and_nothing_is_asked() {
        let never = |_| panic!("must not ask");
        assert_eq!(choose(None, Planner, false, never).unwrap(), Default);
    }

    #[test]
    fn at_a_terminal_the_question_gets_the_configured_default() {
        let got = choose(None, Planner, true, |configured| {
            assert_eq!(configured, Planner);
            Ok(Default)
        });
        assert_eq!(got.unwrap(), Default);
    }

    #[test]
    fn enter_takes_the_configured_answer_and_the_prompt_names_it() {
        let (got, shown) = answer("\n", Planner);
        assert_eq!(got.unwrap(), Planner);
        assert!(shown.contains("Enter for planner"), "{shown}");
        assert_eq!(answer("\n", Default).0.unwrap(), Default);
    }

    #[test]
    fn a_typed_answer_overrides_the_configured_one() {
        assert_eq!(answer("p\n", Default).0.unwrap(), Planner);
        assert_eq!(answer("default\n", Planner).0.unwrap(), Default);
    }

    #[test]
    fn end_of_input_means_default_mode() {
        assert_eq!(answer("", Planner).0.unwrap(), Default);
    }

    #[test]
    fn a_bad_answer_is_asked_again_then_gives_up_after_three() {
        let (got, shown) = answer("x\nplanner\n", Default);
        assert_eq!(got.unwrap(), Planner);
        assert!(shown.contains("Type p for planner mode or d for default mode."));
        let (got, _) = answer("x\ny\nz\np\n", Default);
        assert!(got.unwrap_err().to_string().contains("--mode"));
    }
}
