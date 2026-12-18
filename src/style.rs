/// Whether output carries colour, as chosen with `--color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorFlag {
    Auto,
    Always,
    Never,
}

impl ColorFlag {
    pub fn parse(word: &str) -> Result<Self, String> {
        match word {
            "auto" => Ok(ColorFlag::Auto),
            "always" => Ok(ColorFlag::Always),
            "never" => Ok(ColorFlag::Never),
            other => Err(format!(
                "--color needs auto, always or never, not {other:?}"
            )),
        }
    }
}

/// The environment values that influence colour, read once at the edge of the program.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    pub no_color: Option<String>,
    pub clicolor_force: Option<String>,
    pub term: Option<String>,
}

impl Env {
    pub fn from_process() -> Self {
        let get = |name| std::env::var(name).ok();
        Env {
            no_color: get("NO_COLOR"),
            clicolor_force: get("CLICOLOR_FORCE"),
            term: get("TERM"),
        }
    }
}

/// Decides whether to colour one output stream.
pub fn decide(flag: ColorFlag, is_tty: bool, env: &Env) -> bool {
    let set = |v: &Option<String>| v.as_deref().is_some_and(|v| !v.is_empty());
    match flag {
        ColorFlag::Always => true,
        ColorFlag::Never => false,
        ColorFlag::Auto if set(&env.no_color) => false,
        ColorFlag::Auto
            if env
                .clicolor_force
                .as_deref()
                .is_some_and(|v| !v.is_empty() && v != "0") =>
        {
            true
        }
        ColorFlag::Auto => is_tty && env.term.as_deref() != Some("dumb"),
    }
}

/// Semantic colour roles. Each wraps a token in escape codes, or returns it unchanged when off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    enabled: bool,
}

impl Style {
    pub const PLAIN: Style = Style { enabled: false };

    pub fn new(enabled: bool) -> Self {
        Style { enabled }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.enabled && !text.is_empty() {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    pub fn heading(&self, text: &str) -> String {
        self.paint("1;36", text)
    }
    pub fn command(&self, text: &str) -> String {
        self.paint("1;32", text)
    }
    pub fn id(&self, text: &str) -> String {
        self.paint("1;33", text)
    }
    pub fn meta(&self, text: &str) -> String {
        self.paint("2;34", text)
    }
    pub fn ok(&self, text: &str) -> String {
        self.paint("32", text)
    }
    pub fn note(&self, text: &str) -> String {
        self.paint("36", text)
    }
    pub fn hint(&self, text: &str) -> String {
        self.paint("2", text)
    }
    pub fn bold(&self, text: &str) -> String {
        self.paint("1", text)
    }
    pub fn error(&self, text: &str) -> String {
        self.paint("1;31", text)
    }
}

/// Removes escape sequences, so tests can compare coloured and plain output.
#[cfg(test)]
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for end in chars.by_ref() {
                if end == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(no_color: Option<&str>, force: Option<&str>, term: Option<&str>) -> Env {
        Env {
            no_color: no_color.map(String::from),
            clicolor_force: force.map(String::from),
            term: term.map(String::from),
        }
    }

    #[test]
    fn always_and_never_ignore_everything_else() {
        let hostile = env(Some("1"), None, Some("dumb"));
        assert!(decide(ColorFlag::Always, false, &hostile));
        assert!(decide(ColorFlag::Always, true, &hostile));
        let forcing = env(None, Some("1"), Some("xterm"));
        assert!(!decide(ColorFlag::Never, true, &forcing));
        assert!(!decide(ColorFlag::Never, false, &forcing));
    }

    #[test]
    fn auto_needs_a_terminal() {
        let calm = env(None, None, Some("xterm-256color"));
        assert!(decide(ColorFlag::Auto, true, &calm));
        assert!(!decide(ColorFlag::Auto, false, &calm));
    }

    #[test]
    fn auto_with_no_term_variable_still_colours_a_terminal() {
        assert!(decide(ColorFlag::Auto, true, &env(None, None, None)));
    }

    #[test]
    fn a_non_empty_no_color_turns_auto_off_and_an_empty_one_does_not() {
        assert!(!decide(
            ColorFlag::Auto,
            true,
            &env(Some("1"), None, Some("xterm"))
        ));
        assert!(!decide(
            ColorFlag::Auto,
            true,
            &env(Some("anything"), None, Some("xterm"))
        ));
        assert!(decide(
            ColorFlag::Auto,
            true,
            &env(Some(""), None, Some("xterm"))
        ));
    }

    #[test]
    fn term_dumb_turns_auto_off() {
        assert!(!decide(
            ColorFlag::Auto,
            true,
            &env(None, None, Some("dumb"))
        ));
    }

    #[test]
    fn clicolor_force_turns_auto_on_unless_it_is_empty_or_zero() {
        for (force, want) in [
            (Some("1"), true),
            (Some("yes"), true),
            (Some("0"), false),
            (Some(""), false),
            (None, false),
        ] {
            let e = env(None, force, Some("xterm"));
            assert_eq!(decide(ColorFlag::Auto, false, &e), want, "{force:?}");
        }
    }

    #[test]
    fn clicolor_force_beats_a_pipe_and_term_dumb_but_not_no_color() {
        assert!(decide(
            ColorFlag::Auto,
            false,
            &env(None, Some("1"), Some("dumb"))
        ));
        assert!(!decide(
            ColorFlag::Auto,
            false,
            &env(Some("1"), Some("1"), Some("xterm"))
        ));
    }

    #[test]
    fn the_flag_parses_its_three_words_and_rejects_others() {
        assert_eq!(ColorFlag::parse("auto"), Ok(ColorFlag::Auto));
        assert_eq!(ColorFlag::parse("always"), Ok(ColorFlag::Always));
        assert_eq!(ColorFlag::parse("never"), Ok(ColorFlag::Never));
        let err = ColorFlag::parse("sometimes").unwrap_err();
        assert!(err.contains("auto, always or never"), "{err}");
    }

    #[test]
    fn roles_wrap_text_in_the_chosen_sgr_codes_and_reset() {
        let s = Style::new(true);
        let cases = [
            (s.heading("x"), "\x1b[1;36mx\x1b[0m"),
            (s.command("x"), "\x1b[1;32mx\x1b[0m"),
            (s.id("x"), "\x1b[1;33mx\x1b[0m"),
            (s.meta("x"), "\x1b[2;34mx\x1b[0m"),
            (s.ok("x"), "\x1b[32mx\x1b[0m"),
            (s.note("x"), "\x1b[36mx\x1b[0m"),
            (s.hint("x"), "\x1b[2mx\x1b[0m"),
            (s.bold("x"), "\x1b[1mx\x1b[0m"),
            (s.error("x"), "\x1b[1;31mx\x1b[0m"),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn a_plain_style_and_empty_text_are_left_alone() {
        let plain = Style::PLAIN;
        assert_eq!(plain.id("7"), "7");
        assert_eq!(plain.error("coach:"), "coach:");
        assert_eq!(Style::new(true).id(""), "");
    }
}
