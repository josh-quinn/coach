use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::anthropic::EFFORTS;
use crate::interview::{self, Conversation, Turn};
use crate::plan::{Planner, SYSTEM_PROMPT, parse_plans, response_schema, user_message};
use crate::planner_prompts;
use crate::store::{PlannedTask, Task};

pub const TIMEOUT: Duration = Duration::from_secs(120);
const MAX_STDOUT: usize = 1 << 20;
const MAX_STDERR: usize = 64 << 10;
const CUT_CHARS: usize = 200;
const REMOVED_ENV: [&str; 3] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
];
/// Every name the child must not inherit: the three always, plus any other `ANTHROPIC_*`
/// variable in `ambient` (custom headers, model overrides and the like), so the child runs on
/// the owner's login and nothing else.
fn names_to_remove(ambient: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = REMOVED_ENV.iter().map(|n| n.to_string()).collect();
    for name in ambient {
        if name.starts_with("ANTHROPIC_") && !names.contains(&name) {
            names.push(name);
        }
    }
    names.sort();
    names
}
const LOGIN_MESSAGE: &str = "run claude and log in, then try again";

/// Plans tasks by running the installed `claude` CLI headless, under the owner's login.
pub struct ClaudeCliPlanner {
    command: String,
    model: String,
    effort: String,
    timeout: Duration,
}

/// What the child left behind. `code` is `None` when a signal ended it.
pub struct Finished {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl ClaudeCliPlanner {
    pub fn new(command: &str, model: &str, effort: &str) -> Result<Self, String> {
        if !EFFORTS.contains(&effort) {
            return Err(format!(
                "effort {effort:?} is not one of {}",
                EFFORTS.join(", ")
            ));
        }
        Ok(ClaudeCliPlanner {
            command: command.to_string(),
            model: model.to_string(),
            effort: effort.to_string(),
            timeout: TIMEOUT,
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The arguments for `plan`.
    pub fn args(&self) -> Vec<String> {
        self.args_for(&response_schema(), SYSTEM_PROMPT)
    }

    /// `--bare` is not used: it never reads the login, only an API key.
    fn args_for(&self, schema: &Value, system: &str) -> Vec<String> {
        [
            "-p",
            "--model",
            &self.model,
            "--effort",
            &self.effort,
            "--output-format",
            "json",
            "--json-schema",
            &schema.to_string(),
            "--tools",
            "",
            "--no-session-persistence",
            "--disable-slash-commands",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--system-prompt",
            system,
        ]
        .map(str::to_string)
        .to_vec()
    }

    #[cfg(test)]
    pub fn build_command(&self, dir: &Path) -> Command {
        self.build_command_with(self.args(), dir)
    }

    fn build_command_with(&self, args: Vec<String>, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.command);
        cmd.args(args).current_dir(dir);
        let ambient = std::env::vars_os().filter_map(|(name, _)| name.into_string().ok());
        for name in names_to_remove(ambient) {
            cmd.env_remove(name);
        }
        cmd
    }

    fn run(&self, args: Vec<String>, input: &str, dir: &Path) -> Result<Finished, String> {
        let mut child = self
            .build_command_with(args, dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => "claude was not found. Install Claude Code and log \
                                            in, or set backend: api in the config"
                    .to_string(),
                _ => format!("could not start claude: {e}"),
            })?;
        let mut stdin = child.stdin.take().ok_or("could not open claude's input")?;
        let input = input.to_string();
        thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let stdout = capped(child.stdout.take(), MAX_STDOUT);
        let stderr = capped(child.stderr.take(), MAX_STDERR);

        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "claude took longer than {} seconds, so nothing was planned. \
                         Try again in a moment",
                        self.timeout.as_secs()
                    ));
                }
                Err(e) => return Err(format!("could not wait for claude: {e}")),
            }
        };
        Ok(Finished {
            code: status.code(),
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }
}

/// Reads a pipe on its own thread, keeping at most `cap` bytes and draining the rest.
fn capped<R: Read + Send + 'static>(pipe: Option<R>, cap: usize) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut pipe) = pipe {
            let mut buf = [0u8; 8192];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let room = cap.saturating_sub(kept.len());
                kept.extend_from_slice(&buf[..n.min(room)]);
            }
        }
        String::from_utf8_lossy(&kept).into_owned()
    })
}

/// Pulls the reply text out of the CLI's JSON envelope.
pub fn parse_envelope(stdout: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(stdout).map_err(|_| not_understood(stdout))?;
    if value["is_error"].as_bool() == Some(true) {
        return Err(envelope_error(&value));
    }
    match (&value["structured_output"], &value["result"]) {
        (structured @ (Value::Object(_) | Value::Array(_)), _) => Ok(structured.to_string()),
        (_, Value::String(text)) => Ok(text.clone()),
        _ => Err(not_understood(stdout)),
    }
}

fn envelope_error(value: &Value) -> String {
    let message = value["result"].as_str().unwrap_or("");
    if value["api_error_status"].as_i64() == Some(401) || mentions_login(message) {
        return LOGIN_MESSAGE.to_string();
    }
    if message.is_empty() {
        return "claude reported an error".to_string();
    }
    format!("claude reported an error: {}", cut(message))
}

fn mentions_login(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("not logged in") || text.contains("/login")
}

fn not_understood(stdout: &str) -> String {
    format!("claude's reply was not understood: {}", cut(stdout))
}

/// Turns a finished child into the reply text or one short message.
pub fn interpret(finished: &Finished) -> Result<String, String> {
    let ok = finished.code == Some(0);
    if ok {
        return parse_envelope(&finished.stdout);
    }
    if let Ok(value) = serde_json::from_str::<Value>(&finished.stdout)
        && value["is_error"].as_bool() == Some(true)
    {
        return Err(envelope_error(&value));
    }
    if mentions_login(&finished.stderr) || mentions_login(&finished.stdout) {
        return Err(LOGIN_MESSAGE.to_string());
    }
    let said = if finished.stderr.trim().is_empty() {
        &finished.stdout
    } else {
        &finished.stderr
    };
    match finished.code {
        Some(code) => Err(format!("claude exited with status {code}: {}", cut(said))),
        None => Err(format!("claude stopped unexpectedly: {}", cut(said))),
    }
}

/// Trims and keeps the first 200 characters, so an error never carries much of the output.
pub fn cut(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(CUT_CHARS) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, String> {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        // nosemgrep
        let dir = std::env::temp_dir().join(format!(
            "coach-claude-{}-{nanos}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).map_err(|e| format!("could not make a temporary folder: {e}"))?;
        Ok(TempDir(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Planner for ClaudeCliPlanner {
    fn plan(&self, tasks: &[Task]) -> Result<Vec<PlannedTask>, String> {
        let dir = TempDir::new()?;
        let finished = self.run(self.args(), &user_message(tasks), &dir.0)?;
        parse_plans(&interpret(&finished)?)
    }
}

impl Conversation for ClaudeCliPlanner {
    /// Same child, same empty folder and same stripped environment as `plan`; only the schema,
    /// the system prompt and the input differ.
    fn next(&self, task: &Task, turns: &[Turn], questions_left: usize) -> Result<String, String> {
        let dir = TempDir::new()?;
        let args = self.args_for(&interview::turn_schema(), planner_prompts::SYSTEM_PROMPT);
        let input = interview::user_message(task, turns, questions_left);
        interpret(&self.run(args, &input, &dir.0)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{SYSTEM_PROMPT, response_schema};
    use std::ffi::OsStr;

    fn planner() -> ClaudeCliPlanner {
        ClaudeCliPlanner::new("claude", "claude-sonnet-5-5", "medium").unwrap()
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_arguments_are_exactly_these() {
        let schema = response_schema().to_string();
        let expected = vec![
            "-p",
            "--model",
            "claude-sonnet-5-5",
            "--effort",
            "medium",
            "--output-format",
            "json",
            "--json-schema",
            &schema,
            "--tools",
            "",
            "--no-session-persistence",
            "--disable-slash-commands",
            "--setting-sources",
            "",
            "--strict-mcp-config",
            "--system-prompt",
            SYSTEM_PROMPT,
        ];
        assert_eq!(planner().args(), strings(&expected));
    }

    #[test]
    fn the_interview_arguments_differ_from_plan_only_in_schema_and_prompt() {
        let p = planner();
        let args = p.args_for(&interview::turn_schema(), planner_prompts::SYSTEM_PROMPT);
        let plan_args = p.args();
        assert_eq!(args.len(), plan_args.len());
        let differing: Vec<usize> = (0..args.len())
            .filter(|&i| args[i] != plan_args[i])
            .collect();
        let at = |name: &str| plan_args.iter().position(|a| a == name).unwrap();
        assert_eq!(
            differing,
            [at("--json-schema") + 1, at("--system-prompt") + 1]
        );
        assert_eq!(
            args[at("--system-prompt") + 1],
            planner_prompts::SYSTEM_PROMPT
        );
        assert_eq!(
            args[at("--json-schema") + 1],
            interview::turn_schema().to_string()
        );
        assert!(args.contains(&"--no-session-persistence".to_string()));
        assert!(args.contains(&"--tools".to_string()));
    }

    #[test]
    fn task_text_never_appears_in_the_arguments() {
        let args = planner().args().join("\n");
        assert!(!args.contains("\"tasks\""));
        assert!(args.contains("plans"));
    }

    #[test]
    fn the_command_uses_the_configured_binary_and_arguments_in_the_given_directory() {
        let planner = ClaudeCliPlanner::new("/x/fake-claude", "m", "high").unwrap();
        let cmd = planner.build_command(Path::new("/work"));
        assert_eq!(cmd.get_program(), OsStr::new("/x/fake-claude"));
        assert_eq!(cmd.get_current_dir(), Some(Path::new("/work")));
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, planner.args());
        assert!(args.contains(&"high".to_string()));
    }

    #[test]
    fn the_child_environment_only_ever_loses_anthropic_variables() {
        let cmd = planner().build_command(Path::new("/work"));
        let changes: Vec<(String, bool)> = cmd
            .get_envs()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.is_none()))
            .collect();
        assert!(
            changes
                .iter()
                .all(|(name, gone)| *gone && name.starts_with("ANTHROPIC_"))
        );
        for name in REMOVED_ENV {
            assert!(changes.iter().any(|(n, _)| n == name), "{name}");
        }
    }

    #[test]
    fn every_ambient_anthropic_variable_is_removed_and_others_are_kept() {
        let ambient = [
            "PATH",
            "ANTHROPIC_CUSTOM_HEADERS",
            "ANTHROPIC_MODEL",
            "ANTHROPIC_API_KEY",
            "HOME",
        ]
        .map(String::from);
        assert_eq!(
            names_to_remove(ambient),
            [
                "ANTHROPIC_API_KEY",
                "ANTHROPIC_AUTH_TOKEN",
                "ANTHROPIC_BASE_URL",
                "ANTHROPIC_CUSTOM_HEADERS",
                "ANTHROPIC_MODEL"
            ]
        );
    }

    #[test]
    fn a_bad_effort_is_refused_before_anything_runs() {
        let err = ClaudeCliPlanner::new("claude", "m", "turbo").err().unwrap();
        assert!(err.contains("effort") && err.contains("turbo"), "{err}");
    }

    const PLANS: &str = r#"{"plans":[{"id":1}]}"#;

    fn envelope(extra: &str) -> String {
        format!(r#"{{"type":"result","is_error":false{extra}}}"#)
    }

    #[test]
    fn a_good_envelope_gives_the_structured_output_as_json_text() {
        let env = envelope(&format!(
            r#","result":"ignored","structured_output":{PLANS}"#
        ));
        let text = parse_envelope(&env).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            value,
            serde_json::from_str::<serde_json::Value>(PLANS).unwrap()
        );
    }

    #[test]
    fn without_structured_output_the_result_text_is_used() {
        let env = envelope(&format!(r#","result":{}"#, serde_json::json!(PLANS)));
        assert_eq!(parse_envelope(&env).unwrap(), PLANS);
    }

    #[test]
    fn an_error_envelope_is_an_error_with_a_cut_message() {
        let long = "z".repeat(500);
        let env = format!(r#"{{"is_error":true,"result":"{long}"}}"#);
        let err = parse_envelope(&env).unwrap_err();
        assert!(err.contains("zzz") && !err.contains(&long), "{err}");
        assert!(err.chars().count() < 300, "{err}");
    }

    #[test]
    fn a_not_logged_in_envelope_says_how_to_log_in() {
        let env = r#"{"is_error":true,"result":"Not logged in · Please run /login"}"#;
        assert_eq!(
            parse_envelope(env).unwrap_err(),
            "run claude and log in, then try again"
        );
    }

    #[test]
    fn envelopes_of_the_wrong_shape_are_errors() {
        for text in [
            "",
            "plain text",
            "[]",
            "{}",
            r#"{"is_error":false}"#,
            r#"{"is_error":false,"result":7}"#,
            r#"{"is_error":false,"structured_output":null}"#,
        ] {
            let err = parse_envelope(text).unwrap_err();
            assert!(err.contains("not understood"), "{text:?}: {err}");
        }
    }

    fn finished(code: Option<i32>, stdout: &str, stderr: &str) -> Finished {
        Finished {
            code,
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn a_clean_exit_with_a_good_envelope_gives_the_reply() {
        let env = envelope(&format!(r#","structured_output":{PLANS}"#));
        assert!(
            interpret(&finished(Some(0), &env, ""))
                .unwrap()
                .contains("plans")
        );
    }

    #[test]
    fn a_failing_exit_is_an_error_even_with_a_good_looking_envelope() {
        let env = envelope(&format!(r#","structured_output":{PLANS}"#));
        let err = interpret(&finished(Some(1), &env, "boom")).unwrap_err();
        assert!(err.contains("exited with status 1"), "{err}");
    }

    #[test]
    fn a_failing_exit_with_an_error_envelope_uses_the_envelope_message() {
        let env = r#"{"is_error":true,"result":"Not logged in · Please run /login"}"#;
        assert_eq!(
            interpret(&finished(Some(1), env, "")).unwrap_err(),
            "run claude and log in, then try again"
        );
    }

    #[test]
    fn a_login_complaint_on_stderr_gets_the_login_message() {
        let err = interpret(&finished(Some(1), "", "Error: not logged in")).unwrap_err();
        assert_eq!(err, "run claude and log in, then try again");
    }

    #[test]
    fn other_failures_show_at_most_200_characters_of_what_the_child_said() {
        let noisy = "q".repeat(1000);
        let err = interpret(&finished(Some(2), "", &noisy)).unwrap_err();
        assert!(
            err.contains(&"q".repeat(200)) && !err.contains(&"q".repeat(201)),
            "{err}"
        );
        let err = interpret(&finished(Some(0), &noisy, "")).unwrap_err();
        assert!(err.contains("not understood"), "{err}");
        assert!(!err.contains(&"q".repeat(201)), "{err}");
        let err = interpret(&finished(None, "", "")).unwrap_err();
        assert!(err.contains("stopped"), "{err}");
    }

    #[test]
    fn cut_keeps_200_characters_not_bytes_and_marks_the_cut() {
        assert_eq!(cut("short"), "short");
        assert_eq!(cut(&"a".repeat(200)), "a".repeat(200));
        assert_eq!(cut(&"é".repeat(250)), format!("{}...", "é".repeat(200)));
        assert_eq!(cut("  padded \n"), "padded");
    }

    fn script(name: &str, body: &str) -> (String, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("coach-cli-unit-{name}-{}", std::process::id())); // nosemgrep
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("claude");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        (path.to_string_lossy().into_owned(), dir)
    }

    #[test]
    fn a_child_that_outlives_the_timeout_is_killed_and_reported() {
        let (path, dir) = script("slow", "exec sleep 30");
        let planner = ClaudeCliPlanner::new(&path, "m", "low")
            .unwrap()
            .with_timeout(Duration::from_millis(200));
        let started = Instant::now();
        let err = planner.plan(&[]).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(err.contains("took longer than"), "{err}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_binary_says_where_to_go_next() {
        let planner = ClaudeCliPlanner::new("/no/such/claude", "m", "low").unwrap();
        let err = planner.plan(&[]).unwrap_err();
        assert_eq!(
            err,
            "claude was not found. Install Claude Code and log in, or set backend: api in the config"
        );
    }

    #[test]
    fn a_working_child_gets_the_prompt_on_stdin_and_its_temp_folder_is_removed() {
        let (path, dir) = script(
            "ok",
            "cat > \"$0.in\"; pwd > \"$0.cwd\"; printf '%s' '{\"is_error\":false,\"structured_output\":{\"plans\":[]}}'",
        );
        let planner = ClaudeCliPlanner::new(&path, "m", "low").unwrap();
        let tasks = [Task {
            id: 5,
            text: "buy milk".into(),
            created_at: 0,
            status: crate::store::Status::Open,
            slot: None,
            actual_min: None,
            skip_reason: None,
            priority: None,
            estimate_min: None,
            planned_at: None,
            group: None,
        }];
        assert_eq!(planner.plan(&tasks).unwrap().len(), 0);
        let input = std::fs::read_to_string(format!("{path}.in")).unwrap();
        assert_eq!(input, user_message(&tasks));
        let cwd = PathBuf::from(
            std::fs::read_to_string(format!("{path}.cwd"))
                .unwrap()
                .trim(),
        );
        assert!(!cwd.exists(), "{} was left behind", cwd.display());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
