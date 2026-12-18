mod anthropic;
mod claude_cli;
mod config;
mod focus;
mod morning;
mod plan;
mod store;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anthropic::AnthropicPlanner;
use claude_cli::ClaudeCliPlanner;
use config::{Backend, Config};
use morning::MorningError;
use store::{SkipReason, Store};

const USAGE: &str = "usage: coach <command>

commands:
  add <text>              save a task
  list                    show open tasks
  done <id> [--took MIN]  finish a task, optionally with the minutes it took
  skip <id> <reason>      set a task aside and say why (see reasons below)
  plan                    ask Claude to sort new tasks into small steps
  show <id>               show a task's slot, estimate and steps
  morning                 a quick check-in: sleep, energy, mood (under a minute)
  today                   today's focus: a few tasks, each with its first step

plan runs the claude CLI under your Claude login and sends task text to Anthropic.
With backend: api in the config it uses ANTHROPIC_API_KEY instead. Every other command
works offline. Check-in answers stay on this machine.

options:
  -h, --help     show this help
  -V, --version  show the version";

fn usage() -> String {
    format!("{USAGE}\n\nskip reasons:\n{}", reasons_help())
}

fn reasons_help() -> String {
    SkipReason::ALL
        .iter()
        .map(|r| format!("  {:<11} {}", r.as_str(), r.meaning()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Add(String),
    List,
    Done { id: i64, took: Option<i64> },
    Skip { id: i64, reason: SkipReason },
    Plan,
    Show(i64),
    Morning,
    Today,
}

/// Turns the command-line arguments (without the program name) into a command.
fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [] => Ok(Command::Help),
        [a] if a == "--version" || a == "-V" => Ok(Command::Version),
        [a] if a == "--help" || a == "-h" => Ok(Command::Help),
        [a] if a == "list" => Ok(Command::List),
        [a] if a == "plan" => Ok(Command::Plan),
        [a] if a == "morning" => Ok(Command::Morning),
        [a] if a == "today" => Ok(Command::Today),
        [a, rest @ ..] if a == "show" => match rest {
            [id] => Ok(Command::Show(parse_id(id)?)),
            _ => Err("show needs one task id\nusage: coach show <id>".to_string()),
        },
        [a, words @ ..] if a == "add" || a == "a" => {
            let text = words.join(" ");
            let text = text.trim();
            if text.is_empty() {
                Err(format!("add needs some text\n{}", usage()))
            } else {
                Ok(Command::Add(text.to_string()))
            }
        }
        [a, rest @ ..] if a == "done" => parse_done(rest),
        [a, rest @ ..] if a == "skip" => parse_skip(rest),
        _ => Err(format!(
            "unknown arguments: {}\n{}",
            args.join(" "),
            usage()
        )),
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
            reasons_help()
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
fn execute(command: Command, store: &Store) -> Result<String, String> {
    match command {
        Command::Add(text) => {
            let task = store.add(&text)?;
            Ok(format!("added {}", task.id))
        }
        Command::List => {
            let tasks = store.list()?;
            if tasks.is_empty() {
                return Ok("no tasks".to_string());
            }
            let lines: Vec<String> = tasks
                .iter()
                .map(|t| format!("{}  {}", t.id, t.text))
                .collect();
            Ok(lines.join("\n"))
        }
        Command::Done { id, took } => {
            store.complete(id, took)?;
            Ok(format!("done {id}"))
        }
        Command::Skip { id, reason } => {
            store.skip(id, reason)?;
            Ok(format!("skipped {id}"))
        }
        Command::Show(id) => show(store, id),
        Command::Help | Command::Version | Command::Plan | Command::Morning | Command::Today => {
            unreachable!("handled before execute")
        }
    }
}

fn show(store: &Store, id: i64) -> Result<String, String> {
    let task = store.get(id)?.ok_or_else(|| format!("no task {id}"))?;
    let (Some(slot), Some(priority), Some(estimate)) =
        (task.slot, task.priority, task.estimate_min)
    else {
        return Ok(format!(
            "{id}  {}\nnot planned yet (run coach plan)",
            task.text
        ));
    };
    let steps: Vec<String> = store
        .steps(id)?
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{}. {step}", i + 1))
        .collect();
    Ok(format!(
        "{id}  {}\nslot: {}\npriority: P{priority}\nestimate: ~{estimate} min\n\n{}",
        task.text,
        slot.as_str(),
        steps.join("\n")
    ))
}

fn plan_command(config: &Config, store: &Store, key: Option<String>) -> Result<String, String> {
    match config.backend()? {
        Backend::Claude => {
            let mut planner =
                ClaudeCliPlanner::new(&config.claude_command, &config.model, &config.effort)?;
            if let Some(ms) = std::env::var("COACH_INTERNAL_CLAUDE_TIMEOUT_MS")
                .ok()
                .and_then(|v| v.parse().ok())
            {
                planner = planner.with_timeout(Duration::from_millis(ms));
            }
            plan::run(store, &planner)
        }
        Backend::Api => {
            let key = key
                .filter(|k| !k.is_empty())
                .ok_or("set ANTHROPIC_API_KEY to use plan")?;
            let planner =
                AnthropicPlanner::new(&config.api_url, &config.model, &config.effort, &key)?;
            plan::run(store, &planner)
        }
    }
}

fn today_command(config: &Config, store: &Store) -> Result<String, String> {
    let settings = config.focus_settings()?;
    let input = focus::gather(store, store::now_unix(), settings)?;
    Ok(focus::render(&focus::pick(&input)))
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

fn morning_command() -> ExitCode {
    let result = open().map_err(MorningError::Failed).and_then(|(_, store)| {
        morning::run(&store, &mut io::stdin().lock(), &mut io::stdout().lock())
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(MorningError::Input(err)) => {
            eprintln!("coach: {err}");
            ExitCode::from(2)
        }
        Err(MorningError::Failed(err)) => {
            eprintln!("coach: {err}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    // Opengrep's rust.lang.security.args warns that argv[0] can't be trusted; it is skipped
    // here and no argument is used for a security decision.
    let args: Vec<String> = std::env::args().skip(1).collect(); // nosemgrep
    let command = match parse(&args) {
        Ok(command) => command,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::Help => Ok(usage()),
        Command::Version => Ok(format!("coach {}", env!("CARGO_PKG_VERSION"))),
        Command::Plan => open().and_then(|(config, store)| {
            plan_command(&config, &store, std::env::var("ANTHROPIC_API_KEY").ok())
        }),
        Command::Morning => return morning_command(),
        Command::Today => open().and_then(|(config, store)| today_command(&config, &store)),
        command => open().and_then(|(_, store)| execute(command, &store)),
    };
    match result {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("coach: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(parse(&[]), Ok(Command::Help));
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
    }

    #[test]
    fn morning_parses_and_takes_no_arguments() {
        assert_eq!(parse(&args(&["morning"])), Ok(Command::Morning));
        assert!(parse(&args(&["morning", "extra"])).is_err());
    }

    #[test]
    fn today_parses_and_takes_no_arguments() {
        assert_eq!(parse(&args(&["today"])), Ok(Command::Today));
        assert!(parse(&args(&["today", "extra"])).is_err());
    }

    #[test]
    fn add_joins_remaining_args_and_trims() {
        assert_eq!(
            parse(&args(&["add", "buy", "milk"])),
            Ok(Command::Add("buy milk".into()))
        );
        assert_eq!(
            parse(&args(&["a", "  call mum "])),
            Ok(Command::Add("call mum".into()))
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
        assert!(err.starts_with("unknown arguments: --bogus"));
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
            execute(Command::Add(text.into()), &store).unwrap();
        }
        let done = Command::Done {
            id: 1,
            took: Some(25),
        };
        let skip = Command::Skip {
            id: 2,
            reason: SkipReason::Frozen,
        };
        assert_eq!(execute(done, &store), Ok("done 1".to_string()));
        assert_eq!(execute(skip, &store), Ok("skipped 2".to_string()));
        assert_eq!(execute(Command::List, &store), Ok("3  c".to_string()));
        let again = execute(Command::Done { id: 1, took: None }, &store);
        assert_eq!(again, Err("no open task 1".to_string()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn list_reports_empty_store_then_tasks_in_order() {
        let (store, dir) = temp_store("list");
        assert_eq!(execute(Command::List, &store), Ok("no tasks".to_string()));
        execute(Command::Add("buy milk".into()), &store).unwrap();
        execute(Command::Add("call mum".into()), &store).unwrap();
        assert_eq!(
            execute(Command::List, &store),
            Ok("1  buy milk\n2  call mum".to_string())
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
