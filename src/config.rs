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

impl Config {
    /// Checks `backend` (`claude` or `api`, default `claude`).
    pub fn backend(&self) -> Result<Backend, String> {
        match self.backend.as_deref() {
            None | Some("claude") => Ok(Backend::Claude),
            Some("api") => Ok(Backend::Api),
            Some(other) => Err(format!("backend must be claude or api, not {other:?}")),
        }
    }

    /// Checks `utc_offset_minutes` (-720 to 840) and `focus_count` (1 to 5).
    pub fn focus_settings(&self) -> Result<FocusSettings, String> {
        Ok(FocusSettings {
            utc_offset_minutes: whole_number(
                "utc_offset_minutes",
                self.utc_offset_minutes.as_deref(),
                DEFAULT_UTC_OFFSET_MINUTES,
                -720..=840,
            )?,
            focus_count: whole_number(
                "focus_count",
                self.focus_count.as_deref(),
                DEFAULT_FOCUS_COUNT,
                1..=5,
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
    format!(
        "# coach settings. Edit by hand; coach never rewrites this file.\n\
         db_path: {DEFAULT_DB_PATH}\n\
         model: {DEFAULT_MODEL}\n\
         effort: {DEFAULT_EFFORT}\n\
         api_url: {DEFAULT_API_URL}\n\
         backend: claude\n\
         claude_command: {DEFAULT_CLAUDE_COMMAND}\n\
         utc_offset_minutes: {DEFAULT_UTC_OFFSET_MINUTES}\n\
         focus_count: {DEFAULT_FOCUS_COUNT}\n"
    )
}

fn write_new(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)
}

fn parse(text: &str, home: &Path) -> Result<Config, String> {
    let mut db_path = DEFAULT_DB_PATH.to_string();
    let mut model = DEFAULT_MODEL.to_string();
    let mut effort = DEFAULT_EFFORT.to_string();
    let mut api_url = DEFAULT_API_URL.to_string();
    let mut claude_command = DEFAULT_CLAUDE_COMMAND.to_string();
    let mut backend = None;
    let mut utc_offset_minutes = None;
    let mut focus_count = None;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| format!("line {}: expected `key: value`", n + 1))?;
        let key = key.trim();
        match key {
            "utc_offset_minutes" => {
                utc_offset_minutes = Some(unquote(value.trim()).to_string());
                continue;
            }
            "backend" => {
                backend = Some(unquote(value.trim()).to_string());
                continue;
            }
            "focus_count" => {
                focus_count = Some(unquote(value.trim()).to_string());
                continue;
            }
            _ => {}
        }
        let slot = match key {
            "db_path" => &mut db_path,
            "model" => &mut model,
            "effort" => &mut effort,
            "api_url" => &mut api_url,
            "claude_command" => &mut claude_command,
            _ => continue,
        };
        let value = unquote(value.trim());
        if value.is_empty() {
            return Err(format!("{key} is empty"));
        }
        *slot = value.to_string();
    }
    Ok(Config {
        db_path: expand_home(&db_path, home),
        model,
        effort,
        api_url,
        claude_command,
        backend,
        utc_offset_minutes,
        focus_count,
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
}
