use std::time::Duration;

use serde_json::{Value, json};
use ureq::Agent;

use crate::interview::{self, Conversation, Turn};
use crate::plan::{Planner, SYSTEM_PROMPT, parse_plans, response_schema, user_message};
use crate::planner_prompts;
use crate::store::{PlannedTask, Task};

const API_VERSION: &str = "2026-10-21";
const MAX_TOKENS: u32 = 16_000;
const TIMEOUT: Duration = Duration::from_secs(60);
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Plans tasks with one call to the Claude Messages API.
pub struct AnthropicPlanner {
    endpoint: String,
    model: String,
    effort: String,
    key: String,
}

impl AnthropicPlanner {
    /// Checks the settings. The key is only ever sent in the `x-api-key` header.
    pub fn new(api_url: &str, model: &str, effort: &str, key: &str) -> Result<Self, String> {
        check_api_url(api_url)?;
        if !EFFORTS.contains(&effort) {
            return Err(format!(
                "effort {effort:?} is not one of {}",
                EFFORTS.join(", ")
            ));
        }
        Ok(AnthropicPlanner {
            endpoint: format!("{}/v1/messages", api_url.trim_end_matches('/')),
            model: model.to_string(),
            effort: effort.to_string(),
            key: key.to_string(),
        })
    }
}

impl AnthropicPlanner {
    /// Posts one Messages API request and returns the reply's text.
    fn post(&self, body: Value) -> Result<String, String> {
        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let body = body.to_string();
        let mut response = agent
            .post(&self.endpoint)
            .header("x-api-key", &self.key)
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .send(body)
            .map_err(|e| format!("could not reach the Claude API: {e}"))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("could not read the Claude API reply: {e}"))?;
        if status != 200 {
            return Err(http_error(status, &text));
        }
        extract_text(&text)
    }
}

impl Planner for AnthropicPlanner {
    fn plan(&self, tasks: &[Task]) -> Result<Vec<PlannedTask>, String> {
        parse_plans(&self.post(request_body(&self.model, &self.effort, tasks))?)
    }
}

impl Conversation for AnthropicPlanner {
    fn next(&self, task: &Task, turns: &[Turn], questions_left: usize) -> Result<String, String> {
        let message = interview::user_message(task, turns, questions_left);
        self.post(body_for(
            &self.model,
            &self.effort,
            planner_prompts::SYSTEM_PROMPT,
            &interview::turn_schema(),
            &message,
        ))
    }
}

/// Refuses plain http unless the host is this machine, so the key never travels in the clear.
pub fn check_api_url(url: &str) -> Result<(), String> {
    let bad =
        || format!("api_url {url:?} must be https (http works only for 127.0.0.1 or localhost)");
    let (scheme, rest) = url.split_once("://").ok_or_else(bad)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(bad());
    }
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host);
    match scheme {
        "https" => Ok(()),
        "http" if host == "127.0.0.1" || host == "localhost" => Ok(()),
        _ => Err(bad()),
    }
}

pub fn request_body(model: &str, effort: &str, tasks: &[Task]) -> Value {
    body_for(
        model,
        effort,
        SYSTEM_PROMPT,
        &response_schema(),
        &user_message(tasks),
    )
}

fn body_for(model: &str, effort: &str, system: &str, schema: &Value, message: &str) -> Value {
    json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "system": system,
        "messages": [{"role": "user", "content": message}],
        "output_config": {
            "effort": effort,
            "format": {"type": "json_schema", "schema": schema}
        }
    })
}

/// Returns the first text block of a Messages API reply.
pub fn extract_text(reply: &str) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(reply).map_err(|_| "the Claude API reply was not JSON".to_string())?;
    match value["stop_reason"].as_str() {
        Some("refusal") => return Err("Claude declined to plan these tasks".to_string()),
        Some("max_tokens") => {
            return Err("the reply was cut off. Try again in a moment".to_string());
        }
        _ => {}
    }
    value["content"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|block| block["type"] == "text")
        .and_then(|block| block["text"].as_str())
        .map(str::to_string)
        .ok_or_else(|| "the Claude API reply had no text".to_string())
}

fn http_error(status: u16, body: &str) -> String {
    if status == 401 {
        return "the API key was not accepted. Check ANTHROPIC_API_KEY".to_string();
    }
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_default();
    format!("the Claude API returned status {status} {detail}")
        .trim_end()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Status;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    const KEY: &str = "sk-ant-test-secret-123";

    fn task(id: i64, text: &str) -> Task {
        Task {
            id,
            text: text.to_string(),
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

    #[test]
    fn https_is_required_except_for_loopback_hosts() {
        for ok in [
            "https://api.anthropic.com",
            "https://example.com:8443/x",
            "http://127.0.0.1:8080",
            "http://localhost",
            "http://localhost:9/",
        ] {
            assert_eq!(check_api_url(ok), Ok(()), "{ok}");
        }
        for bad in [
            "http://api.anthropic.com",
            "http://127.0.0.1.evil.com",
            "http://localhost.evil.com",
            "http://127.0.0.1@evil.com",
            "http://evil.com/127.0.0.1",
            "http://evil.com#@127.0.0.1",
            "ftp://127.0.0.1",
            "127.0.0.1:8080",
            "https://",
            "",
        ] {
            assert!(check_api_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_request_body_has_exactly_the_intended_fields() {
        let body = request_body("claude-sonnet-5-5", "medium", &[task(1, "pay rent")]);
        let keys: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            ["max_tokens", "messages", "model", "output_config", "system"]
        );
        assert_eq!(body["model"], "claude-sonnet-5-5");
        assert_eq!(body["max_tokens"], 16000);
        assert_eq!(body["system"], SYSTEM_PROMPT);
        assert_eq!(body["output_config"]["effort"], "medium");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(body["output_config"]["format"]["schema"], response_schema());
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(
            body["messages"][0]["content"],
            serde_json::Value::String(user_message(&[task(1, "pay rent")]))
        );
    }

    fn message(stop: &str, content: &str) -> String {
        format!(
            r#"{{"type":"message","role":"assistant","content":{content},"stop_reason":"{stop}"}}"#
        )
    }

    #[test]
    fn the_reply_text_is_the_first_text_block() {
        let ok = message(
            "end_turn",
            r#"[{"type":"thinking","thinking":""},{"type":"text","text":"{\"plans\":[]}"}]"#,
        );
        assert_eq!(extract_text(&ok).unwrap(), r#"{"plans":[]}"#);
    }

    #[test]
    fn refusals_truncation_and_odd_replies_are_errors_with_kind_wording() {
        let refusal = message("refusal", "[]");
        assert!(extract_text(&refusal).unwrap_err().contains("declined"));
        let cut = message("max_tokens", r#"[{"type":"text","text":"{"}]"#);
        assert!(extract_text(&cut).unwrap_err().contains("cut off"));
        assert!(extract_text(&message("end_turn", "[]")).is_err());
        assert!(extract_text("not json").is_err());
    }

    #[test]
    fn a_bad_effort_or_url_is_refused_before_any_call() {
        assert!(AnthropicPlanner::new("https://x", "m", "extreme", KEY).is_err());
        assert!(AnthropicPlanner::new("http://example.com", "m", "low", KEY).is_err());
        for effort in ["low", "medium", "high", "xhigh", "max"] {
            assert!(AnthropicPlanner::new("https://x", "m", effort, KEY).is_ok());
        }
    }

    fn stub(status: &str, body: String) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        let status = status.to_string();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).into_owned();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if rest.len() >= len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            tx.send(String::from_utf8_lossy(&data).into_owned())
                .unwrap();
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        });
        (url, rx)
    }

    const PLANS: &str = r#"{"plans":[{"id":1,"priority":1,"slot":"work","estimate_min":20,"steps":["open it","read it","do it"]}]}"#;

    #[test]
    fn plan_posts_the_expected_request_and_parses_the_reply() {
        let reply = serde_json::json!({
            "type": "message", "role": "assistant", "stop_reason": "end_turn",
            "content": [{"type": "text", "text": PLANS}]
        });
        let (url, rx) = stub("200 OK", reply.to_string());
        let planner = AnthropicPlanner::new(&url, "claude-sonnet-5-5", "medium", KEY).unwrap();
        let plans = planner.plan(&[task(1, "pay rent")]).unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].steps.len(), 3);

        let request = rx.recv().unwrap();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        let head = head.to_ascii_lowercase();
        assert!(head.starts_with("post /v1/messages http/1.1"), "{head}");
        assert!(head.contains(&format!("x-api-key: {}", KEY.to_ascii_lowercase())));
        assert!(head.contains("anthropic-version: 2026-10-21"));
        assert!(head.contains("content-type: application/json"));
        let sent: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            sent,
            request_body("claude-sonnet-5-5", "medium", &[task(1, "pay rent")])
        );
        assert!(!body.contains(KEY));
    }

    #[test]
    fn an_interview_turn_posts_the_conversation_with_the_interview_prompt_and_schema() {
        let reply = serde_json::json!({
            "type": "message", "role": "assistant", "stop_reason": "end_turn",
            "content": [{"type": "text", "text": "{\"kind\":\"question\"}"}]
        });
        let (url, rx) = stub("200 OK", reply.to_string());
        let planner = AnthropicPlanner::new(&url, "claude-sonnet-5-5", "medium", KEY).unwrap();
        let turns = [interview::Turn {
            from: interview::Speaker::Person,
            text: "after dinner".into(),
        }];
        let text = planner.next(&task(1, "pay rent"), &turns, 4).unwrap();
        assert_eq!(text, "{\"kind\":\"question\"}");
        let request = rx.recv().unwrap();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        assert!(
            head.to_ascii_lowercase()
                .contains(&format!("x-api-key: {}", KEY.to_ascii_lowercase()))
        );
        let sent: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(sent["system"], planner_prompts::SYSTEM_PROMPT);
        assert_eq!(
            sent["output_config"]["format"]["schema"],
            interview::turn_schema()
        );
        assert_eq!(
            sent["messages"][0]["content"],
            serde_json::Value::String(interview::user_message(&task(1, "pay rent"), &turns, 4))
        );
        assert!(!body.contains(KEY));
    }

    #[test]
    fn http_errors_are_reported_kindly_and_never_contain_the_key() {
        let denied = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let (url, _rx) = stub("401 Unauthorized", denied.to_string());
        let planner = AnthropicPlanner::new(&url, "m", "low", KEY).unwrap();
        let err = planner.plan(&[task(1, "a")]).unwrap_err();
        assert!(err.contains("not accepted"), "{err}");
        assert!(!err.contains(KEY));

        let busy = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        let (url, _rx) = stub("529 Overloaded", busy.to_string());
        let planner = AnthropicPlanner::new(&url, "m", "low", KEY).unwrap();
        let err = planner.plan(&[task(1, "a")]).unwrap_err();
        assert!(err.contains("529") && err.contains("Overloaded"), "{err}");
        assert!(!err.contains(KEY));
    }

    #[test]
    fn an_unreachable_server_is_an_error_without_the_key() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let planner =
            AnthropicPlanner::new(&format!("http://127.0.0.1:{port}"), "m", "low", KEY).unwrap();
        let err = planner.plan(&[task(1, "a")]).unwrap_err();
        assert!(!err.contains(KEY), "{err}");
    }
}
