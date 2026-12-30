//! The one runner of the `cohorte` runs that move a ticket (FR-2..FR-5 of
//! specs/take-pause-or-stop-a-ticket-from-the-view.md), and its actions: take, pause, resume and
//! stop. Nothing here ever kills one.

use super::command::{self, Kind};
use super::detail::CohorteTicketDetail;
use super::lane::sanitize_lines;
use super::read::{self, Commands};
use super::{GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Read as _;
use std::process::Stdio;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteAction {
    Take,
    Pause,
    Resume,
    Stop,
}

/// Asked of Cohorte, not applied yet.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohortePending {
    Pause,
    Stop,
}

// The sentences the contract has the core carry.
pub(super) const MOVED_ON: &str = "The ticket has moved on. Nothing was done.";
pub(super) const BUSY: &str = "Another action is running on this ticket.";
const NOT_STARTED: &str = "Cohorte did not start. Nothing was done.";
pub(super) const UNCONFIRMED: &str = "Cohorte did not confirm. The ticket shows what it reports.";
pub(super) const ENDED_AT_ONCE: &str =
    "Cohorte stopped right after it started. The ticket shows what it reports.";
pub(super) const UNREAD: &str = "Could not read this ticket. Nothing was done.";
const MAX_REFUSAL: usize = 1_000;

#[derive(Clone, Copy)]
pub(super) struct Limits {
    /// How long the command's own exit is waited for.
    pub(super) answer: Duration,
    /// How long its output is still read once it has exited: the process it leaves behind may
    /// hold the pipe.
    drain: Duration,
    max_bytes: usize,
}

impl Limits {
    pub(super) const fn new(answer: Duration, max_bytes: usize) -> Limits {
        Limits {
            answer,
            drain: Duration::from_secs(1),
            max_bytes,
        }
    }
}

pub(super) const LIMITS: Limits = Limits::new(Duration::from_secs(60), 1024 * 1024);

/// The sentences of a run that does not end well, which name what was run.
#[derive(Clone, Copy)]
pub(super) struct Sentences {
    pub(super) not_started: &'static str,
    pub(super) unconfirmed: &'static str,
}

pub(super) const TICKET: Sentences = Sentences {
    not_started: NOT_STARTED,
    unconfirmed: UNCONFIRMED,
};

type Ticket = (String, String);

/// The tickets an action is running on.
#[derive(Clone, Default)]
pub(super) struct Acting(Arc<Mutex<HashSet<Ticket>>>);

/// One ticket's turn; dropping it frees the ticket.
pub(super) struct Claim {
    acting: Acting,
    ticket: Ticket,
}

impl Acting {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashSet<Ticket>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn claim(&self, project_id: &str, id: &str) -> Option<Claim> {
        let ticket = (project_id.to_string(), id.to_string());
        self.lock().insert(ticket.clone()).then(|| Claim {
            acting: self.clone(),
            ticket,
        })
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.acting.lock().remove(&self.ticket);
    }
}

pub(super) fn failed(why: &str) -> AppError {
    AppError::new(ErrorCode::CohorteActionFailed, why)
}

/// `francois:cohorte:act`. Blocks until Cohorte has answered.
pub(super) fn act(
    hub: &Hub,
    acting: &Acting,
    project_id: &str,
    id: &str,
    action: CohorteAction,
) -> Result<(), AppError> {
    act_with(
        hub,
        acting,
        (project_id, id),
        action,
        &command::command,
        LIMITS,
    )
}

/// What one run asks of Cohorte.
pub(super) trait Request {
    /// What the read made just before it gives.
    type Read;

    /// The read made just before, which must succeed.
    fn read(
        &self,
        found: &Located,
        project_id: &str,
        id: &str,
        commands: Commands,
    ) -> Result<Self::Read, AppError>;

    /// Its argv, when this read still allows it.
    fn args(&self, read: &Self::Read, id: &str, found: &Located) -> Option<Vec<String>>;

    /// How that argv is started.
    fn command(
        &self,
        commands: Commands,
        key: &GroupKey,
        args: &[String],
    ) -> Result<CommandBuilder, AppError>;

    /// How what it printed is read.
    fn answer(&self, out: &[u8]) -> Result<(), AppError>;

    /// Why what was asked does not fit this read, when that is the request's own fault.
    fn check(&self, _read: &Self::Read) -> Result<(), AppError> {
        Ok(())
    }

    /// What is said when this read no longer allows it.
    fn gone(&self) -> &'static str {
        MOVED_ON
    }
}

pub(super) fn unread() -> AppError {
    AppError::new(ErrorCode::CohorteReadFailed, UNREAD)
}

impl Request for CohorteAction {
    type Read = CohorteTicketDetail;

    fn read(
        &self,
        found: &Located,
        project_id: &str,
        id: &str,
        commands: Commands,
    ) -> Result<CohorteTicketDetail, AppError> {
        read::read_found(found, project_id, id, commands)
    }

    fn args(&self, detail: &CohorteTicketDetail, id: &str, found: &Located) -> Option<Vec<String>> {
        detail.actions.contains(self).then(|| {
            let root = read::root_argument(found);
            args(*self, id, found.feature_id.as_deref(), &root)
        })?
    }

    fn command(
        &self,
        commands: Commands,
        key: &GroupKey,
        args: &[String],
    ) -> Result<CommandBuilder, AppError> {
        Ok(commands(Kind::Action, key, args))
    }

    fn answer(&self, out: &[u8]) -> Result<(), AppError> {
        answer(*self, out)
    }
}

/// FR-2: a request runs only when a read made just now still allows it. One at a time per ticket.
pub(super) fn act_with(
    hub: &Hub,
    acting: &Acting,
    (project_id, id): (&str, &str),
    request: impl Request,
    commands: Commands,
    limits: Limits,
) -> Result<(), AppError> {
    let found = read::find(hub, project_id, id)?;
    // A confirmation left open on this ticket is closed unanswered, and this goes on.
    hub.confirms.close(project_id, id);
    let claim = acting.claim(project_id, id).ok_or_else(|| failed(BUSY))?;
    let fresh = request
        .read(&found, project_id, id, commands)
        .map_err(|_| unread())?;
    request.check(&fresh)?;
    let args = request
        .args(&fresh, id, &found)
        .ok_or_else(|| failed(request.gone()))?;
    let command = request.command(commands, &found.key, &args)?;
    let out = run(command, limits, claim, TICKET)?;
    request.answer(&out)
}

/// FR-3. `None`: a feature is needed and the ticket has none.
fn args(
    action: CohorteAction,
    ticket: &str,
    feature: Option<&str>,
    root: &str,
) -> Option<Vec<String>> {
    let head = match action {
        CohorteAction::Take => ["take", ticket, "--detach"],
        CohorteAction::Pause => ["autopilot", feature?, "--pause"],
        CohorteAction::Resume => ["autopilot", feature?, "--resume"],
        CohorteAction::Stop => ["autopilot", feature?, "--cancel"],
    };
    let tail = ["--json", "--no-interactive", "--project", root];
    Some(head.into_iter().chain(tail).map(String::from).collect())
}

/// FR-4: one run that is waited for, never killed. The claim is held until the command has
/// exited, however long after the caller stopped waiting.
pub(super) fn run(
    command: CommandBuilder,
    limits: Limits,
    claim: Claim,
    said: Sentences,
) -> Result<Vec<u8>, AppError> {
    start(command, limits, claim, said, || {})?.wait()
}

/// A command [`start`]ed, still to be waited for.
pub(super) struct Started {
    exit: Receiver<()>,
    end: Receiver<()>,
    kept: Arc<Mutex<Vec<u8>>>,
    limits: Limits,
    said: Sentences,
}

/// The first half of [`run`]. `ended` runs once the command has exited, however late.
pub(super) fn start(
    command: CommandBuilder,
    limits: Limits,
    claim: Claim,
    said: Sentences,
    ended: impl FnOnce() + Send + 'static,
) -> Result<Started, AppError> {
    let mut child = command
        .stdout(Stdio::piped())
        .start()
        .map_err(|_| failed(said.not_started))?;
    let stdout = child.stdout.take();
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (drained, end) = channel();
    let into = kept.clone();
    // Reads to the end, however late that is, so that no writer meets a full or closed pipe.
    std::thread::spawn(move || {
        if let Some(mut stdout) = stdout {
            let mut chunk = [0; 8192];
            loop {
                match stdout.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut kept = into.lock().unwrap_or_else(PoisonError::into_inner);
                        let room = limits.max_bytes.saturating_sub(kept.len());
                        kept.extend_from_slice(&chunk[..n.min(room)]);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        }
        let _ = drained.send(());
    });
    let (exited, exit) = channel();
    // Reaps the command whenever it ends.
    std::thread::spawn(move || {
        let _ = child.wait();
        drop(claim);
        ended();
        let _ = exited.send(());
    });
    Ok(Started {
        exit,
        end,
        kept,
        limits,
        said,
    })
}

impl Started {
    /// Its output, once it has exited; past the limit it is left to run.
    pub(super) fn wait(self) -> Result<Vec<u8>, AppError> {
        self.exit
            .recv_timeout(self.limits.answer)
            .map_err(|_| failed(self.said.unconfirmed))?;
        let _ = self.end.recv_timeout(self.limits.drain);
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(std::mem::take(&mut *kept))
    }
}

/// Whether an answer is of this schema, major 1.
pub(super) fn is_schema(value: &Value, name: &str) -> bool {
    value["schema"]
        .as_str()
        .and_then(|schema| schema.strip_prefix(name))
        .is_some_and(|version| version.split('.').next() == Some("1"))
}

/// Cohorte's refusal, when the answer is one; `unconfirmed` when it gives no words.
pub(super) fn refusal(value: &Value, unconfirmed: &str) -> Option<AppError> {
    is_schema(value, "cohorte.error/").then(|| {
        value["error"]["message"]
            .as_str()
            .map(|message| sanitize_lines(message, MAX_REFUSAL))
            .filter(|message| !message.is_empty())
            .map_or_else(
                || failed(unconfirmed),
                |words| AppError::new(ErrorCode::CohorteRefused, words),
            )
    })
}

/// FR-5: by the content, not the exit code.
pub(super) fn answer(action: CohorteAction, out: &[u8]) -> Result<(), AppError> {
    let value: Value = serde_json::from_slice(out).map_err(|_| failed(UNCONFIRMED))?;
    let is = |name: &str| is_schema(&value, name);
    if let Some(refused) = refusal(&value, UNCONFIRMED) {
        return Err(refused);
    }
    let control = |states: &[&str]| {
        is("cohorte.autopilot-control/")
            && value["state"]
                .as_str()
                .is_some_and(|state| states.contains(&state))
    };
    let accepted = match action {
        CohorteAction::Take if is("cohorte.detached/") => match value.get("detached") {
            Some(Value::Object(_)) => true,
            // The drive had already ended.
            Some(Value::Null) => match value["exitCode"].as_i64() {
                Some(0 | 2) => true,
                _ => return Err(failed(ENDED_AT_ONCE)),
            },
            _ => false,
        },
        CohorteAction::Take => false,
        CohorteAction::Pause | CohorteAction::Stop => control(&["requested", "applied"]),
        CohorteAction::Resume => control(&["withdrawn"]),
    };
    accepted.then_some(()).ok_or_else(|| failed(UNCONFIRMED))
}

#[cfg(test)]
mod tests {
    use super::*;
    use CohorteAction::{Pause, Resume, Stop, Take};

    const DETACHED: &str = include_str!("fixtures/v1.0.1/take-detached.json");
    const REQUESTED: &str = include_str!("fixtures/v1.0.1/control-pause-requested.json");
    const WITHDRAWN: &str = include_str!("fixtures/v1.0.1/control-resume-withdrawn.json");
    const CANCELLED: &str = include_str!("fixtures/v1.0.1/control-cancel.json");
    const NOT_RUNNING: &str = include_str!("fixtures/v1.0.1/control-not-running.json");
    const PERSON_ONLY: &str = include_str!("fixtures/v1.0.1/error-person-only.json");

    #[test]
    fn each_action_has_one_argv_and_never_a_note() {
        let tail = ["--json", "--no-interactive", "--project", "/w/app"];
        for (action, head) in [
            (Take, ["take", "t-1", "--detach"]),
            (Pause, ["autopilot", "feat-1", "--pause"]),
            (Resume, ["autopilot", "feat-1", "--resume"]),
            (Stop, ["autopilot", "feat-1", "--cancel"]),
        ] {
            let argv = args(action, "t-1", Some("feat-1"), "/w/app").unwrap();
            assert_eq!(argv, [&head[..], &tail[..]].concat(), "{action:?}");
            let wsl = command::wsl_args(Kind::Action, "Ubuntu", None, &argv);
            assert_eq!(wsl[wsl.len() - argv.len() - 1], "cohorte");
            assert!(wsl.ends_with(&argv));
            assert!(!wsl.iter().any(|a| a.starts_with("--note")));
        }
        for action in [Pause, Resume, Stop] {
            assert_eq!(args(action, "t-1", None, "/w/app"), None);
        }
    }

    fn outcome(action: CohorteAction, out: &str) -> Result<(), (ErrorCode, String)> {
        answer(action, out.as_bytes()).map_err(|e| (e.code, e.message))
    }

    fn not_done(message: &str) -> Result<(), (ErrorCode, String)> {
        Err((ErrorCode::CohorteActionFailed, message.into()))
    }

    #[test]
    fn the_answers_that_accept() {
        assert_eq!(outcome(Take, DETACHED), Ok(()));
        assert_eq!(outcome(Pause, REQUESTED), Ok(()));
        assert_eq!(outcome(Stop, REQUESTED), Ok(()));
        assert_eq!(outcome(Stop, CANCELLED), Ok(()));
        assert_eq!(outcome(Resume, WITHDRAWN), Ok(()));
    }

    #[test]
    fn a_take_whose_drive_already_ended_is_read_by_its_exit_code() {
        let ended = |code: &str| {
            format!(r#"{{"schema":"cohorte.detached/1","detached":null{code},"feature":{{}}}}"#)
        };
        for code in [r#","exitCode":0"#, r#","exitCode":2"#] {
            assert_eq!(outcome(Take, &ended(code)), Ok(()), "{code}");
        }
        for code in [r#","exitCode":1"#, r#","exitCode":3"#, ""] {
            assert_eq!(
                outcome(Take, &ended(code)),
                not_done(ENDED_AT_ONCE),
                "{code}"
            );
        }
    }

    #[test]
    fn a_refusal_carries_cohortes_words() {
        for action in [Take, Pause, Resume, Stop] {
            let (code, words) = outcome(action, PERSON_ONLY).unwrap_err();
            assert_eq!(code, ErrorCode::CohorteRefused);
            assert!(words.starts_with("CP0 — validate \"Reset password\""));
            assert!(words.contains("terminal:\n  cohorte ticket move"));
        }
        assert_eq!(
            outcome(Pause, NOT_RUNNING).unwrap_err().0,
            ErrorCode::CohorteRefused
        );
        let hostile = serde_json::json!({
            "schema": "cohorte.error/1",
            "error": {"message": format!("a\u{1b}\u{202e}{}", "x".repeat(2_000))},
        });
        let (_, words) = outcome(Stop, &hostile.to_string()).unwrap_err();
        assert!(words.starts_with("ax"));
        assert_eq!(words.chars().count(), 1_000);
    }

    #[test]
    fn anything_else_is_not_confirmed() {
        for (action, out) in [
            (Take, ""),
            (Take, "error: nope"),
            (Take, REQUESTED),
            (Take, r#"{"schema":"cohorte.detached/2","detached":{}}"#),
            (Take, r#"{"schema":"cohorte.detached/1"}"#),
            (Pause, DETACHED),
            (Pause, WITHDRAWN),
            (Stop, WITHDRAWN),
            (Resume, REQUESTED),
            (Resume, CANCELLED),
            (Stop, r#"{"schema":"cohorte.error/1","error":{}}"#),
        ] {
            assert_eq!(
                outcome(action, out),
                not_done(UNCONFIRMED),
                "{action:?} {out}"
            );
        }
    }

    #[test]
    fn an_action_reads_from_the_contract_words() {
        let read = |word: &str| serde_json::from_value::<CohorteAction>(word.into()).ok();
        assert_eq!(
            ["take", "pause", "resume", "stop", "merge"].map(read),
            [Some(Take), Some(Pause), Some(Resume), Some(Stop), None]
        );
    }

    mod processes {
        use super::*;
        use crate::cohorte::testutil::*;
        use crate::cohorte::{GroupKey, Member};
        use std::collections::BTreeMap;
        use std::time::Instant;

        const PENDING: &str = include_str!("fixtures/v1.0.1/status-pause-pending.json");
        const RUNNING: &str = include_str!("fixtures/v1.0.1/status-no-control.json");
        const CP2: &str = include_str!("fixtures/v1.0.1/status-cp2-answer-at-terminal.json");

        /// The stand-in's usual `act`. Its reads print `read.json`.
        const PRINT: &str = "cat answer.json";

        struct Rig {
            _feed: FakeCohorte,
            cli: FakeCohorte,
            hub: Arc<Hub>,
            acting: Acting,
        }

        impl Drop for Rig {
            fn drop(&mut self) {
                self.hub.stop_all();
            }
        }

        /// A hub that knows ticket `t-1` of project `a`, taken as `feat-1` or still in the
        /// backlog, read with `folder`'s account.
        fn rig_in(folder: Option<&str>, taken: bool, act: &str) -> Rig {
            let feed = FakeCohorte::new("act-feed", SERVE);
            let project = serde_json::json!({"root": "/w/a"});
            let features = if taken {
                serde_json::json!([{"project": project, "id": "feat-1", "ticketId": "t-1"}])
            } else {
                serde_json::json!([])
            };
            let hello = serde_json::json!({
                "schema": "cohorte.watch-event/1",
                "type": "hello",
                "tickets": [{"project": project, "id": "t-1", "status": "backlog"}],
                "features": features,
            });
            feed.set_hello(&hello.to_string());
            let cli = FakeCohorte::new(
                "act-cli",
                &format!(
                    "case \"$*\" in\n\
                     *--status*|\"ticket show\"*) printf %s \"${{COHORTE_RUN_ID-unset}}\" > read_run_id\n\
                     cat read.json ;;\n\
                     *) echo \"$*\" >> acted\n{act} ;;\n\
                     esac"
                ),
            );
            let launch = feed.launch();
            let hub = Hub::new(
                Box::new(move |_| launch.clone()),
                Box::new(|_| {}),
                patient_timing(),
            );
            let member = Member::new("a", "a", "/w/a");
            hub.apply(
                BTreeMap::from([(GroupKey::new(folder, None), vec![member])]),
                Vec::new(),
            );
            eventually(|| hub.locate("a", "t-1").is_some());
            Rig {
                _feed: feed,
                cli,
                hub,
                acting: Acting::default(),
            }
        }

        fn rig(read: &str, answer: &str, act: &str) -> Rig {
            let rig = rig_in(None, true, act);
            rig.cli.write("read.json", read);
            rig.cli.write("answer.json", answer);
            rig
        }

        fn limits(answer: Duration) -> Limits {
            Limits { answer, ..LIMITS }
        }

        impl Rig {
            fn act_within(
                &self,
                action: CohorteAction,
                limits: Limits,
            ) -> Result<(), (ErrorCode, String)> {
                let commands = self.cli.commands();
                act_with(
                    &self.hub,
                    &self.acting,
                    ("a", "t-1"),
                    action,
                    &commands,
                    limits,
                )
                .map_err(|e| (e.code, e.message))
            }

            fn act(&self, action: CohorteAction) -> Result<(), (ErrorCode, String)> {
                self.act_within(action, limits(WAIT))
            }

            /// The argv of every action run, one per line.
            fn acted(&self) -> Vec<String> {
                self.cli.read("acted").lines().map(String::from).collect()
            }
        }

        #[test]
        fn each_allowed_action_runs_its_command_after_a_read() {
            for (action, read, answer, flag) in [
                (Pause, RUNNING, REQUESTED, "--pause"),
                (Stop, RUNNING, CANCELLED, "--cancel"),
                (Resume, PENDING, WITHDRAWN, "--resume"),
            ] {
                let rig = rig(read, answer, PRINT);
                assert_eq!(rig.act(action), Ok(()), "{action:?}");
                assert_eq!(
                    rig.acted(),
                    [format!(
                        "autopilot feat-1 {flag} --json --no-interactive --project /w/a"
                    )]
                );
                assert_eq!(rig.cli.runs(), 2);
            }
        }

        #[test]
        fn a_backlog_ticket_is_taken() {
            let rig = rig_in(None, false, PRINT);
            rig.cli.write(
                "read.json",
                r#"{"schema":"cohorte.ticket-show/1","ticket":{"id":"t-1","status":"backlog"}}"#,
            );
            rig.cli.write("answer.json", DETACHED);
            assert_eq!(rig.act(Take), Ok(()));
            assert_eq!(
                rig.acted(),
                ["take t-1 --detach --json --no-interactive --project /w/a"]
            );
        }

        #[test]
        fn a_stop_that_worked_may_exit_2() {
            let rig = rig(RUNNING, CANCELLED, "cat answer.json; exit 2");
            assert_eq!(rig.act(Stop), Ok(()));
        }

        #[test]
        fn an_action_the_fresh_read_does_not_offer_runs_nothing() {
            // The pause landed, or was never asked: *Keep going* must not continue the ticket.
            for read in [CP2, RUNNING] {
                let rig = rig(read, WITHDRAWN, PRINT);
                assert_eq!(rig.act(Resume), not_done(MOVED_ON));
                assert_eq!((rig.acted().len(), rig.cli.runs()), (0, 1));
            }
            let rig = rig(PENDING, REQUESTED, PRINT);
            for action in [Take, Pause] {
                assert_eq!(rig.act(action), not_done(MOVED_ON));
            }
            assert!(rig.acted().is_empty());
        }

        #[test]
        fn a_bad_or_unknown_id_runs_nothing() {
            let rig = rig(RUNNING, REQUESTED, PRINT);
            let commands = rig.cli.commands();
            for (project, id) in [("a", "--help"), ("a", "t-2"), ("b", "t-1")] {
                let error = act_with(
                    &rig.hub,
                    &rig.acting,
                    (project, id),
                    Pause,
                    &commands,
                    limits(WAIT),
                )
                .unwrap_err();
                assert_eq!(error.code, ErrorCode::InvalidInput, "{project} {id}");
            }
            assert_eq!(rig.cli.runs(), 0);
        }

        #[test]
        fn a_read_that_fails_asks_nothing() {
            let rig = rig("not json", REQUESTED, PRINT);
            assert_eq!(
                rig.act(Pause),
                Err((ErrorCode::CohorteReadFailed, UNREAD.into()))
            );
            assert!(rig.acted().is_empty());
        }

        #[test]
        fn the_action_has_the_projects_account_and_keeps_the_run_id() {
            let rig = rig_in(Some("/cfg"), true, PRINT);
            rig.cli.write("read.json", RUNNING);
            rig.cli.write("answer.json", REQUESTED);
            assert_eq!(rig.act(Pause), Ok(()));
            assert_eq!(rig.cli.read("config_dir"), "/cfg");
            assert_eq!(rig.cli.read("run_id"), "inherited");
            assert_eq!(rig.cli.read("read_run_id"), "unset");
        }

        #[test]
        fn a_second_action_on_a_busy_ticket_runs_nothing() {
            let rig = rig(
                RUNNING,
                REQUESTED,
                "while [ ! -f go ]; do sleep 0.02; done; cat answer.json",
            );
            std::thread::scope(|scope| {
                let first = scope.spawn(|| rig.act(Pause));
                eventually(|| rig.acted().len() == 1);
                assert_eq!(rig.act(Stop), not_done(BUSY));
                rig.cli.touch("go");
                assert_eq!(first.join().unwrap(), Ok(()));
            });
            assert_eq!(rig.acted().len(), 1);
            // Freed as soon as it answered.
            assert_eq!(rig.act(Pause), Ok(()));
        }

        #[test]
        fn a_command_that_does_not_start_says_so_and_frees_the_ticket() {
            let rig = rig(RUNNING, REQUESTED, PRINT);
            let cli = rig.cli.commands();
            let commands = |kind, key: &GroupKey, args: &[String]| match kind {
                Kind::Read => cli(kind, key, args),
                Kind::Action => crate::process_util::spawn("francois-no-such-cohorte-1a2b"),
            };
            let error = act_with(
                &rig.hub,
                &rig.acting,
                ("a", "t-1"),
                Pause,
                &commands,
                limits(WAIT),
            )
            .unwrap_err();
            assert_eq!(
                (error.code, error.message.as_str()),
                (ErrorCode::CohorteActionFailed, NOT_STARTED)
            );
            assert_eq!(rig.act(Pause), Ok(()));
        }

        #[test]
        fn output_past_the_cap_is_drained_and_not_confirmed() {
            let rig = rig(RUNNING, REQUESTED, "head -c 3000000 /dev/zero");
            assert_eq!(rig.act(Pause), not_done(UNCONFIRMED));
        }

        #[test]
        fn what_the_command_leaves_behind_is_answered_at_once_and_stays_alive() {
            let rig = rig(
                RUNNING,
                REQUESTED,
                "sleep 60 & record_child $!; cat answer.json",
            );
            let started = Instant::now();
            // The child holds the pipe: waiting for its end would take as long as the child.
            assert_eq!(rig.act(Pause), Ok(()));
            assert!(started.elapsed() < Duration::from_secs(45));
            let left = rig.cli.recorded();
            assert_eq!(left.len(), 1);
            rig.hub.stop_all();
            std::thread::sleep(QUIET);
            assert!(left[0].alive(), "{left:?}");
            left[0].kill();
        }

        #[test]
        fn the_time_limit_answers_and_kills_nothing() {
            let rig = rig(RUNNING, REQUESTED, "sleep 60 & record_child $!; wait");
            let short = limits(Duration::from_millis(500));
            assert_eq!(rig.act_within(Pause, short), not_done(UNCONFIRMED));
            eventually(|| !rig.cli.read("pids").is_empty());
            let running = rig.cli.recorded();
            rig.hub.stop_all();
            std::thread::sleep(QUIET);
            assert!(running[0].alive(), "{running:?}");
            // Still its turn until it ends, when it is reaped.
            assert!(rig.acting.claim("a", "t-1").is_none());
            running[0].kill();
            eventually(|| rig.acting.claim("a", "t-1").is_some());
        }
    }
}
