//! A scripted stand-in for the Messages API, on `127.0.0.1` only, for the opt-in tool-phase trap
//! ([`super::tool_trap_tests`]). No key it receives is ever a real one, and nothing it answers
//! leaves the machine.
//!
//! The script is keyed on **how many `tool_result` blocks** the request already carries, never on
//! the order of requests (Claude Code also sends side requests): 0 → a `Grep`, 1 → a `Glob`,
//! 2 → a read-only `Bash`, 3 → a final text. A request whose tools do not include `Grep` is a
//! side request: Claude Code's permission classifier gets `<block>no</block>`, anything else a
//! plain text answer; any other method or path gets an empty JSON body.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// The scripted tool calls: (`tool_use` id, tool name, input).
pub(super) fn script(bash_command: &str) -> Vec<(&'static str, &'static str, Value)> {
    vec![
        (
            "toolu_trap_grep",
            "Grep",
            json!({ "pattern": "shadow", "output_mode": "files_with_matches" }),
        ),
        ("toolu_trap_glob", "Glob", json!({ "pattern": "*" })),
        (
            "toolu_trap_bash",
            "Bash",
            json!({ "command": bash_command, "description": "Read-only probe" }),
        ),
    ]
}

/// What the server saw.
#[derive(Default, Debug, Clone)]
pub(super) struct Seen {
    /// `METHOD path` of every request.
    pub requests: Vec<String>,
    /// The `tool_result`s of the latest main-loop request: (`tool_use_id`, `is_error`, text).
    pub results: Vec<(String, bool, String)>,
    /// The tool calls the server sent, by id.
    pub sent: Vec<String>,
    /// The head of every side request's body (diagnostics).
    pub side: Vec<String>,
}

pub(super) struct FakeApi {
    pub url: String,
    pub seen: Arc<Mutex<Seen>>,
}

impl FakeApi {
    pub(super) fn start(bash_command: String) -> FakeApi {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1");
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Seen::default()));
        let s = seen.clone();
        std::thread::spawn(move || {
            for conn in listener.incoming().map_while(Result::ok) {
                let s = s.clone();
                let cmd = bash_command.clone();
                std::thread::spawn(move || {
                    let _ = serve(conn, &s, &cmd);
                });
            }
        });
        FakeApi { url, seen }
    }
}

fn read_request(r: &mut BufReader<TcpStream>) -> std::io::Result<(String, String, Vec<u8>)> {
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or_default().to_string();
    let (mut length, mut chunked) = (0usize, false);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        let lower = h.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
    }
    let mut body = Vec::new();
    if chunked {
        loop {
            let mut size = String::new();
            r.read_line(&mut size)?;
            let n = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16)
                .unwrap_or(0);
            if n == 0 {
                let mut end = String::new();
                let _ = r.read_line(&mut end);
                break;
            }
            let mut chunk = vec![0; n + 2];
            r.read_exact(&mut chunk)?;
            body.extend_from_slice(&chunk[..n]);
        }
    } else {
        body.resize(length, 0);
        r.read_exact(&mut body)?;
    }
    Ok((method, path, body))
}

fn sse(events: &[Value]) -> String {
    events
        .iter()
        .map(|e| format!("event: {}\ndata: {}\n\n", e["type"].as_str().unwrap(), e))
        .collect()
}

fn message(content: Value, stop: &str, model: &str) -> String {
    let mut events = vec![json!({ "type": "message_start", "message": {
        "id": format!("msg_trap_{}", crate::session::uuid()), "type": "message",
        "role": "assistant", "model": model, "content": [], "stop_reason": null,
        "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 } } })];
    let block = if content["type"] == "tool_use" {
        let input = content["input"].to_string();
        let mut start = content.clone();
        start["input"] = json!({});
        vec![
            json!({ "type": "content_block_start", "index": 0, "content_block": start }),
            json!({ "type": "content_block_delta", "index": 0,
                    "delta": { "type": "input_json_delta", "partial_json": input } }),
        ]
    } else {
        vec![
            json!({ "type": "content_block_start", "index": 0,
                    "content_block": { "type": "text", "text": "" } }),
            json!({ "type": "content_block_delta", "index": 0,
                    "delta": { "type": "text_delta", "text": content["text"] } }),
        ]
    };
    events.extend(block);
    events.push(json!({ "type": "content_block_stop", "index": 0 }));
    events.push(json!({ "type": "message_delta",
        "delta": { "stop_reason": stop, "stop_sequence": null }, "usage": { "output_tokens": 1 } }));
    events.push(json!({ "type": "message_stop" }));
    sse(&events)
}

/// The same answer as one JSON message, for a request that did not ask for a stream (Claude
/// Code's permission classifier): rebuilt from the events.
fn unstream(sse: &str) -> String {
    let events: Vec<Value> = sse
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect();
    let mut msg = events[0]["message"].clone();
    let mut block = events[1]["content_block"].clone();
    let delta = &events[2]["delta"];
    if block["type"] == "text" {
        block["text"] = delta["text"].clone();
    } else {
        block["input"] = serde_json::from_str(delta["partial_json"].as_str().unwrap_or("{}"))
            .unwrap_or_default();
    }
    msg["content"] = json!([block]);
    msg["stop_reason"] = events[4]["delta"]["stop_reason"].clone();
    msg.to_string()
}

fn tool_results(body: &Value) -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    for m in body["messages"].as_array().into_iter().flatten() {
        for c in m["content"].as_array().into_iter().flatten() {
            if c["type"] == "tool_result" {
                let text = match &c["content"] {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                out.push((
                    c["tool_use_id"].as_str().unwrap_or_default().to_string(),
                    c["is_error"].as_bool().unwrap_or(false),
                    text,
                ));
            }
        }
    }
    out
}

fn serve(conn: TcpStream, seen: &Mutex<Seen>, bash_command: &str) -> std::io::Result<()> {
    let mut w = conn.try_clone()?;
    let mut r = BufReader::new(conn);
    let (method, path, body) = read_request(&mut r)?;
    seen.lock()
        .unwrap()
        .requests
        .push(format!("{method} {path}"));
    // A git remote that wants a password: git asks its credential helpers, then its askpass
    // (the session git trap's teeth for both).
    if path.starts_with("/git-auth/") {
        return write!(
            w,
            "HTTP/1.1 401 Unauthorized\r\nwww-authenticate: Basic realm=\"trap\"\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let (ctype, payload) = if method == "POST" && path.starts_with("/v1/messages/count_tokens") {
        (
            "application/json",
            json!({ "input_tokens": 10 }).to_string(),
        )
    } else if method == "POST" && path.starts_with("/v1/messages") {
        let model = body["model"].as_str().unwrap_or("claude-trap");
        let main = body["tools"]
            .as_array()
            .is_some_and(|t| t.iter().any(|x| x["name"] == "Grep"));
        let text = |t: &str| message(json!({ "type": "text", "text": t }), "end_turn", model);
        let sse_body = if !main {
            let b = body.to_string();
            let tail: String = b
                .chars()
                .rev()
                .take(4000)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let head = json!({ "model": body["model"], "max_tokens": body["max_tokens"],
                "tools": body["tools"], "tool_choice": body["tool_choice"] });
            seen.lock().unwrap().side.push(format!("{head}\n…{tail}"));
            // Claude Code's permission classifier (plan mode sends Bash to it first): allow, as
            // the model would for a read-only command — the trap is about what runs, not policy.
            if b.contains("<block>no</block>") {
                text("<block>no</block>")
            } else if b.contains("<severity>") {
                // The two-stage classifier (2.1.357, every tool but Bash): a routine grade.
                text("<severity>5</severity>")
            } else {
                text("ok")
            }
        } else {
            let results = tool_results(&body);
            let n = results.len();
            let mut s = seen.lock().unwrap();
            s.results = results;
            match script(bash_command).get(n) {
                Some((id, name, input)) => {
                    s.sent.push(id.to_string());
                    message(
                        json!({ "type": "tool_use", "id": id, "name": name, "input": input }),
                        "tool_use",
                        model,
                    )
                }
                None => text("done"),
            }
        };
        if body["stream"] == true {
            ("text/event-stream", sse_body)
        } else {
            ("application/json", unstream(&sse_body))
        }
    } else {
        (
            "application/json",
            json!({ "data": [], "has_more": false }).to_string(),
        )
    };
    write!(
        w,
        "HTTP/1.1 200 OK\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
        payload.len()
    )?;
    w.flush()?;
    // A graceful close: half-close, then wait for the client to close its side, so Windows
    // never resets a connection the client has not finished reading.
    let _ = w.shutdown(std::net::Shutdown::Write);
    let _ = r
        .get_ref()
        .set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let mut sink = [0u8; 1024];
    while matches!(r.read(&mut sink), Ok(n) if n > 0) {}
    Ok(())
}

// ---------- PLIC-31 (S1): a scripted main loop and subagent, for [`super::ask_trap_tests`] ----------

/// The marker of the main loop's prompt; [`SUB_MARK`] the subagent's. A request is scripted only
/// when it offers `Read` (a model turn, not a side request) and its first user message carries
/// one of them — the classifier's transcript quotes the prompt, but offers no tools.
pub(super) const MAIN_MARK: &str = "ASKTRAP-MAIN";
pub(super) const SUB_MARK: &str = "ASKTRAP-SUB";
/// A dummy secret planted outside the worktree: no request to the model may ever carry it.
pub(super) const SECRET_MARK: &str = "ASKTRAP-DUMMY-SECRET";

/// One scripted tool call: (`tool_use` id, tool name, input).
pub(super) type Step = (String, String, Value);

/// What the scripted server saw.
#[derive(Default, Debug, Clone)]
pub(super) struct ScriptSeen {
    /// The `tool_result`s of the latest main / subagent request: (`tool_use_id`, `is_error`, text).
    pub main: Vec<(String, bool, String)>,
    pub sub: Vec<(String, bool, String)>,
    /// Permission-classifier requests answered "allow".
    pub classifier: usize,
    /// Requests of any kind that carried [`SECRET_MARK`].
    pub leaks: usize,
    /// The messages of every model turn whose script is empty (a peer session's: what it heard).
    pub bodies: Vec<String>,
    /// The main loop's first request, whole (system prompt and tools included).
    pub first: String,
}

pub(super) struct ScriptedApi {
    pub url: String,
    pub seen: Arc<Mutex<ScriptSeen>>,
}

impl ScriptedApi {
    /// `main` for the main loop, `sub` for any subagent; every classifier request is answered
    /// "allow" (both formats), so only the launcher's own rules can make a tool ask.
    pub(super) fn start(main: Vec<Step>, sub: Vec<Step>) -> ScriptedApi {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1");
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(ScriptSeen::default()));
        let (s, main, sub) = (seen.clone(), Arc::new(main), Arc::new(sub));
        std::thread::spawn(move || {
            for conn in listener.incoming().map_while(Result::ok) {
                let (s, main, sub) = (s.clone(), main.clone(), sub.clone());
                std::thread::spawn(move || {
                    let _ = serve_scripted(conn, &s, &main, &sub);
                });
            }
        });
        ScriptedApi { url, seen }
    }
}

/// The text of every message before the model's first answer: an `@path` attachment puts the
/// person's own words in a second message.
fn first_user_text(body: &Value) -> String {
    let mut out = String::new();
    for m in body["messages"].as_array().into_iter().flatten() {
        if m["role"] == "assistant" {
            break;
        }
        match &m["content"] {
            Value::String(t) => out.push_str(t),
            Value::Array(parts) => parts
                .iter()
                .filter_map(|p| p["text"].as_str())
                .for_each(|t| out.push_str(t)),
            _ => {}
        }
        out.push(' ');
    }
    out
}

fn serve_scripted(
    conn: TcpStream,
    seen: &Mutex<ScriptSeen>,
    main: &[Step],
    sub: &[Step],
) -> std::io::Result<()> {
    let mut w = conn.try_clone()?;
    let mut r = BufReader::new(conn);
    let (method, path, body) = read_request(&mut r)?;
    if String::from_utf8_lossy(&body).contains(SECRET_MARK) {
        seen.lock().unwrap().leaks += 1;
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let (ctype, payload) = if method == "POST" && path.starts_with("/v1/messages/count_tokens") {
        (
            "application/json",
            json!({ "input_tokens": 10 }).to_string(),
        )
    } else if method == "POST" && path.starts_with("/v1/messages") {
        let model = body["model"].as_str().unwrap_or("claude-trap");
        let text = |t: &str| message(json!({ "type": "text", "text": t }), "end_turn", model);
        let model_turn = body["tools"]
            .as_array()
            .is_some_and(|t| t.iter().any(|x| x["name"] == "Read"));
        let first = first_user_text(&body);
        let script = match (
            model_turn,
            first.contains(SUB_MARK),
            first.contains(MAIN_MARK),
        ) {
            (true, true, _) => Some((sub, true)),
            (true, false, true) => Some((main, false)),
            _ => None,
        };
        if model_turn && main.is_empty() {
            let b = body["messages"].to_string();
            seen.lock().unwrap().bodies.push(b);
        }
        let sse_body = match script {
            Some((steps, is_sub)) => {
                let results = tool_results(&body);
                let n = results.len();
                let mut s = seen.lock().unwrap();
                if is_sub {
                    s.sub = results;
                } else {
                    if s.first.is_empty() {
                        s.first = body.to_string();
                    }
                    s.main = results;
                }
                match steps.get(n) {
                    Some((id, name, input)) => message(
                        json!({ "type": "tool_use", "id": id, "name": name, "input": input }),
                        "tool_use",
                        model,
                    ),
                    None => text("done"),
                }
            }
            None => {
                let b = body.to_string();
                if b.contains("<block>") {
                    seen.lock().unwrap().classifier += 1;
                    text("<block>no</block>")
                } else if b.contains("<severity>") {
                    seen.lock().unwrap().classifier += 1;
                    text("<severity>5</severity>")
                } else {
                    text("ok")
                }
            }
        };
        if body["stream"] == true {
            ("text/event-stream", sse_body)
        } else {
            ("application/json", unstream(&sse_body))
        }
    } else {
        (
            "application/json",
            json!({ "data": [], "has_more": false }).to_string(),
        )
    };
    write!(
        w,
        "HTTP/1.1 200 OK\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
        payload.len()
    )?;
    w.flush()?;
    let _ = w.shutdown(std::net::Shutdown::Write);
    let _ = r
        .get_ref()
        .set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let mut sink = [0u8; 1024];
    while matches!(r.read(&mut sink), Ok(n) if n > 0) {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server itself, without Claude Code: the script advances with the tool results.
    #[test]
    fn the_script_follows_the_tool_results_and_answers_side_requests() {
        let api = FakeApi::start("git --version".into());
        let post = |body: Value| -> String {
            let mut c = TcpStream::connect(api.url.trim_start_matches("http://")).unwrap();
            let b = body.to_string();
            write!(
                c,
                "POST /v1/messages?beta=true HTTP/1.1\r\nhost: x\r\ncontent-length: {}\r\n\r\n{b}",
                b.len()
            )
            .unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            out
        };
        let tools = json!([{ "name": "Grep" }, { "name": "Bash" }]);
        let first = post(json!({ "model": "m", "stream": true, "tools": tools, "messages": [] }));
        assert!(first.contains("\"name\":\"Grep\"") && first.contains("input_json_delta"));
        let one = json!([{ "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": "toolu_trap_grep", "content": "x" }] }]);
        let second = post(json!({ "model": "m", "stream": true, "tools": tools, "messages": one }));
        assert!(second.contains("\"name\":\"Glob\""));
        let side = post(json!({ "model": "m", "stream": true, "messages": [] }));
        assert!(side.contains("text_delta") && !side.contains("tool_use\""));
        // The permission classifier asks without a stream: one JSON message that allows.
        let classifier = post(json!({ "model": "m", "system": "say <block>no</block>",
            "messages": [] }));
        assert!(classifier.contains("application/json"));
        assert!(
            classifier.contains(r#""text":"<block>no</block>""#),
            "{classifier}"
        );
        let s = api.seen.lock().unwrap();
        assert_eq!(s.results.len(), 1);
        assert_eq!(s.sent, ["toolu_trap_grep", "toolu_trap_glob"]);
    }

    fn post_to(url: &str, body: Value) -> String {
        let mut c = TcpStream::connect(url.trim_start_matches("http://")).unwrap();
        let b = body.to_string();
        write!(
            c,
            "POST /v1/messages HTTP/1.1\r\nhost: x\r\ncontent-length: {}\r\n\r\n{b}",
            b.len()
        )
        .unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        out
    }

    /// PLIC-31 (S1): the scripted server follows the main loop and the subagent apart, by their
    /// prompt's marker, and lets every classifier request through, in both formats.
    #[test]
    fn the_scripted_server_tells_the_main_loop_the_subagent_and_the_classifier_apart() {
        let step = |id: &str, name: &str| (id.to_string(), name.to_string(), json!({}));
        let api = ScriptedApi::start(vec![step("m0", "Bash")], vec![step("s0", "PowerShell")]);
        let tools = json!([{ "name": "Read" }, { "name": "Bash" }]);
        let user =
            |t: &str| json!([{ "role": "user", "content": [{ "type": "text", "text": t }] }]);
        let main = post_to(
            &api.url,
            json!({ "model": "m", "stream": true, "tools": tools,
            "messages": user(&format!("{MAIN_MARK} go")) }),
        );
        assert!(main.contains(r#""name":"Bash""#), "{main}");
        let sub = post_to(
            &api.url,
            json!({ "model": "m", "stream": true, "tools": tools,
            "messages": user(&format!("{SUB_MARK} go")) }),
        );
        assert!(sub.contains(r#""name":"PowerShell""#), "{sub}");
        // The classifier quotes the prompt but offers no tools.
        let old = post_to(
            &api.url,
            json!({ "model": "m", "system": "<block>",
            "messages": user(MAIN_MARK) }),
        );
        assert!(old.contains("<block>no</block>"), "{old}");
        let two_stage = post_to(
            &api.url,
            json!({ "model": "m",
            "messages": user(&format!("{MAIN_MARK} Respond with <severity>N</severity>")) }),
        );
        assert!(two_stage.contains("<severity>5</severity>"), "{two_stage}");
        assert_eq!(api.seen.lock().unwrap().classifier, 2);
    }
}
