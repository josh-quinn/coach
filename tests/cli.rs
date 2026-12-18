use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("coach-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn coach(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_coach"))
        .args(args)
        .env("TOOLS_CONFIG", root)
        .env_remove("JQ_TOOLS_CONFIG")
        .env_remove("ANTHROPIC_API_KEY")
        .env("HOME", root.join("home"))
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn add_then_list_shows_tasks_in_order_and_first_run_creates_config() {
    let root = temp_dir("flow");
    let db = root.join("tasks.db");
    let config = root.join("coach/config.yaml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, format!("db_path: {}\n", db.display())).unwrap();

    assert!(coach(&root, &["add", "buy", "milk"]).status.success());
    assert!(coach(&root, &["add", "call mum"]).status.success());
    let list = coach(&root, &["list"]);
    assert!(list.status.success());
    assert_eq!(stdout(&list), "1  buy milk\n2  call mum\n");
    assert!(db.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn first_run_writes_default_config_under_the_root_and_db_under_home() {
    let root = temp_dir("first");
    assert_eq!(stdout(&coach(&root, &["list"])), "no tasks\n");
    let config = fs::read_to_string(root.join("coach/config.yaml")).unwrap();
    assert!(config.contains("db_path: ~/development/coach/coach.db"));
    assert!(root.join("home/development/coach/coach.db").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn blank_add_exits_2_and_saves_nothing() {
    let root = temp_dir("blank");
    let out = coach(&root, &["add", "   "]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout(&coach(&root, &["list"])), "no tasks\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn version_and_help_do_not_touch_config() {
    let root = temp_dir("meta");
    assert!(stdout(&coach(&root, &["--version"])).starts_with("coach "));
    assert!(stdout(&coach(&root, &["--help"])).contains("usage: coach"));
    assert!(!root.join("coach").exists());
    fs::remove_dir_all(root).unwrap();
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn add_three(root: &Path) {
    for text in ["one", "two", "three"] {
        assert!(coach(root, &["add", text]).status.success());
    }
}

fn stored(root: &Path, id: i64) -> (String, Option<i64>, Option<String>) {
    let db = root.join("home/development/coach/coach.db");
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row(
            "SELECT status, actual_min, skip_reason FROM tasks WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
}

#[test]
fn done_and_skip_remove_tasks_from_list_and_store_minutes_and_reason() {
    let root = temp_dir("close");
    add_three(&root);
    let done = coach(&root, &["done", "1", "--took", "25"]);
    assert_eq!(
        (done.status.code(), stdout(&done)),
        (Some(0), "done 1\n".into())
    );
    let skip = coach(&root, &["skip", "2", "frozen"]);
    assert_eq!(
        (skip.status.code(), stdout(&skip)),
        (Some(0), "skipped 2\n".into())
    );
    assert_eq!(stdout(&coach(&root, &["list"])), "3  three\n");
    assert_eq!(stored(&root, 1), ("done".into(), Some(25), None));
    assert_eq!(
        stored(&root, 2),
        ("skipped".into(), None, Some("frozen".into()))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn done_without_took_stores_null_minutes() {
    let root = temp_dir("nominutes");
    add_three(&root);
    assert!(coach(&root, &["done", "1"]).status.success());
    assert_eq!(stored(&root, 1), ("done".into(), None, None));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn skip_accepts_every_reason() {
    let root = temp_dir("reasons");
    let reasons = [
        "frozen",
        "cant-start",
        "distracted",
        "low-energy",
        "no-time",
        "other",
    ];
    for (i, reason) in reasons.iter().enumerate() {
        assert!(coach(&root, &["add", "t"]).status.success());
        let id = (i + 1).to_string();
        assert!(coach(&root, &["skip", &id, reason]).status.success());
        assert_eq!(stored(&root, i as i64 + 1).2.as_deref(), Some(*reason));
    }
    assert_eq!(stdout(&coach(&root, &["list"])), "no tasks\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bad_took_values_exit_2_and_change_nothing() {
    let root = temp_dir("badtook");
    add_three(&root);
    for bad in ["0", "-3", "abc"] {
        let out = coach(&root, &["done", "1", "--took", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(stderr(&out).contains("--took"), "{}", stderr(&out));
    }
    assert_eq!(stored(&root, 1).0, "open");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn skip_with_a_missing_or_unknown_reason_exits_2_and_lists_the_valid_ones() {
    let root = temp_dir("badreason");
    add_three(&root);
    for args in [&["skip", "1", "nonsense"][..], &["skip", "1"]] {
        let out = coach(&root, args);
        assert_eq!(out.status.code(), Some(2));
        let err = stderr(&out);
        for needle in [
            "frozen",
            "worried it won't be good enough",
            "cant-start",
            "not sure how to begin",
            "distracted",
            "did other things instead",
            "low-energy",
            "no-time",
            "other",
        ] {
            assert!(err.contains(needle), "{needle} missing from {err}");
        }
    }
    assert_eq!(stored(&root, 1).0, "open");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn done_and_skip_on_unknown_or_closed_tasks_exit_1_and_change_nothing() {
    let root = temp_dir("closed");
    add_three(&root);
    assert!(
        coach(&root, &["done", "1", "--took", "10"])
            .status
            .success()
    );
    assert!(coach(&root, &["skip", "2", "frozen"]).status.success());
    for args in [
        &["done", "99"][..],
        &["skip", "99", "other"],
        &["done", "1", "--took", "99"],
        &["skip", "1", "other"],
        &["done", "2"],
        &["skip", "2", "no-time"],
    ] {
        let out = coach(&root, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(
            stderr(&out).starts_with("coach: no open task "),
            "{}",
            stderr(&out)
        );
    }
    assert_eq!(stored(&root, 1), ("done".into(), Some(10), None));
    assert_eq!(
        stored(&root, 2),
        ("skipped".into(), None, Some("frozen".into()))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn help_lists_done_skip_and_the_reasons() {
    let root = temp_dir("help");
    let help = stdout(&coach(&root, &["--help"]));
    for needle in [
        "done <id>",
        "skip <id> <reason>",
        "cant-start",
        "not sure how to begin",
    ] {
        assert!(help.contains(needle), "{needle}");
    }
    fs::remove_dir_all(root).unwrap();
}

const KEY: &str = "sk-ant-integration-secret-456";

struct Stub {
    url: String,
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Vec<String>>,
}

impl Stub {
    /// Answers every connection with `status` and `body`, and records each request.
    fn start(status: &'static str, body: String) -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut requests = Vec::new();
            while !flag.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).into_owned();
                    let done = text.split_once("\r\n\r\n").is_some_and(|(head, rest)| {
                        let len = head
                            .to_ascii_lowercase()
                            .lines()
                            .find_map(|l| {
                                l.strip_prefix("content-length:")
                                    .map(|v| v.trim().parse().unwrap())
                            })
                            .unwrap_or(0usize);
                        rest.len() >= len
                    });
                    if done || n == 0 {
                        break;
                    }
                }
                requests.push(String::from_utf8_lossy(&data).into_owned());
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
            requests
        });
        Stub { url, stop, handle }
    }

    /// Stops the stub and returns the requests it saw.
    fn finish(self) -> Vec<String> {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.join().unwrap()
    }
}

fn messages_reply(plans_json: &str) -> String {
    serde_json::json!({
        "id": "msg_stub", "type": "message", "role": "assistant",
        "model": "claude-sonnet-5-5", "stop_reason": "end_turn",
        "content": [{"type": "text", "text": plans_json}],
        "usage": {"input_tokens": 10, "output_tokens": 10}
    })
    .to_string()
}

fn plans_for(ids: &[i64]) -> String {
    let plans: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| {
            let slot = ["work", "after", "weekend"][(id % 3) as usize];
            serde_json::json!({
                "id": id, "priority": 1 + (id % 3), "slot": slot,
                "estimate_min": 10 * id,
                "steps": [format!("open task {id}"), "do the first part", "do the rest"]
            })
        })
        .collect();
    serde_json::json!({ "plans": plans }).to_string()
}

fn configure(root: &Path, lines: &str) {
    let file = root.join("coach/config.yaml");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, lines).unwrap();
}

fn coach_with_key(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_coach"))
        .args(args)
        .env("TOOLS_CONFIG", root)
        .env_remove("JQ_TOOLS_CONFIG")
        .env("ANTHROPIC_API_KEY", KEY)
        .env("HOME", root.join("home"))
        .output()
        .unwrap()
}

#[test]
fn plan_stores_results_show_prints_steps_and_a_second_plan_has_nothing_to_do() {
    let root = temp_dir("plan");
    add_three(&root);
    let stub = Stub::start("200 OK", messages_reply(&plans_for(&[1, 2, 3])));
    configure(&root, &format!("backend: api\napi_url: {}\n", stub.url));

    let out = coach_with_key(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "1  P2  after  ~10 min  open task 1\n\
         2  P3  weekend  ~20 min  open task 2\n\
         3  P1  work  ~30 min  open task 3\n\
         planned 3 tasks, about 60 min in all\n"
    );

    let show = coach(&root, &["show", "2"]);
    assert_eq!(show.status.code(), Some(0));
    assert_eq!(
        stdout(&show),
        "2  two\nslot: weekend\npriority: P3\nestimate: ~20 min\n\n1. open task 2\n2. do the first part\n3. do the rest\n"
    );
    assert_eq!(
        stdout(&coach(&root, &["list"])),
        "1  one\n2  two\n3  three\n"
    );

    let again = coach_with_key(&root, &["plan"]);
    assert_eq!(again.status.code(), Some(0));
    assert!(
        stdout(&again).contains("nothing to plan"),
        "{}",
        stdout(&again)
    );
    assert_eq!(
        stub.finish().len(),
        1,
        "the second run must not call the API"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_request_carries_the_model_the_key_header_and_only_the_intended_fields() {
    let root = temp_dir("request");
    for text in ["pay rent", "call mum"] {
        assert!(coach(&root, &["add", text]).status.success());
    }
    let stub = Stub::start("200 OK", messages_reply(&plans_for(&[1, 2])));
    configure(
        &root,
        &format!(
            "backend: api\napi_url: {}\nmodel: test-model\neffort: high\n",
            stub.url
        ),
    );
    assert!(coach_with_key(&root, &["plan"]).status.success());
    let requests = stub.finish();
    assert_eq!(requests.len(), 1);
    let (head, body) = requests[0].split_once("\r\n\r\n").unwrap();
    let head = head.to_ascii_lowercase();
    assert!(head.starts_with("post /v1/messages "), "{head}");
    assert!(head.contains(&format!("x-api-key: {}", KEY.to_ascii_lowercase())));
    assert!(head.contains("anthropic-version: "));
    assert!(!body.contains(KEY));

    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
    let mut keys: Vec<&str> = sent
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["max_tokens", "messages", "model", "output_config", "system"]
    );
    assert_eq!(sent["model"], "test-model");
    assert_eq!(sent["output_config"]["effort"], "high");
    let content = sent["messages"][0]["content"].as_str().unwrap();
    let tasks: serde_json::Value = serde_json::from_str(content).unwrap();
    assert_eq!(
        tasks,
        serde_json::json!({"tasks": [{"id": 1, "text": "pay rent"}, {"id": 2, "text": "call mum"}]})
    );
    let everything = requests[0].to_ascii_lowercase();
    let home = root.join("home").display().to_string().to_ascii_lowercase();
    assert!(!everything.contains(&home) && !everything.contains("config.yaml"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_malformed_reply_leaves_tasks_unplanned_and_exits_1() {
    let root = temp_dir("malformed");
    add_three(&root);
    let broken = [
        messages_reply("this is not json"),
        messages_reply(&plans_for(&[1, 2])),
        messages_reply(&plans_for(&[1, 2, 3, 4])),
        messages_reply(&plans_for(&[1, 2, 3]).replace("\"priority\":2", "\"priority\":9")),
    ];
    for body in broken {
        let stub = Stub::start("200 OK", body);
        configure(&root, &format!("backend: api\napi_url: {}\n", stub.url));
        let out = coach_with_key(&root, &["plan"]);
        stub.finish();
        assert_eq!(out.status.code(), Some(1));
        assert!(stderr(&out).starts_with("coach: "), "{}", stderr(&out));
        assert!(!stderr(&out).contains(KEY));
        assert_eq!(stdout(&out), "");
        let shown = stdout(&coach(&root, &["show", "1"]));
        assert!(
            shown.contains("not planned yet (run coach plan)"),
            "{shown}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_key_exits_1_before_any_connection() {
    let root = temp_dir("nokey");
    add_three(&root);
    let stub = Stub::start("200 OK", messages_reply(&plans_for(&[1, 2, 3])));
    configure(&root, &format!("backend: api\napi_url: {}\n", stub.url));
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr(&out), "coach: set ANTHROPIC_API_KEY to use plan\n");
    assert!(stub.finish().is_empty(), "no connection may be made");
    let empty = Command::new(env!("CARGO_BIN_EXE_coach"))
        .arg("plan")
        .env("TOOLS_CONFIG", &root)
        .env("ANTHROPIC_API_KEY", "")
        .env("HOME", root.join("home"))
        .output()
        .unwrap();
    assert_eq!(empty.status.code(), Some(1));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_api_error_exits_1_without_leaking_the_key_and_changes_nothing() {
    let root = temp_dir("apierr");
    add_three(&root);
    let denied =
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
    let stub = Stub::start("401 Unauthorized", denied.to_string());
    configure(&root, &format!("backend: api\napi_url: {}\n", stub.url));
    let out = coach_with_key(&root, &["plan"]);
    stub.finish();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("coach: "), "{}", stderr(&out));
    assert!(!stderr(&out).contains(KEY));
    assert!(stdout(&coach(&root, &["show", "3"])).contains("not planned yet"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_plain_http_api_url_for_another_host_is_refused_without_a_connection() {
    let root = temp_dir("badurl");
    add_three(&root);
    configure(&root, "backend: api\napi_url: http://example.com\n");
    let out = coach_with_key(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("api_url"), "{}", stderr(&out));
    assert!(!stderr(&out).contains(KEY));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn capture_list_done_and_skip_work_offline_with_no_key_and_an_unreachable_api() {
    let root = temp_dir("offline");
    configure(&root, "api_url: http://127.0.0.1:1\n");
    assert!(coach(&root, &["add", "a"]).status.success());
    assert!(coach(&root, &["add", "b"]).status.success());
    assert!(coach(&root, &["add", "c"]).status.success());
    assert_eq!(stdout(&coach(&root, &["list"])), "1  a\n2  b\n3  c\n");
    assert!(coach(&root, &["done", "1"]).status.success());
    assert!(coach(&root, &["skip", "2", "other"]).status.success());
    assert_eq!(stdout(&coach(&root, &["list"])), "3  c\n");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn show_reports_unknown_ids_unplanned_tasks_and_bad_arguments() {
    let root = temp_dir("show");
    add_three(&root);
    let unknown = coach(&root, &["show", "99"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        stderr(&unknown).starts_with("coach: "),
        "{}",
        stderr(&unknown)
    );
    let plain = coach(&root, &["show", "1"]);
    assert_eq!(plain.status.code(), Some(0));
    assert_eq!(stdout(&plain), "1  one\nnot planned yet (run coach plan)\n");
    for bad in [
        &["show"][..],
        &["show", "x"],
        &["show", "1", "2"],
        &["plan", "now"],
    ] {
        assert_eq!(coach(&root, bad).status.code(), Some(2), "{bad:?}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn help_lists_plan_and_show() {
    let root = temp_dir("planhelp");
    let help = stdout(&coach(&root, &["--help"]));
    assert!(help.contains("plan "), "{help}");
    assert!(help.contains("show <id>"), "{help}");
    assert!(help.contains("ANTHROPIC_API_KEY"), "{help}");
    fs::remove_dir_all(root).unwrap();
}

fn coach_with_input(root: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_coach"))
        .args(args)
        .env("TOOLS_CONFIG", root)
        .env_remove("JQ_TOOLS_CONFIG")
        .env_remove("ANTHROPIC_API_KEY")
        .env("HOME", root.join("home"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

type CheckinRow = (i64, i64, i64, Option<String>, [Option<i64>; 5]);

fn checkins(root: &Path) -> Vec<CheckinRow> {
    let db = root.join("home/development/coach/coach.db");
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT sleep, energy, mood, note, food, rest, exercise, enjoyment, social
             FROM checkins ORDER BY id",
        )
        .unwrap();
    stmt.query_map([], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            [r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?],
        ))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

#[test]
fn a_full_morning_run_stores_one_row_and_replies_kindly() {
    let root = temp_dir("morning-full");
    let out = coach_with_input(&root, &["morning"], "4\n4\n5\nwent well\ny\nn\nyes\n\nn\n");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Sleep last night, 1-5?"), "{text}");
    assert!(text.contains("Good day to start the task"), "{text}");
    assert!(
        text.ends_with("Saved. See your tasks with coach list.\n"),
        "{text}"
    );
    assert_eq!(
        checkins(&root),
        [(
            4,
            4,
            5,
            Some("went well".to_string()),
            [Some(1), Some(0), Some(1), None, Some(0)]
        )]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_morning_run_that_skips_everything_optional_stores_nulls() {
    let root = temp_dir("morning-skip");
    let out = coach_with_input(&root, &["morning"], "3\n3\n3\n");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(checkins(&root), [(3, 3, 3, None, [None; 5])]);
    assert!(stdout(&out).contains("Whatever you get done today counts."));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_low_energy_morning_suggests_a_lighter_day() {
    let root = temp_dir("morning-low");
    let out = coach_with_input(&root, &["morning"], "3\n2\n3\n\n");
    assert!(stdout(&out).contains("A lighter day is fine. Pick the smallest tasks."));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_morning_answers_exit_2_and_store_nothing() {
    let root = temp_dir("morning-bad");
    let out = coach_with_input(&root, &["morning"], "9\nabc\n0\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("nothing saved"), "{}", stderr(&out));
    assert!(!stdout(&out).contains("Saved."));
    let early = coach_with_input(&root, &["morning"], "3\n3\n");
    assert_eq!(early.status.code(), Some(2));
    assert_eq!(checkins(&root), []);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn morning_needs_no_network_and_leaves_add_and_list_working() {
    let root = temp_dir("morning-offline");
    let config = root.join("coach/config.yaml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "api_url: http://127.0.0.1:9\n").unwrap();
    assert!(coach(&root, &["add", "buy milk"]).status.success());
    let out = coach_with_input(&root, &["morning"], "3\n3\n3\n");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(coach(&root, &["add", "call mum"]).status.success());
    assert_eq!(
        stdout(&coach(&root, &["list"])),
        "1  buy milk\n2  call mum\n"
    );
    assert_eq!(checkins(&root).len(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn help_lists_morning() {
    let root = temp_dir("morning-help");
    let help = stdout(&coach(&root, &["--help"]));
    assert!(help.contains("morning"), "{help}");
    assert!(help.contains("stay on this machine"), "{help}");
    fs::remove_dir_all(root).unwrap();
}

const EMPTY_TODAY: &str =
    "Nothing planned for today. Add tasks with coach add, then run coach plan.\n";
const NO_CHECKIN: &str = "No check-in yet today. coach morning takes under a minute.";

/// Plans every listed task in the "after" slot, so the result does not depend on the weekday.
fn plan_all_after(root: &Path, plans: &[(i64, i64, i64)]) {
    for (id, _, _) in plans {
        assert!(
            coach(root, &["add", &format!("task {id}")])
                .status
                .success()
        );
    }
    let body: Vec<serde_json::Value> = plans
        .iter()
        .map(|(id, priority, estimate)| {
            serde_json::json!({
                "id": id, "priority": priority, "slot": "after",
                "estimate_min": estimate,
                "steps": [format!("first step of {id}"), "do the middle", "finish"]
            })
        })
        .collect();
    let reply = messages_reply(&serde_json::json!({ "plans": body }).to_string());
    let stub = Stub::start("200 OK", reply);
    configure(root, &format!("backend: api\napi_url: {}\n", stub.url));
    let out = coach_with_key(root, &["plan"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    stub.finish();
}

fn morning(root: &Path, sleep: u8, energy: u8) {
    let out = coach_with_input(root, &["morning"], &format!("{sleep}\n{energy}\n3\n"));
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

fn four_tasks(name: &str) -> PathBuf {
    let root = temp_dir(name);
    plan_all_after(&root, &[(1, 2, 30), (2, 1, 20), (3, 1, 10), (4, 3, 5)]);
    root
}

fn today_text(root: &Path) -> String {
    let out = coach(root, &["today"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    stdout(&out)
}

fn db(root: &Path) -> rusqlite::Connection {
    rusqlite::Connection::open(root.join("home/development/coach/coach.db")).unwrap()
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn a_normal_day_with_four_planned_tasks_shows_three_with_first_steps() {
    let root = four_tasks("today-normal");
    morning(&root, 3, 3);
    assert_eq!(
        today_text(&root),
        "Today's focus (3)\n\n\
         3  task 3\n  first step: first step of 3\n  ~10 min\n\n\
         2  task 2\n  first step: first step of 2\n  ~20 min\n\n\
         1  task 1\n  first step: first step of 1\n  ~30 min\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_low_energy_check_in_lowers_the_count_and_prefers_the_smallest_tasks() {
    let root = four_tasks("today-low");
    morning(&root, 3, 2);
    assert_eq!(
        today_text(&root),
        "Today's focus (2)\n\n\
         4  task 4\n  first step: first step of 4\n  ~5 min\n\n\
         3  task 3\n  first step: first step of 3\n  ~10 min\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn low_sleep_alone_also_lowers_the_count() {
    let root = four_tasks("today-sleep");
    morning(&root, 2, 4);
    assert!(today_text(&root).starts_with("Today's focus (2)\n"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn without_a_check_in_today_keeps_three_and_adds_one_gentle_line() {
    let root = four_tasks("today-nocheckin");
    let text = today_text(&root);
    assert!(text.starts_with("Today's focus (3)\n"), "{text}");
    assert!(text.ends_with(&format!("\n\n{NO_CHECKIN}\n")), "{text}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn three_low_energy_days_and_no_completions_give_one_task_and_a_kind_note() {
    let root = four_tasks("today-burnout");
    morning(&root, 3, 2);
    let now = unix_now();
    for days_ago in [1, 2] {
        db(&root)
            .execute(
                "INSERT INTO checkins (created_at, sleep, energy, mood) VALUES (?1, 3, 1, 3)",
                [now - days_ago * 86_400],
            )
            .unwrap();
    }
    let text = today_text(&root);
    assert_eq!(
        text,
        "Today's focus (1)\n\n\
         4  task 4\n  first step: first step of 4\n  ~5 min\n\n\
         Energy has been low for a few days. Today is a light day: one task is plenty, and rest counts too.\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn with_nothing_planned_today_says_how_to_add_and_plan_and_exits_zero() {
    let root = temp_dir("today-empty");
    assert_eq!(today_text(&root), EMPTY_TODAY);
    assert!(coach(&root, &["add", "not planned yet"]).status.success());
    assert_eq!(today_text(&root), EMPTY_TODAY);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recent_actuals_and_skips_shape_the_estimate_and_add_one_hint_each() {
    let root = temp_dir("today-patterns");
    plan_all_after(
        &root,
        &[
            (1, 1, 10),
            (2, 1, 10),
            (3, 1, 10),
            (4, 1, 10),
            (5, 1, 10),
            (6, 1, 10),
        ],
    );
    for id in ["1", "2", "3"] {
        assert!(coach(&root, &["done", id, "--took", "30"]).status.success());
    }
    for id in ["4", "5"] {
        assert!(coach(&root, &["skip", id, "frozen"]).status.success());
    }
    assert!(coach(&root, &["add", "still waiting"]).status.success());
    morning(&root, 3, 3);
    assert_eq!(
        today_text(&root),
        "Today's focus (1)\n\n\
         6  task 6\n  first step: first step of 6\n  ~10 min (you often need about 30 min)\n\n\
         Tasks have felt heavy lately. Aim for \"good enough\" and stop after 10 minutes.\n\
         1 task is waiting for coach plan\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tasks_closed_before_schema_five_are_ignored_by_the_time_windows() {
    let root = temp_dir("today-legacy");
    plan_all_after(&root, &[(1, 1, 10), (2, 1, 10), (3, 1, 10), (4, 1, 10)]);
    for id in ["1", "2", "3"] {
        assert!(coach(&root, &["done", id, "--took", "30"]).status.success());
    }
    db(&root)
        .execute("UPDATE tasks SET closed_at = NULL", [])
        .unwrap();
    morning(&root, 3, 3);
    let text = today_text(&root);
    assert!(text.contains("~10 min\n"), "{text}");
    assert!(!text.contains("you often need"), "{text}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn today_needs_no_key_and_no_network() {
    let root = four_tasks("today-offline");
    configure(&root, "api_url: http://127.0.0.1:1\n");
    let out = coach(&root, &["today"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).starts_with("Today's focus (3)\n"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bad_focus_settings_stop_today_only_and_name_the_key() {
    let root = four_tasks("today-badconfig");
    for (line, key) in [
        ("focus_count: 9", "focus_count"),
        ("focus_count: 0", "focus_count"),
        ("utc_offset_minutes: 900", "utc_offset_minutes"),
        ("utc_offset_minutes: later", "utc_offset_minutes"),
    ] {
        configure(&root, &format!("{line}\n"));
        let out = coach(&root, &["today"]);
        assert_eq!(out.status.code(), Some(1), "{line}");
        assert!(stderr(&out).contains(key), "{}", stderr(&out));
        assert_eq!(stdout(&out), "");
        assert_eq!(coach(&root, &["list"]).status.code(), Some(0), "{line}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_focus_count_and_offset_settings_are_used() {
    let root = four_tasks("today-settings");
    configure(
        &root,
        "focus_count: 1\nutc_offset_minutes: 60\napi_url: http://127.0.0.1:1\n",
    );
    let text = today_text(&root);
    assert!(text.starts_with("Today's focus (1)\n"), "{text}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn today_takes_no_arguments_and_help_lists_it() {
    let root = temp_dir("today-args");
    assert_eq!(coach(&root, &["today", "extra"]).status.code(), Some(2));
    let help = stdout(&coach(&root, &["--help"]));
    assert!(help.contains("  today  "), "{help}");
    assert!(help.contains("Every other command"), "{help}");
    fs::remove_dir_all(root).unwrap();
}

struct FakeClaude {
    dir: PathBuf,
}

impl FakeClaude {
    /// A stand-in `claude` that records how it was run and prints `reply`, then exits with `code`.
    fn new(root: &Path, reply: &str, code: i32) -> FakeClaude {
        use std::os::unix::fs::PermissionsExt;
        let dir = root.join("fake");
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("claude");
        fs::write(
            &script,
            r#"#!/bin/sh
d="$(dirname "$0")"
printf '%s\0' "$@" > "$d/argv"
cat > "$d/stdin"
pwd -P > "$d/cwd"
ls -A > "$d/cwd_listing"
env | grep '^ANTHROPIC_' | cut -d= -f1 > "$d/env_names"
cat "$d/reply"
exit "$(cat "$d/code")"
"#,
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(dir.join("reply"), reply).unwrap();
        fs::write(dir.join("code"), code.to_string()).unwrap();
        FakeClaude { dir }
    }

    fn command(&self) -> String {
        self.dir.join("claude").to_string_lossy().into_owned()
    }

    fn recorded(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap()
    }
}

fn envelope_for(plans_json: &str) -> String {
    serde_json::json!({
        "type": "result", "subtype": "success", "is_error": false,
        "result": plans_json,
        "structured_output": serde_json::from_str::<serde_json::Value>(plans_json).unwrap()
    })
    .to_string()
}

fn coach_claude(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_coach"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("TOOLS_CONFIG", root)
        .env_remove("JQ_TOOLS_CONFIG")
        .env("ANTHROPIC_API_KEY", KEY)
        .env("ANTHROPIC_AUTH_TOKEN", "token-secret")
        .env("ANTHROPIC_BASE_URL", "http://127.0.0.1:1")
        .env("HOME", root.join("home"))
        .output()
        .unwrap()
}

fn claude_root(name: &str, fake_reply: &str, code: i32) -> (PathBuf, FakeClaude) {
    let root = temp_dir(name);
    add_three(&root);
    let fake = FakeClaude::new(&root, fake_reply, code);
    configure(&root, &format!("claude_command: {}\n", fake.command()));
    (root, fake)
}

fn nothing_planned(root: &Path) {
    let out = coach(root, &["show", "1"]);
    assert!(stdout(&out).contains("not planned yet"), "{}", stdout(&out));
}

#[test]
fn the_default_backend_plans_through_claude_without_an_api_key() {
    let (root, fake) = claude_root("cli-ok", &envelope_for(&plans_for(&[1, 2, 3])), 0);
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "1  P2  after  ~10 min  open task 1\n\
         2  P3  weekend  ~20 min  open task 2\n\
         3  P1  work  ~30 min  open task 3\n\
         planned 3 tasks, about 60 min in all\n"
    );
    assert!(stdout(&coach(&root, &["show", "2"])).contains("do the first part"));
    assert!(
        fake.recorded("argv")
            .starts_with("-p\0--model\0claude-sonnet-5-5\0")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn claude_gets_the_schema_and_flags_and_the_tasks_only_on_stdin() {
    let (root, fake) = claude_root("cli-args", &envelope_for(&plans_for(&[1, 2, 3])), 0);
    configure(
        &root,
        &format!(
            "claude_command: {}\nmodel: test-model\neffort: high\n",
            fake.command()
        ),
    );
    assert!(coach(&root, &["plan"]).status.success());
    let argv = fake.recorded("argv");
    let args: Vec<&str> = argv.split_terminator('\0').collect();
    let after = |flag: &str| args[args.iter().position(|a| *a == flag).unwrap() + 1];
    assert_eq!(after("--model"), "test-model");
    assert_eq!(after("--effort"), "high");
    assert_eq!(after("--output-format"), "json");
    assert_eq!(after("--tools"), "");
    assert_eq!(after("--setting-sources"), "");
    assert!(after("--json-schema").contains("\"plans\""));
    assert!(args.contains(&"--no-session-persistence"));
    assert!(!args.contains(&"--bare"));
    assert!(
        !argv.contains("three") && !argv.contains("\"tasks\""),
        "task text in argv"
    );
    let stdin: serde_json::Value = serde_json::from_str(&fake.recorded("stdin")).unwrap();
    assert_eq!(
        stdin,
        serde_json::json!({"tasks": [
            {"id": 1, "text": "one"},
            {"id": 2, "text": "two"},
            {"id": 3, "text": "three"}
        ]})
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn claude_runs_in_an_empty_folder_outside_the_repo_and_home_with_the_anthropic_variables_gone() {
    let (root, fake) = claude_root("cli-env", &envelope_for(&plans_for(&[1, 2, 3])), 0);
    assert!(coach_claude(&root, &["plan"]).status.success());
    let cwd = PathBuf::from(fake.recorded("cwd").trim());
    let repo = fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
    let home = fs::canonicalize(root.join("home")).unwrap();
    assert!(
        !cwd.starts_with(&repo) && !repo.starts_with(&cwd),
        "{}",
        cwd.display()
    );
    assert!(cwd != home && !home.starts_with(&cwd), "{}", cwd.display());
    assert!(cwd.starts_with(fs::canonicalize(std::env::temp_dir()).unwrap()));
    assert_eq!(fake.recorded("cwd_listing"), "");
    assert!(!cwd.exists(), "the temporary folder was left behind");
    assert_eq!(fake.recorded("env_names"), "");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_failing_claude_leaves_tasks_unplanned_and_exits_1_with_a_kind_message() {
    let login = r#"{"type":"result","is_error":true,"result":"Not logged in · Please run /login"}"#;
    let (root, _fake) = claude_root("cli-login", login, 1);
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        "coach: run claude and log in, then try again\n"
    );
    nothing_planned(&root);
    fs::remove_dir_all(root).unwrap();

    let other = r#"{"type":"result","is_error":true,"result":"overloaded"}"#;
    let (root, _fake) = claude_root("cli-err", other, 1);
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        "coach: claude reported an error: overloaded\n"
    );
    nothing_planned(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_invalid_or_unparseable_claude_reply_changes_nothing() {
    for (name, reply, expected) in [
        ("junk", "this is not json".to_string(), "was not understood"),
        (
            "badplan",
            envelope_for(&plans_for(&[1, 2])),
            "did not pass its checks",
        ),
        (
            "shape",
            r#"{"is_error":false}"#.to_string(),
            "was not understood",
        ),
    ] {
        let (root, _fake) = claude_root(&format!("cli-{name}"), &reply, 0);
        let out = coach(&root, &["plan"]);
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(stderr(&out).contains(expected), "{}", stderr(&out));
        nothing_planned(&root);
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn a_missing_claude_command_says_it_was_not_found() {
    let root = temp_dir("cli-missing");
    add_three(&root);
    configure(&root, "claude_command: /no/such/dir/claude\n");
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        "coach: claude was not found. Install Claude Code and log in, or set backend: api in the config\n"
    );
    nothing_planned(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_claude_that_outlives_the_timeout_is_killed() {
    let root = temp_dir("cli-slow");
    add_three(&root);
    let dir = root.join("slow");
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("claude");
    fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    configure(&root, &format!("claude_command: {}\n", script.display()));
    let started = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_coach"))
        .arg("plan")
        .env("TOOLS_CONFIG", &root)
        .env("COACH_INTERNAL_CLAUDE_TIMEOUT_MS", "300")
        .env("HOME", root.join("home"))
        .output()
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("took longer than"),
        "{}",
        stderr(&out)
    );
    nothing_planned(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn backend_api_still_demands_the_key_and_never_runs_claude() {
    let (root, fake) = claude_root("cli-api", &envelope_for(&plans_for(&[1, 2, 3])), 0);
    configure(
        &root,
        &format!("backend: api\nclaude_command: {}\n", fake.command()),
    );
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr(&out), "coach: set ANTHROPIC_API_KEY to use plan\n");
    assert!(!fake.dir.join("argv").exists(), "claude must not run");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_invalid_backend_stops_plan_only() {
    let root = temp_dir("cli-badbackend");
    add_three(&root);
    configure(&root, "backend: cloud\n");
    let out = coach(&root, &["plan"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("backend must be claude or api"),
        "{}",
        stderr(&out)
    );
    assert_eq!(
        stdout(&coach(&root, &["list"])),
        "1  one\n2  two\n3  three\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_help_text_says_plan_uses_the_claude_login_by_default() {
    let root = temp_dir("cli-help");
    let help = stdout(&coach(&root, &["--help"]));
    assert!(
        help.contains("Claude login") && help.contains("backend: api"),
        "{help}"
    );
    fs::remove_dir_all(root).unwrap();
}
