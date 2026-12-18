use crate::plan_mode::PlanMode;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const DEFAULT_DB_PATH: &str = "~/development/coach/coach.db";
const DEFAULT_MODEL: &str = "claude-sonnet-5-5";
const DEFAULT_EFFORT: &str = "medium";
const DEFAULT_API_URL: &str = "https://api.anthropic.com";
const DEFAULT_CLAUDE_COMMAND: &str = "claude";
const DEFAULT_UTC_OFFSET_MINUTES: i32 = 0;
const DEFAULT_FOCUS_COUNT: usize = 3;
const DEFAULT_BACKEND: &str = "claude";
const DEFAULT_PLAN_MODE: &str = "default";
const UTC_OFFSET_RANGE: std::ops::RangeInclusive<i32> = -720..=840;
const FOCUS_COUNT_RANGE: std::ops::RangeInclusive<usize> = 1..=5;

const DB_PATH: &str = "db_path";
const MODEL: &str = "model";
const EFFORT: &str = "effort";
const API_URL: &str = "api_url";
const BACKEND: &str = "backend";
const CLAUDE_COMMAND: &str = "claude_command";
const UTC_OFFSET_MINUTES: &str = "utc_offset_minutes";
const FOCUS_COUNT: &str = "focus_count";
const PLAN_MODE: &str = "plan_mode";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub db_path: PathBuf,
    pub model: String,
    pub effort: String,
    pub api_url: String,
    pub claude_command: String,
    backend: Option<String>,
    utc_offset_minutes: Option<String>,
    focus_count: Option<String>,
    plan_mode: Option<String>,
}

/// The settings `coach today` reads, checked when it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusSettings {
    pub utc_offset_minutes: i32,
    pub focus_count: usize,
}

/// Where `plan` sends tasks to be planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Claude,
    Api,
}

/// One setting in the config file, described for the help guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub name: &'static str,
    pub meaning: &'static str,
    pub default: String,
    pub allowed: String,
}

/// Every setting the parser reads, in the order the default file lists them.
pub fn keys() -> Vec<Key> {
    let key = |name, meaning, default: &str, allowed: String| Key {
        name,
        meaning,
        default: default.to_string(),
        allowed,
    };
    vec![
        key(
            DB_PATH,
            "Where your tasks and check-ins are stored.",
            DEFAULT_DB_PATH,
            "any file path; ~ is your home folder".to_string(),
        ),
        key(
            MODEL,
            "The Claude model that plan uses.",
            DEFAULT_MODEL,
            "any model name your backend accepts".to_string(),
        ),
        key(
            EFFORT,
            "How hard the model thinks when it plans.",
            DEFAULT_EFFORT,
            "a level your backend accepts, such as low, medium, high".to_string(),
        ),
        key(
            API_URL,
            "The API address, used only with backend: api.",
            DEFAULT_API_URL,
            "an https address (http only for localhost)".to_string(),
        ),
        key(
            BACKEND,
            "How plan reaches Claude.",
            DEFAULT_BACKEND,
            format!("{} (claude uses your login)", Backend::CHOICES.join(" or ")),
        ),
        key(
            CLAUDE_COMMAND,
            "The claude program to run when backend is claude.",
            DEFAULT_CLAUDE_COMMAND,
            "a program name or full path".to_string(),
        ),
        key(
            UTC_OFFSET_MINUTES,
            "Minutes added to UTC for the day today uses and the times list shows.",
            &DEFAULT_UTC_OFFSET_MINUTES.to_string(),
            format!(
                "a whole number, {} to {}",
                UTC_OFFSET_RANGE.start(),
                UTC_OFFSET_RANGE.end()
            ),
        ),
        key(
            FOCUS_COUNT,
            "How many tasks coach today picks on a normal day.",
            &DEFAULT_FOCUS_COUNT.to_string(),
            format!(
                "a whole number, {} to {}",
                FOCUS_COUNT_RANGE.start(),
                FOCUS_COUNT_RANGE.end()
            ),
        ),
        key(
            PLAN_MODE,
            "The answer plan suggests when it asks planner mode or default mode.",
            DEFAULT_PLAN_MODE,
            PlanMode::CHOICES.join(" or "),
        ),
    ]
}

impl Backend {
    pub const CHOICES: [&'static str; 2] = ["claude", "api"];
}

impl Config {
    /// Checks `backend` (`claude` or `api`, default `claude`).
    pub fn backend(&self) -> Result<Backend, String> {
        match self.backend.as_deref() {
            None => Ok(Backend::Claude),
            Some(word) if word == Backend::CHOICES[0] => Ok(Backend::Claude),
            Some(word) if word == Backend::CHOICES[1] => Ok(Backend::Api),
            Some(other) => Err(format!(
                "{BACKEND} must be {} or {}, not {other:?}",
                Backend::CHOICES[0],
                Backend::CHOICES[1]
            )),
        }
    }

    /// Checks `plan_mode` (`default` or `planner`, default `default`): the answer `plan` suggests.
    pub fn plan_mode(&self) -> Result<PlanMode, String> {
        match self.plan_mode.as_deref() {
            None => Ok(PlanMode::Default),
            Some(word) => PlanMode::CHOICES
                .contains(&word)
                .then(|| PlanMode::parse(word))
                .flatten()
                .ok_or_else(|| {
                    format!(
                        "{PLAN_MODE} must be {} or {}, not {word:?}",
                        PlanMode::CHOICES[0],
                        PlanMode::CHOICES[1]
                    )
                }),
        }
    }

    /// Checks `utc_offset_minutes` (-720 to 840) and `focus_count` (1 to 5).
    pub fn focus_settings(&self) -> Result<FocusSettings, String> {
        Ok(FocusSettings {
            utc_offset_minutes: whole_number(
                UTC_OFFSET_MINUTES,
                self.utc_offset_minutes.as_deref(),
                DEFAULT_UTC_OFFSET_MINUTES,
                UTC_OFFSET_RANGE,
            )?,
            focus_count: whole_number(
                FOCUS_COUNT,
                self.focus_count.as_deref(),
                DEFAULT_FOCUS_COUNT,
                FOCUS_COUNT_RANGE,
            )?,
        })
    }
}

fn whole_number<T>(
    key: &str,
    raw: Option<&str>,
    default: T,
    range: std::ops::RangeInclusive<T>,
) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display,
{
    let Some(raw) = raw else { return Ok(default) };
    raw.parse::<T>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| {
            format!(
                "{key} must be a whole number from {} to {}, not {raw:?}",
                range.start(),
                range.end()
            )
        })
}

/// Picks the config root: `TOOLS_CONFIG`, then `JQ_TOOLS_CONFIG`, then `~/.config/jq-tools`.
pub fn resolve_root(tools: Option<&str>, jq_tools: Option<&str>, home: &Path) -> PathBuf {
    [tools, jq_tools]
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty())
        .map_or_else(|| home.join(".config/jq-tools"), PathBuf::from)
}

/// Reads `<root>/coach/config.yaml`, writing the defaults first if it does not exist.
/// An existing file is never rewritten.
pub fn load_or_create(root: &Path, home: &Path) -> Result<Config, String> {
    let path = root.join("coach").join("config.yaml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let text = default_file();
            write_new(&path, &text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            text
        }
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    parse(&text, home).map_err(|e| format!("{}: {e}", path.display()))
}

fn default_file() -> String {
    let mut text = "# coach settings. Edit by hand; coach never rewrites this file.\n".to_string();
    for key in keys() {
        text.push_str(&format!("{}: {}\n", key.name, key.default));
    }
    text
}

fn write_new(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)
}

fn parse(text: &str, home: &Path) -> Result<Config, String> {
    const TEXT_KEYS: [&str; 5] = [DB_PATH, MODEL, EFFORT, API_URL, CLAUDE_COMMAND];
    let known = keys();
    let mut values: HashMap<&'static str, String> = HashMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| format!("line {}: expected `key: value`", n + 1))?;
        let Some(key) = known.iter().find(|k| k.name == key.trim()) else {
            continue;
        };
        let value = unquote(value.trim());
        if value.is_empty() && TEXT_KEYS.contains(&key.name) {
            return Err(format!("{} is empty", key.name));
        }
        values.insert(key.name, value.to_string());
    }
    let mut text_value = |name: &'static str, default: &str| {
        values.remove(name).unwrap_or_else(|| default.to_string())
    };
    let db_path = text_value(DB_PATH, DEFAULT_DB_PATH);
    Ok(Config {
        db_path: expand_home(&db_path, home),
        model: text_value(MODEL, DEFAULT_MODEL),
        effort: text_value(EFFORT, DEFAULT_EFFORT),
        api_url: text_value(API_URL, DEFAULT_API_URL),
        claude_command: text_value(CLAUDE_COMMAND, DEFAULT_CLAUDE_COMMAND),
        backend: values.remove(BACKEND),
        utc_offset_minutes: values.remove(UTC_OFFSET_MINUTES),
        focus_count: values.remove(FOCUS_COUNT),
        plan_mode: values.remove(PLAN_MODE),
    })
}

fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|s| s.strip_suffix(q)) {
            return inner;
        }
    }
    v
}

fn expand_home(raw: &str, home: &Path) -> PathBuf {
    match raw.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if raw == "~" => home.to_path_buf(),
        None => PathBuf::from(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("coach-test-{name}-{}", std::process::id())); // nosemgrep
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn root_prefers_tools_config_then_jq_tools_config_then_home() {
        let home = Path::new("/h");
        assert_eq!(resolve_root(Some("/a"), Some("/b"), home), Path::new("/a"));
        assert_eq!(resolve_root(None, Some("/b"), home), Path::new("/b"));
        assert_eq!(
            resolve_root(Some(""), None, home),
            Path::new("/h/.config/jq-tools")
        );
    }

    #[test]
    fn first_run_creates_file_with_defaults() {
        let dir = temp_dir("create");
        let home = dir.join("home");
        let cfg = load_or_create(&dir.join("root"), &home).unwrap();
        assert_eq!(cfg.db_path, home.join("development/coach/coach.db"));
        let file = dir.join("root/coach/config.yaml");
        assert!(
            fs::read_to_string(file)
                .unwrap()
                .contains("db_path: ~/development/coach/coach.db")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_file_is_read_and_never_rewritten() {
        let dir = temp_dir("keep");
        let file = dir.join("coach/config.yaml");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = "# mine\ndb_path: \"/data/tasks.db\"\nextra: 1\n";
        fs::write(&file, text).unwrap();
        let cfg = load_or_create(&dir, Path::new("/h")).unwrap();
        assert_eq!(cfg.db_path, Path::new("/data/tasks.db"));
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tilde_expands_to_home() {
        let cfg = parse("db_path: ~/x/y.db\n", Path::new("/h")).unwrap();
        assert_eq!(cfg.db_path, Path::new("/h/x/y.db"));
    }

    #[test]
    fn missing_key_uses_default_and_bad_line_is_an_error() {
        let cfg = parse("# nothing\n", Path::new("/h")).unwrap();
        assert_eq!(cfg.db_path, Path::new("/h/development/coach/coach.db"));
        assert!(parse("no colon here\n", Path::new("/h")).is_err());
        assert!(parse("db_path:\n", Path::new("/h")).is_err());
    }

    #[test]
    fn planning_keys_default_when_missing_and_are_read_when_present() {
        let cfg = parse("db_path: /d.db\n", Path::new("/h")).unwrap();
        assert_eq!(cfg.model, "claude-sonnet-5-5");
        assert_eq!(cfg.effort, "medium");
        assert_eq!(cfg.api_url, "https://api.anthropic.com");
        let text =
            "model: other-model\neffort: \"high\"\napi_url: http://127.0.0.1:9\nunknown: 1\n";
        let cfg = parse(text, Path::new("/h")).unwrap();
        assert_eq!(cfg.model, "other-model");
        assert_eq!(cfg.effort, "high");
        assert_eq!(cfg.api_url, "http://127.0.0.1:9");
    }

    #[test]
    fn empty_planning_keys_are_errors() {
        for key in ["model", "effort", "api_url"] {
            let err = parse(&format!("{key}:\n"), Path::new("/h")).unwrap_err();
            assert!(err.contains(key), "{err}");
        }
    }

    #[test]
    fn the_default_file_lists_the_planning_keys_and_parses_to_the_defaults() {
        let text = default_file();
        for line in [
            "model: claude-sonnet-5-5",
            "effort: medium",
            "api_url: https://api.anthropic.com",
        ] {
            assert!(text.contains(line), "{line}");
        }
        let cfg = parse(&text, Path::new("/h")).unwrap();
        let bare = parse("", Path::new("/h")).unwrap();
        assert_eq!(
            (&cfg.db_path, &cfg.model, &cfg.effort, &cfg.api_url),
            (&bare.db_path, &bare.model, &bare.effort, &bare.api_url)
        );
    }

    fn settings(text: &str) -> Result<FocusSettings, String> {
        parse(text, Path::new("/h")).unwrap().focus_settings()
    }

    #[test]
    fn focus_settings_default_when_the_keys_are_missing() {
        let expected = FocusSettings {
            utc_offset_minutes: 0,
            focus_count: 3,
        };
        assert_eq!(settings("db_path: /d.db\n"), Ok(expected));
    }

    #[test]
    fn focus_settings_are_read_when_present() {
        let got = settings("utc_offset_minutes: 60\nfocus_count: \"2\"\n").unwrap();
        assert_eq!(
            got,
            FocusSettings {
                utc_offset_minutes: 60,
                focus_count: 2
            }
        );
        let got = settings("utc_offset_minutes: -720\nfocus_count: 5\n").unwrap();
        assert_eq!((got.utc_offset_minutes, got.focus_count), (-720, 5));
        let got = settings("utc_offset_minutes: 840\nfocus_count: 1\n").unwrap();
        assert_eq!((got.utc_offset_minutes, got.focus_count), (840, 1));
    }

    #[test]
    fn bad_focus_values_are_errors_naming_the_key() {
        for (text, key) in [
            ("utc_offset_minutes: 841\n", "utc_offset_minutes"),
            ("utc_offset_minutes: -721\n", "utc_offset_minutes"),
            ("utc_offset_minutes: soon\n", "utc_offset_minutes"),
            ("utc_offset_minutes: 1.5\n", "utc_offset_minutes"),
            ("utc_offset_minutes:\n", "utc_offset_minutes"),
            ("focus_count: 0\n", "focus_count"),
            ("focus_count: 6\n", "focus_count"),
            ("focus_count: -1\n", "focus_count"),
            ("focus_count: many\n", "focus_count"),
            ("focus_count:\n", "focus_count"),
        ] {
            let err = settings(text).unwrap_err();
            assert!(err.contains(key), "{text:?}: {err}");
        }
    }

    #[test]
    fn bad_focus_values_do_not_stop_the_file_loading() {
        assert!(parse("focus_count: 99\nutc_offset_minutes: x\n", Path::new("/h")).is_ok());
    }

    #[test]
    fn the_default_file_lists_the_focus_keys_and_they_parse_to_the_defaults() {
        let text = default_file();
        assert!(text.contains("utc_offset_minutes: 0") && text.contains("focus_count: 3"));
        assert_eq!(settings(&text), settings(""));
    }

    fn plan_mode(text: &str) -> Result<PlanMode, String> {
        parse(text, Path::new("/h")).unwrap().plan_mode()
    }

    #[test]
    fn plan_mode_defaults_to_default_and_reads_both_values() {
        assert_eq!(plan_mode(""), Ok(PlanMode::Default));
        assert_eq!(plan_mode("plan_mode: default\n"), Ok(PlanMode::Default));
        assert_eq!(plan_mode("plan_mode: planner\n"), Ok(PlanMode::Planner));
        assert_eq!(plan_mode("plan_mode: \"planner\"\n"), Ok(PlanMode::Planner));
    }

    #[test]
    fn a_bad_plan_mode_is_an_error_naming_the_key_and_the_choices() {
        for text in [
            "plan_mode: p\n",
            "plan_mode:\n",
            "plan_mode: Planner\n",
            "plan_mode: ask\n",
        ] {
            let err = plan_mode(text).unwrap_err();
            assert!(
                err.contains("plan_mode") && err.contains("default") && err.contains("planner"),
                "{text:?}: {err}"
            );
        }
    }

    fn backend(text: &str) -> Result<Backend, String> {
        parse(text, Path::new("/h")).unwrap().backend()
    }

    #[test]
    fn backend_defaults_to_claude_and_reads_both_values() {
        assert_eq!(backend(""), Ok(Backend::Claude));
        assert_eq!(backend("backend: claude\n"), Ok(Backend::Claude));
        assert_eq!(backend("backend: api\n"), Ok(Backend::Api));
        assert_eq!(backend("backend: \"api\"\n"), Ok(Backend::Api));
    }

    #[test]
    fn a_bad_backend_is_an_error_naming_the_key_and_the_choices() {
        for text in ["backend: cli\n", "backend:\n", "backend: API\n"] {
            let err = backend(text).unwrap_err();
            assert!(
                err.contains("backend") && err.contains("claude") && err.contains("api"),
                "{text:?}: {err}"
            );
        }
        assert!(parse("backend: nope\n", Path::new("/h")).is_ok());
    }

    #[test]
    fn claude_command_defaults_to_claude_and_is_read_when_present() {
        assert_eq!(parse("", Path::new("/h")).unwrap().claude_command, "claude");
        let cfg = parse("claude_command: /opt/bin/claude\n", Path::new("/h")).unwrap();
        assert_eq!(cfg.claude_command, "/opt/bin/claude");
        assert!(parse("claude_command:\n", Path::new("/h")).is_err());
    }

    #[test]
    fn the_default_file_lists_the_backend_keys_and_parses_to_the_defaults() {
        let text = default_file();
        assert!(text.contains("backend: claude") && text.contains("claude_command: claude"));
        assert_eq!(backend(&text), Ok(Backend::Claude));
        assert_eq!(
            parse(&text, Path::new("/h")).unwrap().claude_command,
            "claude"
        );
    }

    #[test]
    fn the_key_table_names_exactly_the_settings_the_parser_reads() {
        let names: Vec<&str> = keys().iter().map(|k| k.name).collect();
        assert_eq!(
            names,
            [
                "db_path",
                "model",
                "effort",
                "api_url",
                "backend",
                "claude_command",
                "utc_offset_minutes",
                "focus_count",
                "plan_mode"
            ]
        );
        let bare = parse("", Path::new("/h")).unwrap();
        for key in keys() {
            let with = parse(&format!("{}: sample\n", key.name), Path::new("/h")).unwrap();
            assert_ne!(with, bare, "the parser ignores {}", key.name);
        }
        assert_eq!(parse("nonsense: 1\n", Path::new("/h")).unwrap(), bare);
    }

    #[test]
    fn the_default_file_is_generated_from_the_key_table() {
        let text = default_file();
        for key in keys() {
            let line = format!("{}: {}\n", key.name, key.default);
            assert!(text.contains(&line), "{line:?} missing from {text}");
        }
    }

    #[test]
    fn numeric_keys_state_their_ranges_from_the_constants_the_checks_use() {
        let by_name = |n: &str| keys().into_iter().find(|k| k.name == n).unwrap();
        assert!(by_name("utc_offset_minutes").allowed.contains("-720"));
        assert!(by_name("utc_offset_minutes").allowed.contains("840"));
        assert!(by_name("focus_count").allowed.contains("1 to 5"));
        assert!(by_name("backend").allowed.contains("claude"));
        assert!(by_name("backend").allowed.contains("api"));
    }
}
