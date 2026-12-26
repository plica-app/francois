//! One `claude` child spoken to with control requests (FR-2, FR-4, FR-8). It is never sent a user
//! message, so no model is ever called: the only line this module can write is a `control_request`.
//!
//! What the CLI answers may hold secrets. A reply has no `Serialize`, its `Debug` prints nothing of
//! it, a refusal's text is only ever compared, and the child's stderr is never read back. Requests
//! are logged by subtype, outcome and duration (FR-59).

use crate::process_util::{CommandBuilder, FrameReader, OwnedChild};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// A successful answer's `response`, empty when the CLI gave none.
pub struct Reply(Value);

impl Reply {
    /// May hold secrets: read what is needed and drop it.
    pub fn value(&self) -> &Value {
        &self.0
    }
}

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reply(<redacted>)")
    }
}

/// The CLI said no. Its sentence may quote an address, so it can be compared but not taken out.
#[derive(PartialEq)]
pub struct Refusal {
    pub code: Option<String>,
    text: String,
}

impl Refusal {
    pub fn is(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
    pub fn says(&self, words: &str) -> bool {
        self.text
            .to_ascii_lowercase()
            .contains(&words.to_ascii_lowercase())
    }
}

impl std::fmt::Debug for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Refusal(<redacted>)")
    }
}

#[derive(Debug, PartialEq)]
pub enum ControlError {
    /// No reply before the deadline, or the process died.
    NoAnswer,
    /// This CLI does not know the request.
    Unsupported,
    Refused(Refusal),
}

type Outcome = Result<Reply, ControlError>;
/// `None` once the process is gone: nobody will answer any more.
type Waiting = Arc<Mutex<Option<HashMap<String, mpsc::Sender<Outcome>>>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn parse_response(line: &str) -> Option<(String, Outcome)> {
    let mut v: Value = serde_json::from_str(line).ok()?;
    if v.get("type")?.as_str()? != "control_response" {
        return None;
    }
    let mut response = v.get_mut("response")?.take();
    let id = response.get("request_id")?.as_str()?.to_string();
    let text = |key: &str| {
        response
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    if text("subtype").as_deref() == Some("success") {
        let reply = response
            .get_mut("response")
            .map(Value::take)
            .unwrap_or(Value::Null);
        return Some((id, Ok(Reply(reply))));
    }
    let refusal = Refusal {
        code: text("error_code"),
        text: text("error").unwrap_or_default(),
    };
    let unknown =
        refusal.is("unsupported_request") || refusal.says("Unsupported control request subtype");
    Some((
        id,
        Err(if unknown {
            ControlError::Unsupported
        } else {
            ControlError::Refused(refusal)
        }),
    ))
}

pub struct ControlProcess {
    child: OwnedChild,
    /// Dropping it closes the child's stdin, once what was queued is written.
    input: Mutex<Option<mpsc::Sender<String>>>,
    waiting: Waiting,
}

impl ControlProcess {
    fn start(command: CommandBuilder) -> std::io::Result<Self> {
        let child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .start_owned()?;
        let pipes = child.take_stdin().zip(child.take_stdout());
        let (mut stdin, stdout) =
            pipes.ok_or_else(|| std::io::Error::other("the child has no pipes"))?;

        // A thread of its own: a child that stops reading must not hold up a caller or a close.
        let (input, lines) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            for line in lines {
                let sent = stdin
                    .write_all(line.as_bytes())
                    .and_then(|()| stdin.flush());
                if sent.is_err() {
                    break;
                }
            }
        });

        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let answers = waiting.clone();
        std::thread::spawn(move || {
            let mut reader = FrameReader::new(BufReader::new(stdout));
            while let Ok(Some(line)) = reader.read_frame() {
                let Some((id, outcome)) = parse_response(&line) else {
                    continue; // hooks, system lines, anything that is not an answer
                };
                let caller = lock(&answers).as_mut().and_then(|w| w.remove(&id));
                if let Some(caller) = caller {
                    let _ = caller.send(outcome);
                }
            }
            // Dropping the senders wakes every caller.
            lock(&answers).take();
        });
        Ok(ControlProcess {
            child,
            input: Mutex::new(Some(input)),
            waiting,
        })
    }

    /// Send `{subtype, …fields}` and wait for its answer. Several callers may wait at once.
    pub fn request(
        &self,
        subtype: &str,
        fields: Map<String, Value>,
        deadline: Duration,
    ) -> Outcome {
        let started = Instant::now();
        let outcome = self.ask(subtype, fields, deadline);
        if let Err(e) = &outcome {
            let word = match e {
                ControlError::NoAnswer => "no answer",
                ControlError::Unsupported => "unsupported",
                ControlError::Refused(_) => "refused",
            };
            let ms = started.elapsed().as_millis();
            eprintln!("mcp: {subtype}: {word} after {ms} ms");
        }
        outcome
    }

    fn ask(&self, subtype: &str, mut fields: Map<String, Value>, deadline: Duration) -> Outcome {
        fields.insert("subtype".into(), subtype.into());
        let id = crate::ids::uuid();
        let line = serde_json::json!({
            "type": "control_request", "request_id": id, "request": fields,
        });
        let (tx, rx) = mpsc::channel();
        match lock(&self.waiting).as_mut() {
            Some(waiting) => waiting.insert(id.clone(), tx),
            None => return Err(ControlError::NoAnswer),
        };
        let queued = lock(&self.input)
            .as_ref()
            .is_some_and(|input| input.send(format!("{line}\n")).is_ok());
        let outcome = if queued {
            rx.recv_timeout(deadline)
                .unwrap_or(Err(ControlError::NoAnswer))
        } else {
            Err(ControlError::NoAnswer)
        };
        if let Some(waiting) = lock(&self.waiting).as_mut() {
            waiting.remove(&id);
        }
        outcome
    }

    /// A request about one server.
    pub fn about(&self, subtype: &str, server_id: &str, deadline: Duration) -> Outcome {
        let mut fields = Map::new();
        fields.insert("serverName".into(), server_id.into());
        self.request(subtype, fields, deadline)
    }

    pub fn is_alive(&self) -> bool {
        lock(&self.waiting).is_some() && matches!(self.child.try_wait(), Ok(None))
    }

    /// FR-4: close stdin, give it 2 s, then end the whole tree. `mcp_toggle` answers before it
    /// writes, so a direct kill would lose the choice. Returns once the process is gone.
    pub fn close(&self) {
        lock(&self.input).take();
        if let Err(e) = self.child.close() {
            eprintln!("mcp: a control process did not end cleanly: {}", e.kind());
        }
    }
}

// ---------- every process the app must not leave behind ----------

trait Ends: Send + Sync {
    fn end(&self);
}
impl Ends for ControlProcess {
    fn end(&self) {
        self.close();
    }
}
impl Ends for OwnedChild {
    fn end(&self) {
        let _ = self.terminate();
    }
}

/// Every child of this domain, so that quitting ends them all.
#[derive(Default)]
pub struct Processes {
    running: Mutex<Vec<Weak<dyn Ends>>>,
    closed: AtomicBool,
}

pub enum VersionProbe {
    Found(String),
    Unreadable,
    Missing,
}

impl Processes {
    fn check_open(&self) -> std::io::Result<()> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("the app is closing"));
        }
        Ok(())
    }

    /// False when the app is quitting: the caller must end the process itself.
    fn track(&self, process: Weak<dyn Ends>) -> bool {
        let mut running = lock(&self.running);
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        running.retain(|p| p.strong_count() > 0);
        running.push(process);
        true
    }

    pub fn start(&self, command: CommandBuilder) -> std::io::Result<Arc<ControlProcess>> {
        self.check_open()?;
        let process = Arc::new(ControlProcess::start(command)?);
        let weak: Weak<ControlProcess> = Arc::downgrade(&process);
        if !self.track(weak) {
            process.close();
            return Err(std::io::Error::other("the app is closing"));
        }
        Ok(process)
    }

    /// `claude --version`, bounded. Its whole tree is ended, unlike `run_bounded`'s: behind a `.cmd`
    /// shim the real process is a grandchild.
    pub fn version(&self, command: CommandBuilder, deadline: Duration) -> VersionProbe {
        let started = self
            .check_open()
            .and_then(|()| command.stdout(Stdio::piped()).start_owned());
        let child = match started {
            Ok(child) => Arc::new(child),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return VersionProbe::Missing,
            Err(_) => return VersionProbe::Unreadable,
        };
        let weak: Weak<OwnedChild> = Arc::downgrade(&child);
        if !self.track(weak) {
            child.end();
            return VersionProbe::Unreadable;
        }
        let (tx, rx) = mpsc::channel();
        if let Some(stdout) = child.take_stdout() {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut text = String::new();
                let _ = stdout.take(4096).read_to_string(&mut text);
                let _ = tx.send(text);
            });
        }
        let text = rx.recv_timeout(deadline).ok();
        let status = text.is_some().then(|| child.close().ok()).flatten();
        child.end();
        match (text.as_deref().and_then(parse_version), status) {
            (Some(found), _) => VersionProbe::Found(found),
            // What a shell answers for a command it cannot find (the WSL launch).
            (None, Some(status)) if status.code() == Some(127) => VersionProbe::Missing,
            _ => VersionProbe::Unreadable,
        }
    }

    /// Quitting: every process is closed in parallel, and gone when this returns.
    pub fn stop_all(&self) {
        let running: Vec<_> = {
            let mut running = lock(&self.running);
            self.closed.store(true, Ordering::SeqCst);
            running.drain(..).filter_map(|p| p.upgrade()).collect()
        };
        let closing: Vec<_> = running
            .into_iter()
            .map(|p| std::thread::spawn(move || p.end()))
            .collect();
        for thread in closing {
            let _ = thread.join();
        }
    }
}

/// `2.1.353 (Claude Code)` → `2.1.353`.
fn parse_version(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|word| version_parts(word).is_some())
        .map(str::to_string)
}

fn version_parts(version: &str) -> Option<[u32; 3]> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u32>().ok());
    let out = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(out)
}

/// An unreadable version is tried anyway (FR-7).
pub fn is_older(found: &str, minimum: &str) -> bool {
    matches!((version_parts(found), version_parts(minimum)), (Some(f), Some(m)) if f < m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::testutil::{alive, eventually, World};
    use serde_json::json;

    const LONG: Duration = Duration::from_secs(20);

    fn start(w: &World) -> (Processes, Arc<ControlProcess>) {
        let processes = Processes::default();
        let process = processes.start(w.command(&w.control_args(&[]))).unwrap();
        (processes, process)
    }

    #[test]
    fn answers_reach_their_own_caller_whatever_the_order() {
        let w = World::new();
        w.fake(json!({ "servers": [{ "name": "a", "status": "connected" }],
            "replies": { "mcp_reconnect": { "after": 300 } } }));
        let (_all, process) = start(&w);
        let slow = process.clone();
        let slow = std::thread::spawn(move || slow.about("mcp_reconnect", "a", LONG));
        let reply = process.request("mcp_status", Map::new(), LONG).unwrap();
        assert_eq!(reply.value()["mcpServers"][0]["name"], "a");
        assert_eq!(*slow.join().unwrap().unwrap().value(), Value::Null);
        process.close();
        assert!(!process.is_alive());
        assert_eq!(
            process.request("mcp_status", Map::new(), LONG).unwrap_err(),
            ControlError::NoAnswer
        );
    }

    #[test]
    fn a_refusal_silence_and_a_sudden_exit_are_told_apart() {
        for (reply, expected) in [
            (
                json!({ "error": "x", "error_code": "unsupported_request" }),
                "Unsupported",
            ),
            (
                json!({ "error": "Unsupported control request subtype: mcp_status" }),
                "Unsupported",
            ),
            (
                json!({ "error": "canary at https://h.io", "error_code": "canary-code" }),
                "Refused",
            ),
            (json!("silent"), "NoAnswer"),
            (json!("exit"), "NoAnswer"),
        ] {
            let w = World::new();
            w.fake(json!({ "servers": [], "replies": { "mcp_status": reply.clone() } }));
            let (_all, process) = start(&w);
            // Only silence needs a short deadline; a cold node start must not be mistaken for it.
            let deadline = if reply == json!("silent") {
                Duration::from_millis(500)
            } else {
                LONG
            };
            let started = Instant::now();
            let error = process
                .request("mcp_status", Map::new(), deadline)
                .unwrap_err();
            let shown = format!("{error:?}");
            assert!(shown.starts_with(expected), "{reply}: {shown}");
            assert!(!shown.contains("canary"));
            assert!(
                started.elapsed() < LONG,
                "an exit must not wait for the deadline"
            );
            process.close();
        }
    }

    #[test]
    fn a_choice_written_after_its_answer_survives_the_close() {
        let w = World::new();
        w.fake(json!({ "servers": [{ "name": "a", "status": "connected" }], "writeDelay": 200 }));
        let (_all, process) = start(&w);
        let mut fields = Map::new();
        fields.insert("serverName".into(), "a".into());
        fields.insert("enabled".into(), false.into());
        process.request("mcp_toggle", fields, LONG).unwrap();
        process.close();
        assert_eq!(
            w.recorded("toggled"),
            [json!({ "toggled": "a", "enabled": false })]
        );
    }

    #[test]
    fn closing_ends_the_process_and_what_it_started() {
        // A child that ignores the end of its stdin, with a server of its own.
        let w = World::new();
        w.fake(json!({ "servers": [], "stubborn": true, "spawns": true }));
        let (_all, process) = start(&w);
        process.request("mcp_status", Map::new(), LONG).unwrap();
        let pids = w.pids();
        assert_eq!(pids.len(), 2);
        assert!(pids.iter().all(|p| alive(*p)));
        process.close();
        eventually(|| pids.iter().all(|p| !alive(*p)));
    }

    #[test]
    fn quitting_closes_everything_at_once_and_starts_nothing_more() {
        let w = World::new();
        w.fake(json!({ "servers": [], "stubborn": true, "spawns": true }));
        let processes = Processes::default();
        let open: Vec<_> = (0..3)
            .map(|_| processes.start(w.command(&w.control_args(&[]))).unwrap())
            .collect();
        for p in &open {
            p.request("mcp_status", Map::new(), LONG).unwrap();
        }
        let pids = w.pids();
        let started = Instant::now();
        processes.stop_all();
        assert!(
            started.elapsed() < Duration::from_secs(6),
            "one after the other"
        );
        eventually(|| pids.iter().all(|p| !alive(*p)));
        assert!(processes.start(w.command(&w.control_args(&[]))).is_err());
    }

    /// FR-5 on Windows: an npm install is a `.cmd` shim, so the JSON crosses `cmd.exe`.
    #[cfg(windows)]
    #[test]
    fn the_settings_and_the_close_cross_a_cmd_shim() {
        let w = World::new();
        w.fake(json!({ "servers": [], "stubborn": true, "spawns": true }));
        let shim = w.shim();
        let held: Vec<String> = ["a b", "x&y", "50%PATH%", "q\"uote", "^caret|pipe>out", "é!"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let args = w.control_args(&held);
        let processes = Processes::default();
        let process = processes
            .start(w.in_repo(crate::process_util::spawn(&shim).args(&args)))
            .unwrap();
        process.request("mcp_status", Map::new(), LONG).unwrap();
        assert_eq!(w.recorded("argv")[0]["argv"], json!(args));
        let pids = w.pids();
        assert_eq!(pids.len(), 2);
        process.close();
        eventually(|| pids.iter().all(|p| !alive(*p)));
    }

    #[test]
    fn versions_are_read_and_compared_by_number() {
        assert_eq!(
            parse_version("2.1.353 (Claude Code)\n").as_deref(),
            Some("2.1.353")
        );
        assert_eq!(parse_version("nope"), None);
        for (found, older) in [
            ("2.1.62", true),
            ("2.1.63", false),
            ("2.1.353", false),
            ("2.0.99", true),
            ("2.1.62-beta.1", true),
            ("?", false),
        ] {
            assert_eq!(is_older(found, "2.1.63"), older, "{found}");
        }
    }

    #[test]
    fn a_version_probe_is_bounded_and_tells_a_missing_cli() {
        let w = World::new();
        let probe = |w: &World, ms: u64| {
            Processes::default()
                .version(w.command(&["--version".into()]), Duration::from_millis(ms))
        };
        w.fake(json!({ "version": "2.1.353 (Claude Code)" }));
        assert!(matches!(probe(&w, 20_000), VersionProbe::Found(v) if v == "2.1.353"));
        w.fake(json!({ "version": "silent" }));
        assert!(matches!(probe(&w, 1500), VersionProbe::Unreadable));
        let missing = crate::process_util::spawn("francois-no-such-binary-9f3a2b");
        assert!(matches!(
            Processes::default().version(missing, LONG),
            VersionProbe::Missing
        ));
    }
}
