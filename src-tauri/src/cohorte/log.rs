//! A ticket's log, followed while it is on screen
//! (specs/follow-a-ticket-live-in-an-activity-tab.md): one `cohorte.ticket-log/1` document read
//! into the contract's shapes, and the one `cohorte ticket log --follow` there may be at a time.
//! The log holds whatever an agent read, so it is sanitized (SEC-1) and never written, logged or
//! put in an error (SEC-2).

use super::activity::{self, run_id, stage_word};
use super::command::Kind;
use super::read::{self, root_argument, Commands};
use super::stream::Running;
use super::{CohorteEvent, Hub};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::{CommandBuilder, FrameReader};
use serde::Serialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::io::BufReader;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const SCHEMA: &str = "cohorte.ticket-log/";
const MAX_TEXT: usize = 8_000;
const MAX_LINES: usize = 200;
/// How long the first document may take.
const FIRST_WITHIN: Duration = Duration::from_secs(10);
/// Ids ended before their follow was seen: the two commands run on a pool, in no promised order.
const REMEMBERED: usize = 16;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteLogRun {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    pub running: bool,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteLogKind {
    Text,
    Tool,
    Info,
    Error,
    You,
    /// A word this build does not know, or none.
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteLogLine {
    pub kind: CohorteLogKind,
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteLog {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<CohorteLogRun>,
    pub lines: Vec<CohorteLogLine>,
}

// ---------- one document ----------

/// `None`: a line with no text to show.
fn log_line(value: &Value) -> Option<CohorteLogLine> {
    let mut cut = false;
    let text = activity::lines(&value["text"], MAX_TEXT, &mut cut)?;
    let kind = match value["kind"].as_str() {
        Some("text") => CohorteLogKind::Text,
        Some("tool") => CohorteLogKind::Tool,
        Some("info") => CohorteLogKind::Info,
        Some("error") => CohorteLogKind::Error,
        Some("you") => CohorteLogKind::You,
        _ => CohorteLogKind::Unknown,
    };
    Some(CohorteLogLine { kind, text, cut })
}

/// `None`: the run it names cannot be read.
fn log_run(value: &Value) -> Option<Option<CohorteLogRun>> {
    if value.is_null() {
        return Some(None);
    }
    let mut cut = false;
    Some(Some(CohorteLogRun {
        id: run_id(&value["id"], &mut cut)?,
        stage: stage_word(&value["stage"], &mut cut),
        running: value["running"].as_bool() == Some(true),
    }))
}

/// `None`: not a `cohorte.ticket-log/1` document.
fn parse_log(line: &str) -> Option<CohorteLog> {
    let value: Value = serde_json::from_str(line).ok()?;
    let version = value["schema"].as_str()?.strip_prefix(SCHEMA)?;
    if version.split('.').next() != Some("1") {
        return None;
    }
    let published = value["lines"].as_array()?;
    let mut lines: Vec<_> = published.iter().filter_map(log_line).collect();
    lines.drain(..lines.len().saturating_sub(MAX_LINES));
    Some(CohorteLog {
        run: log_run(&value["run"])?,
        lines,
    })
}

// ---------- one follow ----------

enum Msg {
    Stop,
    Line(String),
    Closed,
}

struct Follow {
    id: String,
    /// Set before `Stop`: nothing queued ahead of it goes out.
    ended: Arc<AtomicBool>,
    tx: Sender<Msg>,
    thread: std::thread::JoinHandle<()>,
}

impl Follow {
    /// Returns once its process tree is gone and nothing more can be sent.
    fn stop(self) {
        self.ended.store(true, Ordering::SeqCst);
        let _ = self.tx.send(Msg::Stop);
        let _ = self.thread.join();
    }
}

#[derive(Default)]
struct Slot {
    current: Option<Follow>,
    unfollowed: VecDeque<String>,
    closed: bool,
}

/// The one follow. The lock is held while one ends and the next starts, never by a worker.
#[derive(Default, Clone)]
pub(super) struct Follows(Arc<Mutex<Slot>>);

impl Follows {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the follow before it, then runs `command` and sends what it says.
    fn start(
        &self,
        id: String,
        command: CommandBuilder,
        first_within: Duration,
        emit: impl Fn(CohorteEvent) + Send + 'static,
    ) {
        let mut slot = self.lock();
        if slot.closed || slot.unfollowed.contains(&id) {
            return;
        }
        if let Some(old) = slot.current.take() {
            old.stop();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let ended = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            follow_id: id.clone(),
            ended: ended.clone(),
            emit: Box::new(emit),
        };
        let lines = tx.clone();
        let thread = std::thread::spawn(move || worker.run(command, first_within, lines, &rx));
        slot.current = Some(Follow {
            id,
            ended,
            tx,
            thread,
        });
    }

    /// Ends the follow of that id, and no other.
    pub(super) fn unfollow(&self, id: &str) {
        let mut slot = self.lock();
        if slot.current.as_ref().is_some_and(|follow| follow.id == id) {
            if let Some(follow) = slot.current.take() {
                follow.stop();
            }
        }
        slot.unfollowed.push_back(id.to_string());
        if slot.unfollowed.len() > REMEMBERED {
            slot.unfollowed.pop_front();
        }
    }

    /// App exit: the process is gone on return, and none starts afterwards.
    pub(super) fn close(&self) {
        let mut slot = self.lock();
        slot.closed = true;
        if let Some(follow) = slot.current.take() {
            follow.stop();
        }
    }
}

struct Worker {
    follow_id: String,
    ended: Arc<AtomicBool>,
    emit: Box<dyn Fn(CohorteEvent) + Send>,
}

impl Worker {
    fn send(&self, event: CohorteEvent) {
        if !self.ended.load(Ordering::SeqCst) {
            (self.emit)(event);
        }
    }

    fn run(
        self,
        command: CommandBuilder,
        first_within: Duration,
        tx: Sender<Msg>,
        rx: &Receiver<Msg>,
    ) {
        // Returning from `read` has killed the process.
        self.read(command, first_within, tx, rx);
        self.send(CohorteEvent::LogFailed {
            follow_id: self.follow_id.clone(),
        });
    }

    /// Sends every document until the process ends, says something else, is too slow to say
    /// anything, or is stopped.
    fn read(
        &self,
        command: CommandBuilder,
        first_within: Duration,
        tx: Sender<Msg>,
        rx: &Receiver<Msg>,
    ) {
        if self.ended.load(Ordering::SeqCst) {
            return;
        }
        let Ok(child) = command.stdout(Stdio::piped()).start_owned() else {
            return;
        };
        // Dropping it kills the tree, whichever way this returns.
        let running = Running::new(child);
        let Some(stdout) = running.child.take_stdout() else {
            return;
        };
        std::thread::spawn(move || {
            let mut frames = FrameReader::new(BufReader::new(stdout));
            // A line past 8 MiB ends the read, like a closed pipe.
            while let Ok(Some(line)) = frames.read_frame() {
                if !line.trim().is_empty() && tx.send(Msg::Line(line)).is_err() {
                    return;
                }
            }
            let _ = tx.send(Msg::Closed);
        });
        let mut first_by = Some(Instant::now() + first_within);
        loop {
            let message = match first_by {
                Some(at) => rx
                    .recv_timeout(at.saturating_duration_since(Instant::now()))
                    .ok(),
                None => rx.recv().ok(),
            };
            let Some(Msg::Line(line)) = message else {
                return;
            };
            let Some(log) = parse_log(&line) else {
                return;
            };
            first_by = None;
            self.send(CohorteEvent::Log {
                follow_id: self.follow_id.clone(),
                log,
            });
        }
    }
}

// ---------- the request ----------

fn log_args(id: &str, root: &str) -> Vec<String> {
    ["ticket", "log", id, "--follow", "--json", "--project", root]
        .map(String::from)
        .to_vec()
}

/// `francois:cohorte:followLog`. The hub is only locked to find the ticket.
pub(super) fn follow_log(
    hub: &Hub,
    follows: &Follows,
    project_id: &str,
    id: &str,
    follow_id: &str,
    commands: Commands,
    emit: impl Fn(CohorteEvent) + Send + 'static,
) -> Result<(), AppError> {
    if uuid::Uuid::parse_str(follow_id).is_err() {
        return Err(AppError::new(ErrorCode::InvalidInput, "not a follow"));
    }
    let found = read::find(hub, project_id, id)?;
    let args = log_args(id, &root_argument(&found));
    let command = commands(Kind::Read, &found.key, &args);
    follows.start(follow_id.into(), command, FIRST_WITHIN, emit);
    Ok(())
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
