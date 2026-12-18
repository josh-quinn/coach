mod anthropic;
mod claude_cli;
mod completions;
mod config;
mod focus;
mod help;
mod interactive;
mod interview;
mod interview_ui;
mod morning;
mod plan;
mod plan_mode;
mod planner_prompts;
mod select;
mod store;
mod style;
mod when;

use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anthropic::AnthropicPlanner;
use claude_cli::ClaudeCliPlanner;
use config::{Backend, Config};
use interview::Conversation;
use morning::MorningError;
use plan_mode::PlanMode;
use store::{SkipReason, Store};
use style::{ColorFlag, Env, Style, decide};

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help(Option<&'static str>),
    Version,
    Add {
        text: String,
        group: Option<String>,
    },
    AddInteractive {
        group: Option<String>,
    },
    List {
        group: Option<String>,
    },
    Done {
        id: i64,
        took: Option<i64>,
    },
    Skip {
        id: i64,
        reason: SkipReason,
    },
    Plan {
        group: Option<String>,
        mode: Option<PlanMode>,
    },
    Show(i64),
    Morning,
    Today {
        group: Option<String>,
    },
    Move {
        id: i64,
        group: Option<String>,
    },
    Groups {
        names: bool,
    },
    Completions(String),
}

/// Turns the command-line arguments (without the program name) into a command.
fn parse(args: &[String]) -> Result<Command, String> {
    let (first, rest) = match args {
        [] => return Ok(Command::Help(None)),
        [a] if a == "--version" || a == "-V" => return Ok(Command::Version),
        [a] if a == "--help" || a == "-h" => return Ok(Command::Help(None)),
        [first, rest @ ..] => (first.as_str(), rest),
    };
    let Some(doc) = help::lookup(first) else {
        let what = if first.starts_with('-') {
            "option"
        } else {
            "command"
        };
        return Err(format!(
            "unknown {what} {first:?}\nrun coach --help to see every command"
        ));
    };
    if asks_for_help(doc, rest) {
        return Ok(Command::Help(Some(doc.name)));
    }
    match doc.name {
        "add" => parse_add(rest),
        "list" => parse_scoped(doc, rest, |group| Command::List { group }),
        "plan" => parse_plan(doc, rest),
        "morning" => no_arguments(doc, rest, Command::Morning),
        "today" => parse_scoped(doc, rest, |group| Command::Today { group }),
        "groups" => match rest {
            [] => Ok(Command::Groups { names: false }),
            [flag] if flag == "--names" => Ok(Command::Groups { names: true }),
            _ => Err(format!("groups takes only --names\nusage: {}", doc.usage())),
        },
        "completions" => match rest {
            [shell] if completions::SHELLS.contains(&shell.as_str()) => {
                Ok(Command::Completions(shell.clone()))
            }
            _ => Err(format!(
                "completions needs one shell: {}\nusage: {}",
                completions::SHELLS.join(", "),
                doc.usage()
            )),
        },
        "move" => parse_move(rest),
        "show" => match rest {
            [id] => Ok(Command::Show(parse_id(id)?)),
            _ => Err("show needs one task id\nusage: coach show <id>".to_string()),
        },
        "done" => parse_done(rest),
        "skip" => parse_skip(rest),
        "help" => parse_help(rest),
        other => unreachable!("{other} is documented but has no parser"),
    }
}

/// `add` takes free text, so only a lone `--help` or `-h` asks for help there.
fn asks_for_help(doc: &help::CommandDoc, rest: &[String]) -> bool {
    let is_help = |w: &String| w == "--help" || w == "-h";
    if doc.name == "add" {
        matches!(rest, [w] if is_help(w))
    } else {
        rest.iter().any(is_help)
    }
}

fn no_arguments(
    doc: &help::CommandDoc,
    rest: &[String],
    command: Command,
) -> Result<Command, String> {
    if rest.is_empty() {
        Ok(command)
    } else {
        Err(format!(
            "{} takes no arguments\nusage: {}",
            doc.name,
            doc.usage()
        ))
    }
}

fn is_group_flag(word: &str) -> bool {
    word == "--group" || word == "-g"
}

/// Takes a leading `--group PATH` (also `-g PATH` or `--group=PATH`) off `words`.
fn take_group(words: &[String]) -> Result<(Option<String>, &[String]), String> {
    match words {
        [flag] if is_group_flag(flag) => {
            Err("--group needs a path\nexample: --group work/projx".to_string())
        }
        [flag, path, rest @ ..] if is_group_flag(flag) => {
            Ok((Some(store::normalize_group(path)?), rest))
        }
        [first, rest @ ..] if first.starts_with("--group=") => {
            let path = &first["--group=".len()..];
            Ok((Some(store::normalize_group(path)?), rest))
        }
        _ => Ok((None, words)),
    }
}

/// `list`, `plan` and `today` take nothing, or one `--group PATH` to look at part of the list.
fn parse_scoped(
    doc: &help::CommandDoc,
    rest: &[String],
    make: fn(Option<String>) -> Command,
) -> Result<Command, String> {
    match take_group(rest)? {
        (group, []) => Ok(make(group)),
        _ => Err(format!(
            "{} takes only --group PATH\nusage: {}",
            doc.name,
            doc.usage()
        )),
    }
}

/// `plan` takes `--group PATH` and `--mode default|planner`, in either order.
fn parse_plan(doc: &help::CommandDoc, rest: &[String]) -> Result<Command, String> {
    let usage_error = || {
        format!(
            "plan takes only --group PATH and --mode default|planner\nusage: {}",
            doc.usage()
        )
    };
    let (mut group, mut mode, mut words) = (None, None, rest);
    while !words.is_empty() {
        if let Some(value) = mode_value(words)? {
            if mode.replace(value.0).is_some() {
                return Err("--mode was given twice".to_string());
            }
            words = &words[value.1..];
        } else {
            let (found, tail) = take_group(words)?;
            if found.is_none() || group.is_some() {
                return Err(usage_error());
            }
            group = found;
            words = tail;
        }
    }
    Ok(Command::Plan { group, mode })
}

/// Reads `--mode VALUE` or `--mode=VALUE` at the start of `words`, with the words it used.
fn mode_value(words: &[String]) -> Result<Option<(PlanMode, usize)>, String> {
    let bad = |v: &str| {
        format!(
            "--mode must be {} or {}, not {v:?}",
            PlanMode::CHOICES[0],
            PlanMode::CHOICES[1]
        )
    };
    let (raw, used) = match words {
        [flag] if flag == "--mode" => {
            return Err("--mode needs a value\nexample: --mode planner".to_string());
        }
        [flag, value, ..] if flag == "--mode" => (value.as_str(), 2),
        [first, ..] if first.starts_with("--mode=") => (&first["--mode=".len()..], 1),
        _ => return Ok(None),
    };
    PlanMode::CHOICES
        .contains(&raw)
        .then(|| PlanMode::parse(raw))
        .flatten()
        .map(|mode| Some((mode, used)))
        .ok_or_else(|| bad(raw))
}

fn parse_move(args: &[String]) -> Result<Command, String> {
    let usage = "usage: coach move <id> <group|none>";
    match args {
        [id, group] => {
            let group = if group == "none" {
                None
            } else {
                Some(store::normalize_group(group)?)
            };
            Ok(Command::Move {
                id: parse_id(id)?,
                group,
            })
        }
        _ => Err(format!("move needs a task id and a group\n{usage}")),
    }
}

/// `add` takes free text. A leading `--group PATH` files it; a lone `-i` (before or after the
/// group) starts interactive mode. Anywhere else those words are part of the task.
fn parse_add(words: &[String]) -> Result<Command, String> {
    let is_i = |w: &String| w == "-i" || w == "--interactive";
    let (group, rest) = take_group(words)?;
    match rest {
        [i] if is_i(i) => return Ok(Command::AddInteractive { group }),
        [i, tail @ ..] if is_i(i) && group.is_none() && !tail.is_empty() => {
            if let Ok((Some(group), [])) = take_group(tail) {
                return Ok(Command::AddInteractive { group: Some(group) });
            }
        }
        _ => {}
    }
    let text = rest.join(" ");
    let text = text.trim();
    if text.is_empty() {
        Err("add needs some text\nusage: coach add [--group <path>] <text>".to_string())
    } else {
        Ok(Command::Add {
            text: text.to_string(),
            group,
        })
    }
}

fn parse_help(rest: &[String]) -> Result<Command, String> {
    match rest {
        [] => Ok(Command::Help(None)),
        [word] => help::lookup(word)
            .map(|doc| Command::Help(Some(doc.name)))
            .ok_or_else(|| {
                format!("unknown command {word:?}\nrun coach --help to see every command")
            }),
        _ => Err("help takes one command name\nusage: coach help [command]".to_string()),
    }
}

fn parse_id(word: &str) -> Result<i64, String> {
    word.parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("{word:?} is not a task id; ids are positive numbers"))
}

fn parse_done(args: &[String]) -> Result<Command, String> {
    let mut id = None;
    let mut took = None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == "--took" {
            let value = words
                .next()
                .ok_or("--took needs a number of minutes, for example --took 25")?;
            match value.parse::<i64>() {
                Ok(minutes) if minutes > 0 => took = Some(minutes),
                _ => {
                    return Err(format!(
                        "--took needs a whole number of minutes above 0, not {value:?}"
                    ));
                }
            }
        } else if id.is_none() {
            id = Some(parse_id(word)?);
        } else {
            return Err(format!(
                "unexpected {word:?}\nusage: coach done <id> [--took MIN]"
            ));
        }
    }
    let id = id.ok_or("done needs a task id\nusage: coach done <id> [--took MIN]")?;
    Ok(Command::Done { id, took })
}

fn parse_skip(args: &[String]) -> Result<Command, String> {
    let help = || {
        format!(
            "usage: coach skip <id> <reason>\nreasons:\n{}",
            help::skip_reasons_plain()
        )
    };
    match args {
        [id, reason] => {
            let id = parse_id(id)?;
            let reason = SkipReason::parse(reason).map_err(|e| format!("{e}\n{}", help()))?;
            Ok(Command::Skip { id, reason })
        }
        [] => Err(format!("skip needs a task id and a reason\n{}", help())),
        [_] => Err(format!("skip needs a reason\n{}", help())),
        _ => Err(format!("skip takes an id and one reason\n{}", help())),
    }
}

/// Runs a command that needs the store and returns the text to print.
fn execute(command: Command, store: &Store, style: &Style) -> Result<String, String> {
    match command {
        Command::Add { text, group } => {
            let task = store.add(&text, group.as_deref())?;
            Ok(format!("added {}", style.id(&task.id.to_string())))
        }
        Command::Move { id, group } => {
            store.set_group(id, group.as_deref())?;
            Ok(match group {
                Some(path) => format!("moved {} to {path}", style.id(&id.to_string())),
                None => format!("moved {} out of its group", style.id(&id.to_string())),
            })
        }
        Command::Groups { names: true } => {
            let groups = store.groups()?;
            Ok(groups
                .into_iter()
                .map(|(path, _)| path)
                .collect::<Vec<_>>()
                .join("\n"))
        }
        Command::Groups { names: false } => {
            let groups = store.groups()?;
            if groups.is_empty() {
                return Ok("no groups yet\ntry: coach add --group work \"first task\"".to_string());
            }
            let lines: Vec<String> = groups
                .iter()
                .map(|(path, open)| format!("{path}  {}", style.meta(&format!("{open} open"))))
                .collect();
            Ok(lines.join("\n"))
        }
        Command::Done { id, took } => {
            store.complete(id, took)?;
            Ok(format!("done {}", style.id(&id.to_string())))
        }
        Command::Skip { id, reason } => {
            store.skip(id, reason)?;
            Ok(format!("skipped {}", style.id(&id.to_string())))
        }
        Command::Show(id) => show(store, id, style),
        Command::Help(_)
        | Command::Version
        | Command::Plan { .. }
        | Command::Morning
        | Command::Today { .. }
        | Command::AddInteractive { .. }
        | Command::List { .. }
        | Command::Completions(_) => {
            unreachable!("handled before execute")
        }
    }
}

/// One row per open task: id, when it was added, its group (`-` for none), then the text.
/// Grouped tasks come first by group path, then oldest first; ungrouped tasks come last.
fn list_output(
    store: &Store,
    group: Option<&str>,
    utc_offset_minutes: i32,
    style: &Style,
) -> Result<String, String> {
    let tasks = store.list(group)?;
    if tasks.is_empty() {
        return Ok(match group {
            Some(path) => format!("no tasks in {path}"),
            None => "no tasks".to_string(),
        });
    }
    let id_width = tasks
        .iter()
        .map(|t| t.id.to_string().len())
        .max()
        .unwrap_or(0);
    let group_width = tasks
        .iter()
        .map(|t| t.group.as_deref().unwrap_or("-").len())
        .max()
        .unwrap_or(1);
    let lines: Vec<String> = tasks
        .iter()
        .map(|t| {
            let id = t.id.to_string();
            let path = t.group.as_deref().unwrap_or("-");
            format!(
                "{}{}  {}  {}{}  {}",
                style.id(&id),
                " ".repeat(id_width - id.len()),
                style.meta(&when::format(t.created_at, utc_offset_minutes)),
                style.note(path),
                " ".repeat(group_width - path.len()),
                t.text
            )
        })
        .collect();
    Ok(lines.join("\n"))
}

fn show(store: &Store, id: i64, style: &Style) -> Result<String, String> {
    let task = store.get(id)?.ok_or_else(|| format!("no task {id}"))?;
    let title = format!(
        "{}  {}",
        style.id(&id.to_string()),
        style.heading(&task.text)
    );
    let (Some(slot), Some(priority), Some(estimate)) =
        (task.slot, task.priority, task.estimate_min)
    else {
        return Ok(format!(
            "{title}\n{}",
            style.hint("not planned yet (run coach plan)")
        ));
    };
    let steps: Vec<String> = store
        .steps(id)?
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{} {step}", style.id(&format!("{}.", i + 1))))
        .collect();
    let mut text = format!(
        "{title}\n{} {}\n{} P{priority}\n{} ~{estimate} min\n\n{}",
        style.meta("slot:"),
        slot.as_str(),
        style.meta("priority:"),
        style.meta("estimate:"),
        steps.join("\n")
    );
    if let Some(notes) = store.plan_notes(id)? {
        text.push_str(&format!(
            "\n\n{} {}\n{} {}",
            style.meta("if-then:"),
            notes.if_then,
            style.meta("if it goes wrong:"),
            notes.obstacle_plan
        ));
    }
    Ok(text)
}

fn claude_planner(config: &Config) -> Result<ClaudeCliPlanner, String> {
    let mut planner = ClaudeCliPlanner::new(&config.claude_command, &config.model, &config.effort)?;
    if let Some(ms) = std::env::var("COACH_INTERNAL_CLAUDE_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        planner = planner.with_timeout(Duration::from_millis(ms));
    }
    Ok(planner)
}

fn plan_command(
    config: &Config,
    store: &Store,
    key: Option<String>,
    group: Option<&str>,
    style: &Style,
) -> Result<String, String> {
    match config.backend()? {
        Backend::Claude => plan::run(store, &claude_planner(config)?, group, style),
        Backend::Api => {
            let key = key
                .filter(|k| !k.is_empty())
                .ok_or("set ANTHROPIC_API_KEY to use plan")?;
            let planner =
                AnthropicPlanner::new(&config.api_url, &config.model, &config.effort, &key)?;
            plan::run(store, &planner, group, style)
        }
    }
}

/// Builds the backend the interview talks to, the same way `plan` builds its own.
fn conversation(config: &Config, key: Option<String>) -> Result<Box<dyn Conversation>, String> {
    match config.backend()? {
        Backend::Claude => Ok(Box::new(claude_planner(config)?)),
        Backend::Api => {
            let key = key
                .filter(|k| !k.is_empty())
                .ok_or("set ANTHROPIC_API_KEY to use plan")?;
            Ok(Box::new(AnthropicPlanner::new(
                &config.api_url,
                &config.model,
                &config.effort,
                &key,
            )?))
        }
    }
}

/// Planner mode: tick tasks, then an interview and an editable plan for each, saved one at a time.
fn planner_command(
    store: &Store,
    group: Option<&str>,
    chooser: &dyn select::Chooser,
    conversation: &dyn Conversation,
    ui: &dyn interview::Ui,
    style: &Style,
) -> Result<String, String> {
    let tasks = store.unplanned(group)?;
    if tasks.is_empty() {
        return Ok("nothing to plan right now. Every open task already has a plan.".to_string());
    }
    let chosen = select::choose_tasks(&tasks, chooser)?;
    if chosen.is_empty() {
        return Ok("nothing chosen, so nothing changed.".to_string());
    }
    let (mut lines, mut minutes, mut skipped) = (Vec::new(), 0, 0);
    for task in &chosen {
        println!("\nTask {}: {}", task.id, task.text);
        let outcome = interview::interview_task(task, conversation, ui).map_err(|e| {
            format!(
                "{e}{}",
                if lines.is_empty() {
                    String::new()
                } else {
                    format!(" ({} saved before this one)", lines.len())
                }
            )
        })?;
        match outcome {
            interview::Outcome::Save(proposal) => {
                store.save_plan_with_notes(&proposal.plan, &proposal.notes)?;
                minutes += proposal.plan.estimate_min;
                lines.push(format!(
                    "{}  {}  {}  {}  {}",
                    style.id(&proposal.plan.id.to_string()),
                    style.meta(&format!("P{}", proposal.plan.priority)),
                    style.meta(proposal.plan.slot.as_str()),
                    style.meta(&format!("~{} min", proposal.plan.estimate_min)),
                    proposal.plan.steps[0].trim()
                ));
            }
            interview::Outcome::Skip => skipped += 1,
            interview::Outcome::Stop => break,
        }
    }
    lines.push(match (lines.len(), skipped) {
        (0, _) => "nothing was saved.".to_string(),
        (n, 0) => format!("planned {n} task{}, about {minutes} min in all", plural(n)),
        (n, s) => format!(
            "planned {n} task{}, about {minutes} min in all ({s} skipped)",
            plural(n)
        ),
    });
    Ok(lines.join("\n"))
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn today_command(
    config: &Config,
    store: &Store,
    group: Option<&str>,
    style: &Style,
) -> Result<String, String> {
    let settings = config.focus_settings()?;
    let input = focus::gather(store, store::now_unix(), settings, group)?;
    Ok(focus::render(&focus::pick(&input), style))
}

fn open() -> Result<(Config, Store), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is not set")?;
    let env = |name| std::env::var(name).ok();
    let root = config::resolve_root(
        env("TOOLS_CONFIG").as_deref(),
        env("JQ_TOOLS_CONFIG").as_deref(),
        &home,
    );
    let config = config::load_or_create(&root, &home)?;
    let store = Store::open(&config.db_path)?;
    Ok((config, store))
}

fn morning_command(out: &Style, err: &Style) -> ExitCode {
    let result = open().map_err(MorningError::Failed).and_then(|(_, store)| {
        morning::run(
            &store,
            &mut io::stdin().lock(),
            &mut io::stdout().lock(),
            out,
        )
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(MorningError::Input(message)) => {
            print_error(err, &message);
            ExitCode::from(2)
        }
        Err(MorningError::Failed(message)) => {
            print_error(err, &message);
            ExitCode::FAILURE
        }
    }
}

fn add_interactive_command(group: Option<String>, out: &Style, err: &Style) -> ExitCode {
    let result = open().and_then(|(_, store)| {
        if io::stdin().is_terminal() {
            interactive::run_terminal(&store, &mut io::stdout().lock(), out, group.as_deref())
        } else {
            interactive::run(
                &store,
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
                out,
                false,
                group.as_deref(),
            )
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            print_error(err, &message);
            ExitCode::FAILURE
        }
    }
}
fn print_error(style: &Style, message: &str) {
    eprintln!("{} {message}", style.error("coach:"));
}

const COLOR_NEEDS_A_VALUE: &str = "--color needs auto, always or never";

/// Pulls `--color WHEN` out of the arguments, before or after the command. Every word after
/// `add` is task text, so a `--color` there stays part of the task.
fn split_color(args: &[String]) -> Result<(ColorFlag, Vec<String>), String> {
    let mut flag = ColorFlag::Auto;
    let mut rest = Vec::new();
    let mut command: Option<&str> = None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let task_text = matches!(command, Some("add" | "a"));
        let value = match word.as_str() {
            "--color" if !task_text => Some(words.next().ok_or(COLOR_NEEDS_A_VALUE)?.as_str()),
            other if !task_text => other.strip_prefix("--color="),
            _ => None,
        };
        if let Some(value) = value {
            flag = ColorFlag::parse(value)?;
            continue;
        }
        if command.is_none() && !word.starts_with('-') {
            command = Some(word);
        }
        rest.push(word.clone());
    }
    Ok((flag, rest))
}

fn main() -> ExitCode {
    // Opengrep's rust.lang.security.args warns that argv[0] can't be trusted; it is skipped
    // here and no argument is used for a security decision.
    let args: Vec<String> = std::env::args().skip(1).collect(); // nosemgrep
    let env = Env::from_process();
    let err_tty = io::stderr().is_terminal();
    let (flag, args) = match split_color(&args) {
        Ok(split) => split,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let out_style = Style::new(decide(flag, io::stdout().is_terminal(), &env));
    let err_style = Style::new(decide(flag, err_tty, &env));
    let command = match parse(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let style = &out_style;
    let result = match command {
        Command::Help(None) => Ok(help::guide(style)),
        Command::Help(Some(name)) => {
            help::command_help(name, style).ok_or_else(|| format!("no help for {name}"))
        }
        Command::Version => Ok(format!("coach {}", env!("CARGO_PKG_VERSION"))),
        Command::Completions(shell) => completions::script(&shell)
            .map(|text| text.trim_end().to_string())
            .ok_or_else(|| format!("no completions for {shell}")),
        Command::Plan { group, mode } => open().and_then(|(config, store)| {
            let mode = plan_mode::choose(
                mode,
                config.plan_mode()?,
                io::stdin().is_terminal(),
                |configured| plan_mode::ask(&mut io::stdin().lock(), &mut io::stdout(), configured),
            )
            .map_err(|e| e.to_string())?;
            if mode == PlanMode::Planner {
                if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
                    return Err("planner mode needs a terminal; \
                                run coach plan --mode default"
                        .to_string());
                }
                let conversation = conversation(&config, std::env::var("ANTHROPIC_API_KEY").ok())?;
                return planner_command(
                    &store,
                    group.as_deref(),
                    &select::Terminal,
                    conversation.as_ref(),
                    &interview_ui::Terminal,
                    style,
                );
            }
            plan_command(
                &config,
                &store,
                std::env::var("ANTHROPIC_API_KEY").ok(),
                group.as_deref(),
                style,
            )
        }),
        Command::Morning => return morning_command(&out_style, &err_style),
        Command::AddInteractive { group } => {
            return add_interactive_command(group, &out_style, &err_style);
        }
        Command::List { group } => open().and_then(|(config, store)| {
            // A bad focus setting is reported by `today`; list falls back to UTC.
            let offset = config.focus_settings().map_or(0, |s| s.utc_offset_minutes);
            list_output(&store, group.as_deref(), offset, style)
        }),
        Command::Today { group } => open()
            .and_then(|(config, store)| today_command(&config, &store, group.as_deref(), style)),
        command => open().and_then(|(_, store)| execute(command, &store, style)),
    };
    match result {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            print_error(&err_style, &message);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;
    use crate::store::Task;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn temp_store(name: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("coach-main-{name}-{}", std::process::id())); // nosemgrep
        let _ = std::fs::remove_dir_all(&dir);
        (Store::open(&dir.join("coach.db")).unwrap(), dir)
    }

    #[test]
    fn version_and_help_parse() {
        assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
        assert_eq!(parse(&args(&["-V"])), Ok(Command::Version));
        assert_eq!(parse(&[]), Ok(Command::Help(None)));
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help(None)));
        assert_eq!(parse(&args(&["-h"])), Ok(Command::Help(None)));
        assert_eq!(parse(&args(&["help"])), Ok(Command::Help(None)));
    }

    #[test]
    fn plan_takes_group_and_mode_in_either_order() {
        let plan = |group: Option<&str>, mode| Command::Plan {
            group: group.map(String::from),
            mode,
        };
        assert_eq!(parse(&args(&["plan"])), Ok(plan(None, None)));
        assert_eq!(
            parse(&args(&["plan", "--mode", "planner"])),
            Ok(plan(None, Some(PlanMode::Planner)))
        );
        assert_eq!(
            parse(&args(&["plan", "--mode=default", "--group", "work"])),
            Ok(plan(Some("work"), Some(PlanMode::Default)))
        );
        assert_eq!(
            parse(&args(&["plan", "--group=work", "--mode", "planner"])),
            Ok(plan(Some("work"), Some(PlanMode::Planner)))
        );
    }

    /// Ticks the given positions, or cancels with `None`.
    struct Ticks(Option<Vec<usize>>);

    impl select::Chooser for Ticks {
        fn pick(&self, _: &[String]) -> Result<Option<Vec<usize>>, String> {
            Ok(self.0.clone())
        }
        fn confirm(&self, _: &str) -> Result<bool, String> {
            Ok(true)
        }
    }

    /// Always proposes the same plan; counts its calls.
    struct Proposes(std::cell::Cell<usize>);

    impl Conversation for Proposes {
        fn next(&self, task: &Task, _: &[interview::Turn], _: usize) -> Result<String, String> {
            self.0.set(self.0.get() + 1);
            Ok(serde_json::json!({
                "kind": "proposal", "question": "", "priority": 2, "slot": "after",
                "estimate_min": 15,
                "steps": [format!("open {}", task.text), "do the main part", "put it away"],
                "if_then": "If it is 7pm, then I start.",
                "obstacle_plan": "If I drift, then I set a timer."
            })
            .to_string())
        }
    }

    /// Saves each proposal as it is, except that it can skip or stop at a given task.
    struct Decides {
        skip: Option<i64>,
        stop: Option<i64>,
    }

    impl interview::Ui for Decides {
        fn thinking(&self) {}
        fn ask(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("ok".into()))
        }
        fn review(
            &self,
            p: &interview::Proposal,
            _: &dyn Fn(&interview::Proposal) -> Result<(), String>,
        ) -> Result<interview::Review, String> {
            Ok(match p.plan.id {
                id if Some(id) == self.skip => interview::Review::Skip,
                id if Some(id) == self.stop => interview::Review::Stop,
                _ => interview::Review::Save(p.clone()),
            })
        }
    }

    fn planner(
        store: &Store,
        ticks: Option<Vec<usize>>,
        ui: &Decides,
    ) -> (Result<String, String>, usize) {
        let model = Proposes(std::cell::Cell::new(0));
        let got = planner_command(store, None, &Ticks(ticks), &model, ui, &Style::PLAIN);
        (got, model.0.get())
    }

    #[test]
    fn planner_mode_with_nothing_to_plan_or_nothing_chosen_changes_nothing() {
        let (store, dir) = temp_store("planner-empty");
        let none = Decides {
            skip: None,
            stop: None,
        };
        let (got, calls) = planner(&store, None, &none);
        assert!(got.unwrap().contains("nothing to plan"));
        store.add("a", None).unwrap();
        let (got, calls_after) = planner(&store, None, &none);
        assert_eq!(got.unwrap(), "nothing chosen, so nothing changed.");
        assert_eq!((calls, calls_after), (0, 0), "the model is not called");
        assert_eq!(store.unplanned(None).unwrap().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn planner_mode_saves_each_chosen_task_with_its_notes_and_leaves_the_rest() {
        let (store, dir) = temp_store("planner-save");
        for text in ["a", "b", "c"] {
            store.add(text, None).unwrap();
        }
        let (got, calls) = planner(
            &store,
            Some(vec![0, 2]),
            &Decides {
                skip: None,
                stop: None,
            },
        );
        let got = got.unwrap();
        assert!(
            got.ends_with("planned 2 tasks, about 30 min in all"),
            "{got}"
        );
        assert!(
            got.starts_with("1  P2  after  ~15 min  open a\n3  P2"),
            "{got}"
        );
        assert_eq!(calls, 2);
        assert_eq!(store.unplanned(None).unwrap().len(), 1);
        let shown = show(&store, 3, &Style::PLAIN).unwrap();
        assert!(
            shown.contains("if-then: If it is 7pm, then I start."),
            "{shown}"
        );
        assert_eq!(store.steps(1).unwrap().len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skipping_leaves_a_task_unplanned_and_stopping_keeps_what_was_saved() {
        let (store, dir) = temp_store("planner-stop");
        for text in ["a", "b", "c"] {
            store.add(text, None).unwrap();
        }
        let ticks = Some(vec![0, 1, 2]);
        let (got, _) = planner(
            &store,
            ticks.clone(),
            &Decides {
                skip: Some(2),
                stop: None,
            },
        );
        let got = got.unwrap();
        assert!(
            got.ends_with("planned 2 tasks, about 30 min in all (1 skipped)"),
            "{got}"
        );
        assert_eq!(store.unplanned(None).unwrap().len(), 1);
        let (store2, dir2) = temp_store("planner-stop2");
        for text in ["a", "b", "c"] {
            store2.add(text, None).unwrap();
        }
        let (got, calls) = planner(
            &store2,
            ticks,
            &Decides {
                skip: None,
                stop: Some(2),
            },
        );
        assert!(
            got.unwrap()
                .ends_with("planned 1 task, about 15 min in all")
        );
        assert_eq!(calls, 2, "stopping ends the run");
        assert_eq!(store2.unplanned(None).unwrap().len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(dir2).unwrap();
    }

    #[test]
    fn a_failing_interview_stops_the_run_and_says_how_many_were_saved() {
        struct FailsOnSecond(std::cell::Cell<usize>);
        impl Conversation for FailsOnSecond {
            fn next(
                &self,
                t: &Task,
                turns: &[interview::Turn],
                left: usize,
            ) -> Result<String, String> {
                self.0.set(self.0.get() + 1);
                if self.0.get() == 2 {
                    return Err("claude took longer than 120 seconds".into());
                }
                Proposes(std::cell::Cell::new(0)).next(t, turns, left)
            }
        }
        let (store, dir) = temp_store("planner-fail");
        for text in ["a", "b"] {
            store.add(text, None).unwrap();
        }
        let err = planner_command(
            &store,
            None,
            &Ticks(Some(vec![0, 1])),
            &FailsOnSecond(std::cell::Cell::new(0)),
            &Decides {
                skip: None,
                stop: None,
            },
            &Style::PLAIN,
        )
        .unwrap_err();
        assert_eq!(
            err,
            "claude took longer than 120 seconds (1 saved before this one)"
        );
        assert_eq!(store.unplanned(None).unwrap().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn plan_rejects_a_bad_or_repeated_mode_and_stray_words() {
        for (words, want) in [
            (&["plan", "--mode"][..], "--mode needs a value"),
            (
                &["plan", "--mode", "p"],
                "--mode must be default or planner",
            ),
            (
                &["plan", "--mode=Planner"],
                "--mode must be default or planner",
            ),
            (&["plan", "--mode", "default", "--mode", "planner"], "twice"),
            (&["plan", "--group", "a", "--group", "b"], "takes only"),
            (&["plan", "extra"], "takes only"),
        ] {
            let err = parse(&args(words)).unwrap_err();
            assert!(err.contains(want), "{words:?}: {err}");
        }
    }

    #[test]
    fn morning_parses_and_takes_no_arguments() {
        assert_eq!(parse(&args(&["morning"])), Ok(Command::Morning));
        assert!(parse(&args(&["morning", "extra"])).is_err());
    }

    #[test]
    fn today_parses_and_takes_no_arguments() {
        assert_eq!(parse(&args(&["today"])), Ok(Command::Today { group: None }));
        assert!(parse(&args(&["today", "extra"])).is_err());
    }

    #[test]
    fn add_joins_remaining_args_and_trims() {
        assert_eq!(
            parse(&args(&["add", "buy", "milk"])),
            Ok(Command::Add {
                text: "buy milk".into(),
                group: None
            })
        );
        assert_eq!(
            parse(&args(&["a", "  call mum "])),
            Ok(Command::Add {
                text: "call mum".into(),
                group: None
            })
        );
    }

    #[test]
    fn add_dash_i_alone_is_interactive_but_inside_a_task_it_is_text() {
        for flag in ["-i", "--interactive"] {
            assert_eq!(
                parse(&args(&["add", flag])),
                Ok(Command::AddInteractive { group: None })
            );
            assert_eq!(
                parse(&args(&["a", flag])),
                Ok(Command::AddInteractive { group: None })
            );
        }
        assert_eq!(
            parse(&args(&["add", "-i", "later"])),
            Ok(Command::Add {
                text: "-i later".into(),
                group: None
            })
        );
    }

    #[test]
    fn add_with_blank_text_is_a_usage_error() {
        assert!(
            parse(&args(&["add"]))
                .unwrap_err()
                .starts_with("add needs some text")
        );
        assert!(parse(&args(&["add", "  ", ""])).is_err());
    }

    #[test]
    fn unknown_arguments_are_an_error() {
        let err = parse(&args(&["--bogus"])).unwrap_err();
        assert!(err.starts_with("unknown option \"--bogus\""), "{err}");
        let err = parse(&args(&["frobnicate"])).unwrap_err();
        assert!(err.starts_with("unknown command \"frobnicate\""), "{err}");
        assert!(err.contains("coach --help"), "{err}");
        assert!(parse(&args(&["list", "extra"])).is_err());
    }

    #[test]
    fn done_parses_id_and_optional_minutes_in_either_order() {
        let done = |id, took| Ok(Command::Done { id, took });
        assert_eq!(parse(&args(&["done", "3"])), done(3, None));
        assert_eq!(
            parse(&args(&["done", "3", "--took", "25"])),
            done(3, Some(25))
        );
        assert_eq!(
            parse(&args(&["done", "--took", "25", "3"])),
            done(3, Some(25))
        );
    }

    #[test]
    fn done_rejects_bad_minutes_and_ids() {
        for bad in [
            &["done", "1", "--took", "0"][..],
            &["done", "1", "--took", "-3"],
            &["done", "1", "--took", "abc"],
            &["done", "1", "--took", "2.5"],
            &["done", "1", "--took"],
            &["done"],
            &["done", "abc"],
            &["done", "0"],
            &["done", "1", "2"],
        ] {
            assert!(parse(&args(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn skip_parses_every_reason_and_lists_them_when_it_cannot() {
        for reason in SkipReason::ALL {
            assert_eq!(
                parse(&args(&["skip", "2", reason.as_str()])),
                Ok(Command::Skip { id: 2, reason })
            );
        }
        for bad in [&["skip", "2", "nonsense"][..], &["skip", "2"], &["skip"]] {
            let err = parse(&args(bad)).unwrap_err();
            for reason in SkipReason::ALL {
                assert!(
                    err.contains(reason.as_str()) && err.contains(reason.meaning()),
                    "{err}"
                );
            }
        }
        assert!(parse(&args(&["skip", "x", "frozen"])).is_err());
        assert!(parse(&args(&["skip", "1", "frozen", "extra"])).is_err());
    }

    #[test]
    fn done_and_skip_leave_the_list_and_cannot_be_repeated() {
        let (store, dir) = temp_store("close");
        for text in ["a", "b", "c"] {
            execute(
                Command::Add {
                    text: text.into(),
                    group: None,
                },
                &store,
                &Style::PLAIN,
            )
            .unwrap();
        }
        let done = Command::Done {
            id: 1,
            took: Some(25),
        };
        let skip = Command::Skip {
            id: 2,
            reason: SkipReason::Frozen,
        };
        assert_eq!(
            execute(done, &store, &Style::PLAIN),
            Ok("done 1".to_string())
        );
        assert_eq!(
            execute(skip, &store, &Style::PLAIN),
            Ok("skipped 2".to_string())
        );
        let left = list_output(&store, None, 0, &Style::PLAIN).unwrap();
        assert_eq!(rows(&left), ["3 - c"]);
        let again = execute(Command::Done { id: 1, took: None }, &store, &Style::PLAIN);
        assert_eq!(again, Err("no open task 1".to_string()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_reports_empty_store_then_tasks_in_order() {
        let (store, dir) = temp_store("list");
        assert_eq!(
            list_output(&store, None, 0, &Style::PLAIN),
            Ok("no tasks".to_string())
        );
        execute(
            Command::Add {
                text: "buy milk".into(),
                group: None,
            },
            &store,
            &Style::PLAIN,
        )
        .unwrap();
        execute(
            Command::Add {
                text: "call mum".into(),
                group: None,
            },
            &store,
            &Style::PLAIN,
        )
        .unwrap();
        let out = list_output(&store, None, 0, &Style::PLAIN).unwrap();
        assert_eq!(rows(&out), ["1 - buy milk", "2 - call mum"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Reduces list rows to `id group text`, dropping the time the task was added.
    fn rows(out: &str) -> Vec<String> {
        out.lines()
            .map(|line| {
                let w: Vec<&str> = line.split_whitespace().collect();
                format!("{} {} {}", w[0], w[5], w[6..].join(" "))
            })
            .collect()
    }

    #[test]
    fn list_rows_show_id_time_group_and_text_grouped_first_then_oldest() {
        let (store, dir) = temp_store("list-rows");
        for (text, group) in [
            ("loose", None),
            ("later work", Some("work/project-1")),
            ("personal one", Some("personal")),
            ("first work", Some("work/project-1")),
        ] {
            store.add(text, group).unwrap();
        }
        let out = list_output(&store, None, 0, &Style::PLAIN).unwrap();
        assert_eq!(
            rows(&out),
            [
                "3 personal personal one",
                "2 work/project-1 later work",
                "4 work/project-1 first work",
                "1 - loose",
            ]
        );
        let first = out.lines().next().unwrap();
        let shape = |c: char, i: usize| {
            first
                .split_whitespace()
                .nth(i)
                .is_some_and(|w| w.contains(c))
        };
        assert!(shape(':', 4), "{first}");
        assert!(
            first.starts_with("3  ") && first.contains("  personal      "),
            "columns line up: {first:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_colours_the_id_time_and_group_without_changing_the_text() {
        let (store, dir) = temp_store("list-colour");
        store.add("buy milk", Some("work")).unwrap();
        let coloured = list_output(&store, None, 0, &Style::new(true)).unwrap();
        let plain = list_output(&store, None, 0, &Style::PLAIN).unwrap();
        assert!(coloured.starts_with("\x1b[1;33m1\x1b[0m  "), "{coloured:?}");
        assert_eq!(style::strip_ansi(&coloured), plain);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Splits an example line the way a shell would, enough for plain and double-quoted words.
    fn shell_words(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word = String::new();
        let (mut quoted, mut started) = (false, false);
        for c in line.chars() {
            match c {
                '"' => {
                    quoted = !quoted;
                    started = true;
                }
                ' ' if !quoted => {
                    if started {
                        words.push(std::mem::take(&mut word));
                    }
                    started = false;
                }
                c => {
                    word.push(c);
                    started = true;
                }
            }
        }
        if started {
            words.push(word);
        }
        words
    }

    #[test]
    fn every_documented_command_parses_and_every_example_is_runnable() {
        for doc in &help::COMMANDS {
            for example in doc.examples {
                let words = shell_words(example);
                assert_eq!(words[0], "coach", "{example}");
                let result = split_color(&words[1..]).and_then(|(_, rest)| parse(&rest));
                assert!(result.is_ok(), "{example}: {result:?}");
            }
        }
    }

    #[test]
    fn every_command_has_help_by_flag_and_by_the_help_command() {
        for doc in &help::COMMANDS {
            let want = Ok(Command::Help(Some(doc.name)));
            for form in [
                vec![doc.name, "--help"],
                vec![doc.name, "-h"],
                vec!["help", doc.name],
            ] {
                assert_eq!(parse(&args(&form)), want, "{form:?}");
            }
        }
        assert_eq!(
            parse(&args(&["a", "--help"])),
            Ok(Command::Help(Some("add")))
        );
        assert_eq!(
            parse(&args(&["done", "3", "--help"])),
            Ok(Command::Help(Some("done")))
        );
    }

    #[test]
    fn add_keeps_help_looking_words_that_are_part_of_a_task() {
        assert_eq!(
            parse(&args(&["add", "explain", "--help", "to", "Sam"])),
            Ok(Command::Add {
                text: "explain --help to Sam".into(),
                group: None
            })
        );
    }

    #[test]
    fn help_for_an_unknown_command_or_with_extra_words_is_a_usage_error() {
        let err = parse(&args(&["help", "nope"])).unwrap_err();
        assert!(err.contains("unknown command") && err.contains("coach --help"));
        assert!(parse(&args(&["help", "add", "list"])).is_err());
    }

    fn split(list: &[&str]) -> Result<(ColorFlag, Vec<String>), String> {
        split_color(&args(list))
    }

    #[test]
    fn color_is_taken_out_before_or_after_the_command() {
        let list = args(&["list"]);
        for form in [
            &["--color", "always", "list"][..],
            &["list", "--color", "always"],
            &["--color=always", "list"],
            &["list", "--color=always"],
        ] {
            assert_eq!(
                split(form),
                Ok((ColorFlag::Always, list.clone())),
                "{form:?}"
            );
        }
        assert_eq!(split(&["list"]), Ok((ColorFlag::Auto, list.clone())));
        assert_eq!(
            split(&["--color", "never", "done", "3", "--took", "5"]),
            Ok((ColorFlag::Never, args(&["done", "3", "--took", "5"])))
        );
        assert_eq!(
            split(&["--color", "never"]),
            Ok((ColorFlag::Never, Vec::new()))
        );
    }

    #[test]
    fn words_after_add_are_task_text_even_when_they_look_like_the_flag() {
        assert_eq!(
            split(&["add", "paint", "--color", "red"]),
            Ok((ColorFlag::Auto, args(&["add", "paint", "--color", "red"])))
        );
        assert_eq!(
            split(&["--color", "never", "a", "x", "--color=always"]),
            Ok((ColorFlag::Never, args(&["a", "x", "--color=always"])))
        );
    }

    #[test]
    fn a_missing_or_bad_color_value_is_a_usage_error() {
        let err = split(&["list", "--color"]).unwrap_err();
        assert!(err.contains("auto, always or never"), "{err}");
        let err = split(&["--color", "red", "list"]).unwrap_err();
        assert!(
            err.contains("auto, always or never") && err.contains("red"),
            "{err}"
        );
        assert!(split(&["--color=", "list"]).is_err());
    }

    #[test]
    fn show_prints_planner_notes_only_when_the_task_has_them() {
        let (store, dir) = planned_store("show-notes");
        let plain = show(&store, 1, &Style::PLAIN).unwrap();
        assert!(!plain.contains("if-then:"), "{plain}");
        store.add("pay rent", None).unwrap();
        let plan = store::PlannedTask {
            id: 2,
            priority: 1,
            slot: store::Slot::After,
            estimate_min: 20,
            steps: vec!["open the bank".into(), "pay".into(), "save receipt".into()],
        };
        let notes = store::PlanNotes {
            if_then: "If it is 7pm, then I open the bank app".into(),
            obstacle_plan: "If I get distracted, then I set a 5 minute timer".into(),
        };
        store.save_plan_with_notes(&plan, &notes).unwrap();
        let got = show(&store, 2, &Style::PLAIN).unwrap();
        assert!(
            got.ends_with(
                "\n\nif-then: If it is 7pm, then I open the bank app\n\
                 if it goes wrong: If I get distracted, then I set a 5 minute timer"
            ),
            "{got}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn planned_store(name: &str) -> (Store, PathBuf) {
        let (store, dir) = temp_store(name);
        execute(
            Command::Add {
                text: "buy milk".into(),
                group: None,
            },
            &store,
            &Style::PLAIN,
        )
        .unwrap();
        store
            .save_plans(&[store::PlannedTask {
                id: 1,
                priority: 2,
                slot: store::Slot::Work,
                estimate_min: 15,
                steps: vec!["find the bag".into(), "walk to the shop".into()],
            }])
            .unwrap();
        (store, dir)
    }

    #[test]
    fn colour_marks_ids_and_show_labels_and_changes_no_text() {
        let on = Style::new(true);
        let (store, dir) = planned_store("colour-show");
        let cases = [
            (Command::Show(1), true),
            (Command::Done { id: 1, took: None }, false),
        ];
        let want = [
            "\x1b[1;33m1\x1b[0m  \x1b[1;36mbuy milk\x1b[0m\n\
\x1b[2;34mslot:\x1b[0m work\n\
\x1b[2;34mpriority:\x1b[0m P2\n\
\x1b[2;34mestimate:\x1b[0m ~15 min\n\n\
\x1b[1;33m1.\x1b[0m find the bag\n\
\x1b[1;33m2.\x1b[0m walk to the shop",
            "done \x1b[1;33m1\x1b[0m",
        ];
        for ((command, _), want) in cases.into_iter().zip(want) {
            let name = format!("{command:?}");
            let coloured = execute(command, &store, &on).unwrap();
            assert_eq!(coloured, want, "{name}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn colour_never_changes_the_text_of_any_stored_command() {
        let on = Style::new(true);
        let command = |name: &str| match name {
            "add" => Command::Add {
                text: "new".into(),
                group: None,
            },
            "show" => Command::Show(1),
            _ => Command::Skip {
                id: 1,
                reason: SkipReason::Frozen,
            },
        };
        for name in ["add", "show", "skip"] {
            let (a, dir_a) = planned_store(&format!("eq-a-{name}"));
            let (b, dir_b) = planned_store(&format!("eq-b-{name}"));
            let coloured = execute(command(name), &a, &on).unwrap();
            let plain = execute(command(name), &b, &Style::PLAIN).unwrap();
            assert_eq!(style::strip_ansi(&coloured), plain, "{name}");
            std::fs::remove_dir_all(dir_a).unwrap();
            std::fs::remove_dir_all(dir_b).unwrap();
        }
        let (store, dir) = temp_store("eq-unplanned");
        execute(
            Command::Add {
                text: "x".into(),
                group: None,
            },
            &store,
            &on,
        )
        .unwrap();
        let text = execute(Command::Show(1), &store, &on).unwrap();
        assert_eq!(
            style::strip_ansi(&text),
            "1  x\nnot planned yet (run coach plan)"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
