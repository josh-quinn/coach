use crate::config;
use crate::store::SkipReason;
use crate::style::Style;

/// What one command is, how it is called and how to use it. The guide, the per-command help
/// and the parser's list of command names all read this table.
pub struct CommandDoc {
    pub name: &'static str,
    pub alias: Option<&'static str>,
    pub args: &'static str,
    pub summary: &'static str,
    pub details: &'static [&'static str],
    pub examples: &'static [&'static str],
}

pub const COMMANDS: [CommandDoc; 12] = [
    CommandDoc {
        name: "add",
        alias: Some("a"),
        args: "[--group PATH] <text>",
        summary: "save a task, or many with -i (alias: a)",
        details: &[
            "Saves a task and prints its id. It works offline and returns at once.",
            "With -i (or --interactive) alone, type one task per line.",
            "A blank line or Ctrl-D finishes. In -i, start a line with @work/projx",
            "to file just that task in another group.",
            "--group PATH files the task in a group, a folder-like path such as",
            "work or work/projx. Groups are created the first time you use them.",
            "Put --group (and --color) before the text; later words are the task.",
            "Every word after add is the task, so put --color before add.",
        ],
        examples: &[
            "coach add \"buy milk\"",
            "coach a \"call the dentist\"",
            "coach add -i",
            "coach add --group work/projx \"send the invoice\"",
            "coach add -i --group personal",
            "coach --color never add \"write the first paragraph\"",
        ],
    },
    CommandDoc {
        name: "list",
        alias: None,
        args: "[--group PATH]",
        summary: "show your open tasks",
        details: &[
            "Shows open tasks: id, when you added it (24-hour clock), group, text.",
            "Grouped tasks come first, by group, then oldest first. A - means no group.",
            "Times use utc_offset_minutes from the config (default UTC).",
            "--group PATH shows only that group and the groups inside it.",
        ],
        examples: &["coach list", "coach list --group work"],
    },
    CommandDoc {
        name: "plan",
        alias: None,
        args: "[--group PATH] [--mode M]",
        summary: "have Claude sort new tasks into steps",
        details: &[
            "Plans the oldest tasks that have no plan yet, one batch at a time.",
            "Each gets a priority (P1 is highest), a slot (work, after or weekend),",
            "an estimate and 3 to 7 small steps. The first step is the tiniest.",
            "Run it again for the rest. Plans are stored, so nothing is redone.",
            "--group PATH plans only that group and the groups inside it.",
            "At a terminal it first asks planner mode or default mode (Enter takes",
            "plan_mode from the config). Planner mode: tick tasks, answer a few",
            "questions about each, then edit and save its plan. --mode MODE (default",
            "or planner) skips the question. Without a terminal it runs default mode.",
            "Default mode sends task ids and text. Planner mode also sends your answers.",
            "By default the claude CLI runs under your Claude login. With backend: api",
            "it uses ANTHROPIC_API_KEY.",
        ],
        examples: &["coach plan", "coach show 1"],
    },
    CommandDoc {
        name: "show",
        alias: None,
        args: "<id>",
        summary: "show a task's slot, estimate and steps",
        details: &[
            "Shows one task: its slot, priority, estimate and numbered steps.",
            "If the task is not planned yet, it says so.",
        ],
        examples: &["coach show 3"],
    },
    CommandDoc {
        name: "done",
        alias: None,
        args: "<id> [--took MIN]",
        summary: "finish a task; MIN is the minutes it took",
        details: &[
            "Marks a task finished and takes it off your list.",
            "--took MIN records how long it really took. coach uses that to",
            "adjust future estimates, because time is easy to misjudge.",
        ],
        examples: &["coach done 3", "coach done 3 --took 25"],
    },
    CommandDoc {
        name: "skip",
        alias: None,
        args: "<id> <reason>",
        summary: "set a task aside and say why",
        details: &[
            "Sets a task aside. A skip is information, not failure.",
            "Say why with one of the reasons below; coach uses them to suggest",
            "kinder next steps.",
        ],
        examples: &["coach skip 3 frozen", "coach skip 4 low-energy"],
    },
    CommandDoc {
        name: "move",
        alias: None,
        args: "<id> <group|none>",
        summary: "put a task in a group, or take it out of one",
        details: &[
            "Files a task under a group path such as work/projx. The group is",
            "created if it is new. Use none to take the task out of its group.",
        ],
        examples: &["coach move 3 work/projx", "coach move 3 none"],
    },
    CommandDoc {
        name: "groups",
        alias: None,
        args: "",
        summary: "list the groups you have used",
        details: &[
            "Lists every group, including the parents of nested ones, with the",
            "number of open tasks directly in each. --names prints just the paths.",
        ],
        examples: &["coach groups", "coach groups --names"],
    },
    CommandDoc {
        name: "completions",
        alias: None,
        args: "<bash|zsh|fish>",
        summary: "print a shell completion script",
        details: &[
            "Prints a completion script. After --group, -g or coach move <id>,",
            "Tab offers the groups you have used. Load it from your shell's startup",
            "file, for example: eval \"$(coach completions bash)\" (or source <(...)).",
        ],
        examples: &["coach completions zsh", "coach completions fish"],
    },
    CommandDoc {
        name: "morning",
        alias: None,
        args: "",
        summary: "a quick check-in: sleep, energy, mood",
        details: &[
            "Asks sleep, energy and mood from 1 to 5, one line about yesterday",
            "and five optional yes/no self-care questions. Press Enter to skip",
            "any optional one. Your answers stay on this machine.",
        ],
        examples: &["coach morning", "coach help morning"],
    },
    CommandDoc {
        name: "today",
        alias: None,
        args: "[--group PATH]",
        summary: "today's focus: a few tasks and a first step",
        details: &[
            "Shows a few planned tasks for today, each with its first step.",
            "A low-energy check-in gives a lighter day. It needs coach plan to",
            "have run first. It works offline.",
            "--group PATH picks only from that group and the groups inside it.",
        ],
        examples: &["coach today", "coach --color always today"],
    },
    CommandDoc {
        name: "help",
        alias: None,
        args: "[command]",
        summary: "show this guide, or help for one command",
        details: &["Shows the full guide, or help for one command."],
        examples: &["coach help", "coach help skip"],
    },
];

/// Finds a command by its name or alias.
pub fn lookup(word: &str) -> Option<&'static CommandDoc> {
    COMMANDS
        .iter()
        .find(|doc| doc.name == word || doc.alias == Some(word))
}

impl CommandDoc {
    pub fn usage(&self) -> String {
        if self.args.is_empty() {
            format!("coach {}", self.name)
        } else {
            format!("coach {} {}", self.name, self.args)
        }
    }

    fn signature(&self) -> String {
        if self.args.is_empty() {
            self.name.to_string()
        } else {
            format!("{} {}", self.name, self.args)
        }
    }
}

fn skip_reasons(s: &Style) -> Vec<String> {
    let width = SkipReason::ALL
        .iter()
        .map(|r| r.as_str().len())
        .max()
        .unwrap_or(0);
    SkipReason::ALL
        .iter()
        .map(|r| {
            let name = r.as_str();
            format!(
                "  {}{}  {}",
                s.command(name),
                " ".repeat(width - name.len()),
                r.meaning()
            )
        })
        .collect()
}

/// The reasons `coach skip` accepts, one per line, for error messages.
pub fn skip_reasons_plain() -> String {
    skip_reasons(&Style::PLAIN).join("\n")
}

fn push_section(out: &mut Vec<String>, s: &Style, title: &str, body: Vec<String>) {
    if !out.is_empty() {
        out.push(String::new());
    }
    out.push(s.heading(title));
    out.extend(body);
}

fn lines(text: &[&str]) -> Vec<String> {
    text.iter()
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("  {l}")
            }
        })
        .collect()
}

fn usage_lines(s: &Style) -> Vec<String> {
    vec![
        format!(
            "  {} coach [--color WHEN] <command> [arguments]",
            s.meta("usage:")
        ),
        "         coach <command> --help".to_string(),
        "         coach help [command]".to_string(),
    ]
}

fn command_rows(s: &Style) -> Vec<String> {
    let width = COMMANDS
        .iter()
        .map(|d| d.signature().len())
        .max()
        .unwrap_or(0);
    COMMANDS
        .iter()
        .map(|doc| {
            let plain = doc.signature();
            let shown = if doc.args.is_empty() {
                s.command(doc.name)
            } else {
                format!("{} {}", s.command(doc.name), s.meta(doc.args))
            };
            format!(
                "  {shown}{}  {}",
                " ".repeat(width - plain.len()),
                doc.summary
            )
        })
        .collect()
}

fn option_rows(s: &Style) -> Vec<String> {
    let rows = [
        ("-h, --help", "show this guide, or help for one command"),
        ("-V, --version", "show the version"),
        ("--color WHEN", "auto (default), always or never"),
    ];
    let width = rows.iter().map(|(l, _)| l.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(flag, text)| {
            format!(
                "  {}{}  {text}",
                s.command(flag),
                " ".repeat(width - flag.len())
            )
        })
        .collect()
}

fn typical_day(s: &Style) -> Vec<String> {
    let steps = [
        (
            "Capture a task whenever one pops up.",
            "coach add \"call the dentist\"",
        ),
        ("Plan once, in the evening or whenever.", "coach plan"),
        ("Check in each morning, under a minute.", "coach morning"),
        ("See today's few tasks and first steps.", "coach today"),
        (
            "Finish a task, or set it aside kindly.",
            "coach done 3   or   coach skip 3 frozen",
        ),
    ];
    steps
        .iter()
        .enumerate()
        .flat_map(|(i, (what, cmd))| {
            [
                format!("  {}. {what}", i + 1),
                format!("     {}", s.command(cmd)),
            ]
        })
        .collect()
}

fn examples(s: &Style) -> Vec<String> {
    COMMANDS
        .iter()
        .flat_map(|doc| doc.examples)
        .map(|example| format!("  {}", s.command(example)))
        .collect()
}

fn configuration(s: &Style) -> Vec<String> {
    let mut out = lines(&[
        "coach reads one file, created with these defaults on first run and",
        "never rewritten. Edit it by hand. Each line is `key: value`.",
        "The file is ~/.config/jq-tools/coach/config.yaml, or",
        "$TOOLS_CONFIG/coach/config.yaml when TOOLS_CONFIG is set.",
        "",
    ]);
    for key in config::keys() {
        out.push(format!("  {}", s.command(key.name)));
        out.push(format!("      {}", key.meaning));
        out.push(format!(
            "      {}",
            s.meta(&format!("default: {}", key.default))
        ));
        out.push(format!(
            "      {}",
            s.meta(&format!("allowed: {}", key.allowed))
        ));
    }
    out
}

fn two_columns(s: &Style, rows: &[(&str, &str)]) -> Vec<String> {
    let width = rows.iter().map(|(l, _)| l.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(left, right)| {
            format!(
                "  {}{}  {right}",
                s.command(left),
                " ".repeat(width - left.len())
            )
        })
        .collect()
}

fn environment(s: &Style) -> Vec<String> {
    two_columns(
        s,
        &[
            (
                "TOOLS_CONFIG",
                "root folder for config; coach/config.yaml inside",
            ),
            (
                "JQ_TOOLS_CONFIG",
                "older name for TOOLS_CONFIG; used if that is unset",
            ),
            (
                "ANTHROPIC_API_KEY",
                "only for backend: api; never written to disk",
            ),
            ("NO_COLOR", "any non-empty value turns colour off"),
            (
                "CLICOLOR_FORCE",
                "a value other than 0 turns colour on in a pipe",
            ),
        ],
    )
}

fn files(s: &Style) -> Vec<String> {
    two_columns(
        s,
        &[
            (
                "~/.config/jq-tools/coach/config.yaml",
                "settings (hand-edited)",
            ),
            (
                "~/development/coach/coach.db",
                "tasks and check-ins (db_path)",
            ),
        ],
    )
}

fn exit_codes(s: &Style) -> Vec<String> {
    two_columns(
        s,
        &[
            ("0", "all good"),
            ("1", "something went wrong while running"),
            ("2", "the command line was not understood"),
        ],
    )
}

/// The full guide behind `coach --help`.
pub fn guide(s: &Style) -> String {
    let mut out: Vec<String> = Vec::new();
    push_section(
        &mut out,
        s,
        "NAME",
        lines(&[
            "coach - a calm, ADHD-friendly task coach for the terminal.",
            "Capture tasks fast, plan small steps, pick a few for today.",
            "It is a task tool, not therapy or treatment.",
        ]),
    );
    push_section(&mut out, s, "USAGE", usage_lines(s));
    push_section(&mut out, s, "COMMANDS", command_rows(s));
    push_section(&mut out, s, "OPTIONS", option_rows(s));
    push_section(&mut out, s, "A TYPICAL DAY", typical_day(s));
    push_section(&mut out, s, "EXAMPLES", examples(s));
    push_section(&mut out, s, "SKIP REASONS", skip_reasons(s));
    push_section(&mut out, s, "CONFIGURATION", configuration(s));
    push_section(&mut out, s, "ENVIRONMENT", environment(s));
    push_section(&mut out, s, "FILES", files(s));
    push_section(
        &mut out,
        s,
        "PRIVACY",
        lines(&[
            "Only plan sends anything off this machine: task ids and task text, and",
            "in planner mode your answers to its questions, nothing else, and only",
            "when you run it. By default it runs the claude CLI under your",
            "Claude login. With backend: api it calls the Anthropic API with",
            "ANTHROPIC_API_KEY instead. Every other command works offline.",
            "Check-in answers stay on this machine.",
        ]),
    );
    push_section(&mut out, s, "EXIT CODES", exit_codes(s));
    out.join("\n")
}

/// Help for one command, or `None` when the name is not a command.
pub fn command_help(word: &str, s: &Style) -> Option<String> {
    let doc = lookup(word)?;
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "{} - {}",
        s.heading(&format!("coach {}", doc.name)),
        doc.summary
    ));
    let mut usage = vec![format!("  {} {}", s.meta("usage:"), doc.usage())];
    if let Some(alias) = doc.alias {
        usage.push(format!("  {} coach {alias} {}", s.meta("alias:"), doc.args));
    }
    push_section(&mut out, s, "USAGE", usage);
    push_section(&mut out, s, "ABOUT", lines(doc.details));
    if doc.name == "skip" {
        push_section(&mut out, s, "REASONS", skip_reasons(s));
    }
    let examples = doc
        .examples
        .iter()
        .map(|e| format!("  {}", s.command(e)))
        .collect();
    push_section(&mut out, s, "EXAMPLES", examples);
    out.push(String::new());
    out.push(s.hint("Run coach --help for the full guide."));
    Some(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::strip_ansi;

    const WIDTH_LIMIT: usize = 80;

    fn plain_guide() -> String {
        guide(&Style::PLAIN)
    }

    fn assert_fits(text: &str, what: &str) {
        for line in text.lines() {
            assert_eq!(line, line.trim_end(), "{what}: trailing space: {line:?}");
            let width = line.chars().count();
            assert!(width <= WIDTH_LIMIT, "{what}: {width} columns: {line:?}");
        }
    }

    #[test]
    fn the_guide_has_its_sections_in_order() {
        let text = plain_guide();
        let titles = [
            "NAME",
            "USAGE",
            "COMMANDS",
            "OPTIONS",
            "A TYPICAL DAY",
            "EXAMPLES",
            "SKIP REASONS",
            "CONFIGURATION",
            "ENVIRONMENT",
            "FILES",
            "PRIVACY",
            "EXIT CODES",
        ];
        let mut at = 0;
        for title in titles {
            let found = text[at..]
                .find(&format!("\n{title}\n"))
                .or_else(|| (at == 0 && text.starts_with(&format!("{title}\n"))).then_some(0));
            assert!(found.is_some(), "{title} missing or out of order");
            at += found.unwrap() + title.len();
        }
    }

    #[test]
    fn every_command_is_in_the_guide_and_has_its_own_help() {
        let text = plain_guide();
        for doc in &COMMANDS {
            assert!(text.contains(&doc.signature()), "{} not in guide", doc.name);
            let help = command_help(doc.name, &Style::PLAIN)
                .unwrap_or_else(|| panic!("no help for {}", doc.name));
            assert!(help.contains(&format!("usage: {}", doc.usage())), "{help}");
            for example in doc.examples {
                assert!(help.contains(example), "{example} missing from {help}");
            }
        }
        assert!(text.contains("alias: a"), "{text}");
    }

    #[test]
    fn every_config_key_is_in_the_guide_with_its_default_and_allowed_values() {
        let text = plain_guide();
        assert!(!config::keys().is_empty());
        for key in config::keys() {
            for needle in [
                key.name.to_string(),
                format!("default: {}", key.default),
                format!("allowed: {}", key.allowed),
            ] {
                assert!(text.contains(&needle), "{needle} missing");
            }
        }
    }

    #[test]
    fn every_skip_reason_is_in_the_guide_and_in_skip_help() {
        let guide = plain_guide();
        let skip = command_help("skip", &Style::PLAIN).unwrap();
        for reason in SkipReason::ALL {
            for text in [&guide, &skip] {
                assert!(text.contains(reason.as_str()), "{}", reason.as_str());
                assert!(text.contains(reason.meaning()), "{}", reason.meaning());
            }
        }
    }

    #[test]
    fn no_line_is_wider_than_eighty_columns() {
        assert_fits(&plain_guide(), "guide");
        for doc in &COMMANDS {
            assert_fits(&command_help(doc.name, &Style::PLAIN).unwrap(), doc.name);
        }
    }

    #[test]
    fn colour_changes_no_character_or_alignment() {
        let on = Style::new(true);
        let coloured = guide(&on);
        assert!(coloured.contains('\x1b'));
        assert_eq!(strip_ansi(&coloured), plain_guide());
        for doc in &COMMANDS {
            let with = command_help(doc.name, &on).unwrap();
            let without = command_help(doc.name, &Style::PLAIN).unwrap();
            assert_eq!(strip_ansi(&with), without, "{}", doc.name);
        }
    }

    #[test]
    fn lookup_finds_names_and_the_alias_and_nothing_else() {
        assert_eq!(lookup("add").map(|d| d.name), Some("add"));
        assert_eq!(lookup("a").map(|d| d.name), Some("add"));
        assert!(lookup("nope").is_none());
        assert!(command_help("nope", &Style::PLAIN).is_none());
    }

    #[test]
    fn the_privacy_section_says_what_leaves_the_machine() {
        let text = plain_guide();
        for needle in [
            "task ids and task text",
            "Claude login",
            "backend: api",
            "Every other command works offline",
            "stay on this machine",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
    }
}
