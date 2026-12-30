//! A decision taken with a button (specs/decide-with-a-button-not-a-terminal.md): `cohorte` runs in
//! a PTY no screen shows, and gets at most one `yes`, only under a confirmation [`super::prompt`]
//! recognises. [`Confirms`] keeps the ones that wait for the user's second click.

use super::act::{self, Acting, Claim};
use super::answer::{self, ELSEWHERE, NOT_UNCHANGED};
use super::command::{self, Host};
use super::decide::{allowed, command_of, CohorteDecision};
use super::lane::sanitize_lines;
use super::prompt::{self, Names, Prompt};
use super::read::{self, Commands};
use super::{Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::shell::{Program, SpawnedShell};
use portable_pty::{ChildKiller, MasterPty};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const EXPIRED: &str = "This confirmation has expired. Nothing was done.";

/// Wide enough that Cohorte's lines are not folded.
const COLS: u16 = 1_000;
const ROWS: u16 = 200;

const YES: &[u8] = b"yes\r";
/// Windows' console asks where the cursor is before the program starts.
const CURSOR_QUERY: &[u8] = b"\x1b[6n";
const CURSOR_REPLY: &[u8] = b"\x1b[1;1R";

const MAX_KEPT: usize = 256 * 1024;
const MAX_SAID: usize = 4_000;
const MAX_REFUSAL: usize = 1_000;
const POLL: Duration = Duration::from_millis(20);
/// How long the output of an ended program is still read.
const DRAIN: Duration = Duration::from_secs(1);

/// `francois:cohorte:startDecision`'s and `endDecision`'s step.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CohorteDecisionStep {
    Taken,
    Confirm { token: String, asks: String },
    Unexpected { says: String, confirmed: bool },
}

#[derive(Clone, Copy)]
pub(super) struct Rules {
    pub(super) table: &'static [Prompt],
    /// Nothing more for this long after a prompt: it is the one that waits.
    pub(super) quiet: Duration,
    /// Nothing for this long, still running: it waits for something else.
    pub(super) silence: Duration,
    /// How long a command is waited for.
    pub(super) answer: Duration,
    /// How long a confirmation stays open.
    pub(super) hold: Duration,
    /// How long a hung-up program has to end before its group is killed. Unix only.
    pub(super) grace: Duration,
}

pub(super) const RULES: Rules = Rules {
    table: prompt::CAPTURED,
    quiet: Duration::from_millis(300),
    silence: Duration::from_secs(10),
    answer: Duration::from_secs(60),
    hold: Duration::from_secs(5 * 60),
    // Cohorte stops its own agents on a hang-up, as in a terminal (`shell/group.rs`).
    grace: Duration::from_secs(10),
};

/// How the program of a decision is built; `true`: its arguments carry the user's words.
pub(super) type Launch<'a> = &'a dyn Fn(&Located, &[String], bool) -> Result<Program, AppError>;

pub(super) struct Env<'a> {
    pub(super) hub: &'a Hub,
    pub(super) acting: &'a Acting,
    pub(super) commands: Commands<'a>,
    pub(super) launch: Launch<'a>,
    pub(super) rules: Rules,
}

pub(super) struct Decision<'a> {
    pub(super) project_id: &'a str,
    pub(super) id: &'a str,
    pub(super) decision: CohorteDecision,
    pub(super) words: Option<&'a str>,
    /// `ask.since` of the ask on screen.
    pub(super) asked_at: Option<u64>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------- one run in a PTY ----------

struct Seen {
    /// The end of the output.
    kept: Vec<u8>,
    /// Every byte so far, the dropped ones included.
    total: usize,
    last: Instant,
    exit: Option<(u32, Instant)>,
    drained: bool,
}

/// One `cohorte` in its PTY, holding the ticket's turn until it is dropped.
struct Run {
    seen: Arc<Mutex<Seen>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// The process, and the group it leads.
    pid: Option<u32>,
    grace: Duration,
    _master: Box<dyn MasterPty + Send>,
    _claim: Claim,
}

enum Waited {
    Prompt,
    Ended(u32),
    /// Something else waits.
    Other,
}

impl Run {
    fn spawn(program: &Program, claim: Claim, grace: Duration) -> Result<Run, AppError> {
        let spawned = crate::shell::spawn_program(program, COLS, ROWS)
            .map_err(|_| act::failed(act::TICKET.not_started))?;
        let SpawnedShell {
            master,
            writer,
            reader,
            killer,
            mut child,
        } = spawned;
        let pid = child.process_id();
        let writer = Arc::new(Mutex::new(writer));
        let seen = Arc::new(Mutex::new(Seen {
            kept: Vec::new(),
            total: 0,
            last: Instant::now(),
            exit: None,
            drained: false,
        }));
        let (into, reply) = (seen.clone(), writer.clone());
        std::thread::spawn(move || read_output(reader, &into, &reply));
        let ended = seen.clone();
        std::thread::spawn(move || loop {
            {
                // Reaped and recorded under one lock: while `exit` is `None`, the pid is ours.
                let mut seen = lock(&ended);
                let code = match child.try_wait() {
                    Ok(None) => None,
                    Ok(Some(status)) => Some(status.exit_code()),
                    Err(_) => Some(1),
                };
                if let Some(code) = code {
                    seen.exit = Some((code, Instant::now()));
                    break;
                }
            }
            std::thread::sleep(POLL);
        });
        Ok(Run {
            seen,
            writer,
            killer,
            pid,
            grace,
            _master: master,
            _claim: claim,
        })
    }

    /// The exit code, once the program has ended and its output is read.
    fn ended(&self) -> Option<u32> {
        let seen = lock(&self.seen);
        seen.exit
            .filter(|(_, at)| seen.drained || at.elapsed() >= DRAIN)
            .map(|(code, _)| code)
    }

    fn running(&self) -> bool {
        lock(&self.seen).exit.is_none()
    }

    fn quiet_for(&self) -> Duration {
        lock(&self.seen).last.elapsed()
    }

    fn total(&self) -> usize {
        lock(&self.seen).total
    }

    /// The output from byte `from`, as plain text.
    fn text(&self, from: usize) -> String {
        let seen = lock(&self.seen);
        let dropped = seen.total - seen.kept.len();
        let at = from.saturating_sub(dropped).min(seen.kept.len());
        prompt::clean(&seen.kept[at..])
    }

    fn until_prompt(&self, decision: CohorteDecision, names: &Names, rules: &Rules) -> Waited {
        let deadline = Instant::now() + rules.answer;
        let mut looked_at = None;
        loop {
            if let Some(code) = self.ended() {
                return Waited::Ended(code);
            }
            if self.running() {
                let (quiet, total) = (self.quiet_for(), self.total());
                if quiet >= rules.quiet && looked_at != Some(total) {
                    looked_at = Some(total);
                    if prompt::recognise(rules.table, decision, names, &self.text(0)) {
                        return Waited::Prompt;
                    }
                }
                if quiet >= rules.silence || Instant::now() >= deadline {
                    return Waited::Other;
                }
            }
            std::thread::sleep(POLL);
        }
    }

    /// The one write of a yes. After it the run is never hung up for being slow.
    fn yes(self, rules: &Rules) -> Result<CohorteDecisionStep, AppError> {
        let from = self.total();
        let written = {
            let mut writer = lock(&self.writer);
            writer.write_all(YES).and_then(|()| writer.flush())
        };
        if written.is_err() && self.running() {
            self.hang_up();
            return Err(act::failed(act::UNCONFIRMED));
        }
        let deadline = Instant::now() + rules.answer;
        loop {
            // Without the terminal's echo of the yes.
            let said = self.text(from);
            let said = said.strip_prefix("yes\n").unwrap_or(&said);
            if let Some(code) = self.ended() {
                return outcome(code, said);
            }
            if self.waits_again(rules.silence, said) {
                let says = tail(said, MAX_SAID);
                self.hang_up();
                return Ok(CohorteDecisionStep::Unexpected {
                    says,
                    confirmed: true,
                });
            }
            if Instant::now() >= deadline {
                self.let_go(from, rules.silence);
                return Err(act::failed(act::UNCONFIRMED));
            }
            std::thread::sleep(POLL);
        }
    }

    /// Still running, quiet, and what it said since the yes ends on a question.
    fn waits_again(&self, silence: Duration, said: &str) -> bool {
        self.running() && self.quiet_for() >= silence && asks_again(said)
    }

    /// The run goes on, however slow; the turn is freed when it ends, or when it asks again.
    fn let_go(self, from: usize, silence: Duration) {
        std::thread::spawn(move || {
            let mut looked_at = None;
            while self.running() {
                let total = self.total();
                // The output is read again only once there is more of it.
                if self.quiet_for() >= silence && looked_at != Some(total) {
                    looked_at = Some(total);
                    if self.waits_again(silence, &self.text(from)) {
                        return self.hang_up();
                    }
                }
                std::thread::sleep(POLL);
            }
        });
    }

    /// Closed unanswered. A program that ignores the hang-up has its group killed after `grace`.
    fn hang_up(mut self) {
        {
            let seen = lock(&self.seen);
            if seen.exit.is_some() {
                return;
            }
            let _ = self.killer.kill();
        }
        kill_group_later(self.seen.clone(), self.pid, self.grace);
    }
}

/// Off the caller's thread. Quitting Francois only hangs up, and is never delayed.
#[cfg(unix)]
fn kill_group_later(seen: Arc<Mutex<Seen>>, pid: Option<u32>, grace: Duration) {
    // Never 0 or 1, which would name other processes.
    let Some(pid) = pid
        .and_then(|pid| i32::try_from(pid).ok())
        .filter(|p| *p > 1)
    else {
        return;
    };
    std::thread::spawn(move || {
        std::thread::sleep(grace);
        // Held over the kill, so that the program cannot be reaped meanwhile.
        let seen = lock(&seen);
        if seen.exit.is_none() {
            // SAFETY: `pid` is our own unreaped child, a session leader since its spawn.
            unsafe { libc::killpg(pid, libc::SIGKILL) };
        }
    });
}

/// Windows: the hang-up already terminates the program.
#[cfg(not(unix))]
fn kill_group_later(_: Arc<Mutex<Seen>>, _: Option<u32>, _: Duration) {}

fn read_output(
    mut reader: Box<dyn Read + Send>,
    seen: &Mutex<Seen>,
    reply: &Mutex<Box<dyn Write + Send>>,
) {
    let mut chunk = [0; 8192];
    // The last bytes of the chunk before, where a query may have started.
    let mut before: Vec<u8> = Vec::new();
    let mut replied = false;
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => &chunk[..read],
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        if !replied {
            before.extend_from_slice(read);
            if before
                .windows(CURSOR_QUERY.len())
                .any(|w| w == CURSOR_QUERY)
            {
                replied = true;
                let mut writer = lock(reply);
                let _ = writer.write_all(CURSOR_REPLY).and_then(|()| writer.flush());
            }
            let kept = before.len().saturating_sub(CURSOR_QUERY.len() - 1);
            before.drain(..kept);
        }
        let mut seen = lock(seen);
        seen.kept.extend_from_slice(read);
        let excess = seen.kept.len().saturating_sub(MAX_KEPT);
        seen.kept.drain(..excess);
        seen.total += read.len();
        seen.last = Instant::now();
    }
    lock(seen).drained = true;
}

/// A line left open that reads as a question: the program waits for a second answer.
fn asks_again(said: &str) -> bool {
    let open = said.rsplit('\n').next().unwrap_or_default().trim_end();
    open.ends_with(['?', ':', ')', ']', '>'])
}

/// The end of Cohorte's words, sanitized.
fn tail(said: &str, max: usize) -> String {
    let said = sanitize_lines(said, usize::MAX);
    let skipped = said.chars().count().saturating_sub(max);
    said.chars()
        .skip(skipped)
        .collect::<String>()
        .trim()
        .to_string()
}

/// FR-8: what an ended run means.
fn outcome(code: u32, said: &str) -> Result<CohorteDecisionStep, AppError> {
    match code {
        // Nothing waits, a checkpoint waits, a question is parked.
        0 | 2 | 3 => Ok(CohorteDecisionStep::Taken),
        4 => Err(act::failed(ELSEWHERE)),
        _ => {
            let words = tail(said, MAX_REFUSAL);
            Err(if words.is_empty() {
                act::failed(act::UNCONFIRMED)
            } else {
                AppError::new(ErrorCode::CohorteRefused, words)
            })
        }
    }
}

// ---------- the open confirmations (FR-7) ----------

struct Open {
    project_id: String,
    id: String,
    decision: CohorteDecision,
    asked_at: Option<u64>,
    /// What the prompt the user read names.
    names: Names,
    run: Run,
}

/// The decisions that wait for the user's yes, by token.
#[derive(Default, Clone)]
pub(super) struct Confirms(Arc<Mutex<HashMap<String, Open>>>);

impl Confirms {
    /// A token, random and valid once; unanswered after `hold`.
    fn keep(&self, open: Open, hold: Duration) -> String {
        let token = uuid::Uuid::new_v4().to_string();
        lock(&self.0).insert(token.clone(), open);
        let (confirms, expired) = (self.clone(), token.clone());
        std::thread::spawn(move || {
            std::thread::sleep(hold);
            if let Some(open) = confirms.take(&expired) {
                open.run.hang_up();
            }
        });
        token
    }

    fn take(&self, token: &str) -> Option<Open> {
        lock(&self.0).remove(token)
    }

    fn hang_up_where(&self, matches: impl Fn(&Open) -> bool) {
        let closed: Vec<Open> = {
            let mut open = lock(&self.0);
            let tokens: Vec<String> = open
                .iter()
                .filter(|(_, open)| matches(open))
                .map(|(token, _)| token.clone())
                .collect();
            tokens.iter().filter_map(|t| open.remove(t)).collect()
        };
        closed.into_iter().for_each(|open| open.run.hang_up());
    }

    /// Something else is asked of this ticket.
    pub(super) fn close(&self, project_id: &str, id: &str) {
        self.hang_up_where(|open| open.project_id == project_id && open.id == id);
    }

    /// Francois quits.
    pub(super) fn close_all(&self) {
        self.hang_up_where(|_| true);
    }
}

// ---------- the two commands ----------

fn invalid(why: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, why)
}

/// Why these words do not fit this decision. Never repeats them.
fn check_words(decision: CohorteDecision, words: Option<&str>) -> Result<(), AppError> {
    use CohorteDecision as D;
    let problem = match (decision, words) {
        // Both are typed by the user in the ticket's terminal.
        (D::Answer | D::Correct, _) => Some("This decision is not taken with a button."),
        (D::Reframe, None) => Some("The text is empty."),
        (D::Reframe | D::Defer, Some(words)) => answer::words_problem(words),
        (_, Some(_)) => Some("This decision takes no words."),
        (_, None) => None,
    };
    problem.map_or(Ok(()), |why| Err(invalid(why)))
}

/// Those the user confirms after reading Cohorte's words.
fn is_confirmed(decision: CohorteDecision) -> bool {
    use CohorteDecision as D;
    matches!(
        decision,
        D::Reject | D::Ship | D::Merge | D::Abandon | D::TakeOver
    )
}

/// A fresh read still allows the decision, for the ask that was on screen. It gives what a prompt
/// about this ticket names.
fn still_allowed(
    env: &Env,
    found: &Located,
    (project_id, id): (&str, &str),
    decision: CohorteDecision,
    asked_at: Option<u64>,
) -> Result<Names, AppError> {
    let (detail, title) =
        read::read_titled(found, project_id, id, env.commands).map_err(|_| act::unread())?;
    let since = detail.ask.as_ref().and_then(|ask| ask.since);
    let names = Names {
        title,
        id: found.feature_id.clone(),
    };
    (allowed(&detail).contains(&decision) && since == asked_at)
        .then_some(names)
        .ok_or_else(|| act::failed(act::MOVED_ON))
}

/// `francois:cohorte:startDecision`: the run, up to Cohorte's confirmation.
pub(super) fn start(env: &Env, request: &Decision) -> Result<CohorteDecisionStep, AppError> {
    let &Decision {
        project_id,
        id,
        decision,
        words,
        asked_at,
    } = request;
    check_words(decision, words)?;
    let found = read::find(env.hub, project_id, id)?;
    env.hub.confirms.close(project_id, id);
    let claim = env
        .acting
        .claim(project_id, id)
        .ok_or_else(|| act::failed(act::BUSY))?;
    let names = still_allowed(env, &found, (project_id, id), decision, asked_at)?;
    let (mut args, _) = command_of(decision, id, found.feature_id.as_deref(), false)
        .ok_or_else(|| act::failed(act::MOVED_ON))?;
    // One argument: words that start with `--` cannot read as a flag.
    args.extend(words.map(|words| format!("--note={words}")));
    let program = (env.launch)(&found, &args, words.is_some())?;
    let run = Run::spawn(&program, claim, env.rules.grace)?;
    match run.until_prompt(decision, &names, &env.rules) {
        Waited::Ended(code) => outcome(code, &run.text(0)),
        Waited::Other => {
            let says = tail(&run.text(0), MAX_SAID);
            run.hang_up();
            Ok(CohorteDecisionStep::Unexpected {
                says,
                confirmed: false,
            })
        }
        Waited::Prompt if is_confirmed(decision) => {
            let asks = tail(&run.text(0), MAX_SAID);
            let open = Open {
                project_id: project_id.into(),
                id: id.into(),
                decision,
                asked_at,
                names,
                run,
            };
            let token = env.hub.confirms.keep(open, env.rules.hold);
            Ok(CohorteDecisionStep::Confirm { token, asks })
        }
        // The click was the confirmation.
        Waited::Prompt => run.yes(&env.rules),
    }
}

/// `francois:cohorte:endDecision`: the user's click on a confirmation.
pub(super) fn end(
    env: &Env,
    token: &str,
    confirm: bool,
) -> Result<Option<CohorteDecisionStep>, AppError> {
    let open = env.hub.confirms.take(token);
    if !confirm {
        if let Some(open) = open {
            open.run.hang_up();
        }
        return Ok(None);
    }
    let open = open.ok_or_else(|| act::failed(EXPIRED))?;
    let ticket = (open.project_id.as_str(), open.id.as_str());
    let checked = read::find(env.hub, ticket.0, ticket.1)
        .map_err(|_| act::failed(act::MOVED_ON))
        .and_then(|found| still_allowed(env, &found, ticket, open.decision, open.asked_at))
        // The user read a prompt about the ticket as it was then.
        .and_then(|names| {
            (names == open.names)
                .then_some(())
                .ok_or_else(|| act::failed(act::MOVED_ON))
        });
    if let Err(error) = checked {
        open.run.hang_up();
        return Err(error);
    }
    if !open.run.running() {
        return Err(act::failed(act::UNCONFIRMED));
    }
    // It may have said more since: the yes only goes under the recognised prompt.
    let said = open.run.text(0);
    if !prompt::recognise(env.rules.table, open.decision, &open.names, &said) {
        let says = tail(&said, MAX_SAID);
        open.run.hang_up();
        return Ok(Some(CohorteDecisionStep::Unexpected {
            says,
            confirmed: false,
        }));
    }
    open.run.yes(&env.rules).map(Some)
}

/// The terminal spec's program (folder, account, `PATH`, distro, environment), and for words one
/// that no `cmd.exe` reads.
pub(super) fn launch(found: &Located, args: &[String], words: bool) -> Result<Program, AppError> {
    let program = command::terminal_program(&found.key, &found.root, args, &Host::current())
        .map_err(|_| act::failed(act::TICKET.not_started))?;
    if !words {
        return Ok(program);
    }
    let node = crate::process_util::resolve_program("node");
    command::carrying_words(&found.key, program, node).ok_or_else(|| act::failed(NOT_UNCHANGED))
}
