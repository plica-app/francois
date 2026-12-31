//! Tests of [`super::confirm`]: a stand-in for `cohorte` in a real PTY. It asks stand-in questions,
//! or prints a captured prompt where the real table is under test.

use super::act::{self, Acting, CohorteAction};
use super::command::{carrying_words, words_command_from};
use super::confirm::{end, start, CohorteDecisionStep, Decision, Env, Rules, RULES};
use super::decide::CohorteDecision;
use super::prompt::Prompt;
use super::testutil::*;
use super::{GroupKey, Hub, Located, Member};
use crate::ipc::{AppError, ErrorCode};
use crate::shell::Program;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use CohorteDecision as D;

const CP1: &str = include_str!("fixtures/v1.0.1/status-cp1.json");

const MOVED_ON: &str = "The ticket has moved on. Nothing was done.";
const BUSY: &str = "Another action is running on this ticket.";
const UNCONFIRMED: &str = "Cohorte did not confirm. The ticket shows what it reports.";
const ELSEWHERE: &str = "Another process is driving this ticket. Your answer was not sent.";
const EXPIRED: &str = "This confirmation has expired. Nothing was done.";

/// Stand-ins, not Cohorte's words.
const ROWS: &[Prompt] = &[
    Prompt {
        decision: D::Validate,
        template: "Validate it? [yes/no] ",
    },
    Prompt {
        decision: D::Approve,
        template: "Approve it? [yes/no] ",
    },
    Prompt {
        decision: D::Reframe,
        template: "Reframe it? [yes/no] ",
    },
    Prompt {
        decision: D::Defer,
        template: "Defer it? [yes/no] ",
    },
    Prompt {
        decision: D::Reject,
        template: "Reject it? [yes/no] ",
    },
    Prompt {
        decision: D::Ship,
        template: "Ship it? [yes/no] ",
    },
    Prompt {
        decision: D::Merge,
        template: "Merge it? [yes/no] ",
    },
    Prompt {
        decision: D::Abandon,
        template: "Abandon it? [yes/no] ",
    },
    Prompt {
        decision: D::TakeOver,
        template: "Take it over? [yes/no] ",
    },
];

fn rules() -> Rules {
    Rules {
        table: ROWS,
        quiet: Duration::from_millis(100),
        silence: Duration::from_secs(20),
        answer: Duration::from_secs(30),
        hold: Duration::from_secs(60),
        grace: Duration::from_millis(500),
    }
}

/// Asks `question`, records every byte typed into it, then ends with `exit`.
/// On Windows the last `cat` can end on "Resource temporarily unavailable": silenced, or it would
/// read as the program's own words.
fn asking(question: &str, exit: &str) -> String {
    format!(
        "record $$\nprintf '3 files\\n{question} [yes/no] '\n\
         IFS= read -r line\nprintf '%s\\n' \"$line\" >> typed\n\
         stty -icanon min 0 time 3\ncat >> typed 2>/dev/null\n{exit}"
    )
}

fn cp(phase: &str) -> Value {
    let mut value: Value = serde_json::from_str(CP1).unwrap();
    value["feature"]["phase"] = json!(phase);
    value["feature"]["checkpoint"]["kind"] = json!(phase);
    value
}

/// A read that allows `decision`.
fn read_for(decision: CohorteDecision) -> Value {
    match decision {
        D::Validate | D::Reject => {
            json!({"schema": "cohorte.ticket-show/1", "ticket": {"id": "t-1", "status": "validate"}})
        }
        D::Ship => cp("cp3"),
        D::Merge => cp("pr"),
        D::Reframe => cp("cp2"),
        D::Defer => {
            let mut value = cp("cp2");
            value["feature"]["checkpoint"]["cause"] = json!("not-converging");
            value
        }
        D::TakeOver => {
            let mut value = cp("build");
            value["waiting"] = json!([{"kind": "lost"}]);
            value
        }
        _ => cp("cp1"),
    }
}

fn since(read: &Value) -> Option<u64> {
    let detail = super::detail::read_detail(read, "a", "t-1", false);
    detail.ask.and_then(|ask| ask.since)
}

struct Rig {
    _feed: FakeCohorte,
    reads: FakeCohorte,
    run: FakeCohorte,
    hub: Arc<Hub>,
    acting: Acting,
    read: Value,
    rules: Rules,
    /// What the launcher was told of each program: whether it carries words.
    carried: Mutex<Vec<bool>>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.hub.stop_all();
    }
}

/// A hub that knows ticket `t-1` (taken as `feat-1`), a stand-in that reads it, and one that takes
/// the decision with `body`.
fn rig(read: Value, body: &str) -> Rig {
    let feed = FakeCohorte::new("confirm-feed", SERVE);
    let project = json!({"root": "/w/a"});
    // A ticket to validate was never taken: it has no feature.
    let (status, features) = if read["ticket"]["status"] == "validate" {
        ("validate", json!([]))
    } else {
        let feature = json!({"project": project, "id": "feat-1", "ticketId": "t-1"});
        ("framing", json!([feature]))
    };
    let hello = json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [{"project": project, "id": "t-1", "status": status}],
        "features": features,
    });
    feed.set_hello(&hello.to_string());
    let reads = FakeCohorte::new("confirm-reads", "cat read.json");
    reads.write("read.json", &read.to_string());
    let launch = feed.launch();
    let hub = Hub::new(
        Box::new(move |_| launch.clone()),
        Box::new(|_| {}),
        patient_timing(),
    );
    let member = Member::new("a", "a", "/w/a");
    hub.apply(
        BTreeMap::from([(GroupKey::new(None, None), vec![member])]),
        Vec::new(),
    );
    eventually(|| hub.locate("a", "t-1").is_some());
    Rig {
        _feed: feed,
        reads,
        run: FakeCohorte::new("confirm-run", body),
        hub,
        acting: Acting::default(),
        read,
        rules: rules(),
        carried: Mutex::default(),
    }
}

type Outcome<T> = Result<T, (ErrorCode, String)>;

fn plain<T>(result: Result<T, AppError>) -> Outcome<T> {
    result.map_err(|e| (e.code, e.message))
}

fn not_done<T>(message: &str) -> Outcome<T> {
    Err((ErrorCode::CohorteActionFailed, message.into()))
}

impl Rig {
    fn with<T>(&self, work: impl FnOnce(&Env) -> T) -> T {
        let commands = self.reads.commands();
        let script = self.run.path("script");
        let dir = self.run.path("");
        let launch = |_: &Located, args: &[String], words: bool| {
            self.carried.lock().unwrap().push(words);
            let mut argv = vec![script.clone()];
            argv.extend_from_slice(args);
            Ok(Program {
                exe: sh().to_string_lossy().into_owned(),
                args: argv,
                name: "cohorte".into(),
                spawn_cwd: Some(dir.clone()),
                cwd: dir.clone(),
                env: vec![("COHORTE_RUN_ID".into(), Some("inherited".into()))],
            })
        };
        work(&Env {
            hub: &self.hub,
            acting: &self.acting,
            commands: &commands,
            launch: &launch,
            rules: self.rules,
        })
    }

    fn start(
        &self,
        decision: CohorteDecision,
        words: Option<&str>,
    ) -> Outcome<CohorteDecisionStep> {
        self.start_asked(decision, words, since(&self.read))
    }

    fn start_asked(
        &self,
        decision: CohorteDecision,
        words: Option<&str>,
        asked_at: Option<u64>,
    ) -> Outcome<CohorteDecisionStep> {
        let request = Decision {
            project_id: "a",
            id: "t-1",
            decision,
            words,
            asked_at,
        };
        plain(self.with(|env| start(env, &request)))
    }

    fn end(&self, token: &str, confirm: bool) -> Outcome<Option<CohorteDecisionStep>> {
        plain(self.with(|env| end(env, token, confirm)))
    }

    /// Starts a decision that waits for a yes.
    fn open(&self, decision: CohorteDecision) -> String {
        match self.start(decision, None) {
            Ok(CohorteDecisionStep::Confirm { token, .. }) => token,
            other => panic!("expected a confirmation, got {other:?}"),
        }
    }

    fn typed(&self) -> String {
        self.run.read("typed")
    }

    fn free(&self) -> bool {
        self.acting.claim("a", "t-1").is_some()
    }

    /// Hung up: the process is gone, nothing was typed and the turn is free.
    fn assert_closed_unanswered(&self) {
        for process in self.run.recorded() {
            process.wait_until_dead();
        }
        assert_eq!(self.typed(), "");
        assert!(self.free());
    }

    fn args(&self) -> String {
        self.run.read("args").trim().to_string()
    }
}

#[test]
fn the_steps_serialize_to_the_contract_shape() {
    let shape = |step| serde_json::to_value(step).unwrap();
    assert_eq!(shape(CohorteDecisionStep::Taken), json!({"kind": "taken"}));
    assert_eq!(
        shape(CohorteDecisionStep::Confirm {
            token: "t".into(),
            asks: "a".into()
        }),
        json!({"kind": "confirm", "token": "t", "asks": "a"})
    );
    assert_eq!(
        shape(CohorteDecisionStep::Unexpected {
            says: "s".into(),
            confirmed: true
        }),
        json!({"kind": "unexpected", "says": "s", "confirmed": true})
    );
    let read = |word: &str| serde_json::from_value::<CohorteDecision>(word.into()).ok();
    assert_eq!(read("approve"), Some(D::Approve));
    assert_eq!(read("takeOver"), Some(D::TakeOver));
}

#[test]
fn the_times_are_the_specs() {
    assert_eq!(RULES.quiet, Duration::from_millis(300));
    assert_eq!(RULES.silence, Duration::from_secs(10));
    assert_eq!(RULES.answer, Duration::from_secs(60));
    assert_eq!(RULES.hold, Duration::from_secs(300));
    // As long as a Cohorte terminal is given (`shell/group.rs`).
    assert_eq!(RULES.grace, Duration::from_secs(10));
}

#[test]
fn only_a_program_with_words_is_asked_to_carry_them() {
    for (decision, words) in [
        (D::Reframe, Some("smaller")),
        (D::Defer, Some("later")),
        (D::Defer, None),
        (D::Validate, None),
        (D::Approve, None),
        (D::Reject, None),
        (D::Ship, None),
        (D::Merge, None),
        (D::Abandon, None),
        (D::TakeOver, None),
    ] {
        let rig = rig(read_for(decision), "exit 0");
        assert_eq!(rig.start(decision, words), Ok(CohorteDecisionStep::Taken));
        assert_eq!(
            *rig.carried.lock().unwrap(),
            [words.is_some()],
            "{decision:?} {words:?}"
        );
    }
}

#[test]
fn a_decision_confirmed_by_the_click_is_answered_yes_at_once() {
    for (decision, question, argv) in [
        (D::Validate, "Validate it?", "ticket move t-1 backlog"),
        (
            D::Approve,
            "Approve it?",
            "checkpoint feat-1 approve --detach",
        ),
        (
            D::Reframe,
            "Reframe it?",
            "checkpoint feat-1 reframe --detach",
        ),
        (D::Defer, "Defer it?", "checkpoint feat-1 defer --detach"),
    ] {
        let rig = rig(read_for(decision), &asking(question, "exit 0"));
        let words = (decision == D::Reframe).then_some("smaller");
        assert_eq!(
            rig.start(decision, words),
            Ok(CohorteDecisionStep::Taken),
            "{decision:?}"
        );
        assert_eq!(rig.typed(), "yes\n", "{decision:?}");
        let note = words.map_or(String::new(), |words| format!(" --note={words}"));
        assert_eq!(rig.args(), format!("{argv}{note}"));
        assert!(rig.free());
    }
}

#[test]
fn the_others_write_nothing_until_the_second_click() {
    for (decision, question, argv) in [
        (D::Reject, "Reject it?", "ticket move t-1 rejected"),
        (D::Ship, "Ship it?", "checkpoint feat-1 approve --detach"),
        (D::Merge, "Merge it?", "merge feat-1 --detach"),
        (D::Abandon, "Abandon it?", "checkpoint feat-1 abandon"),
        (D::TakeOver, "Take it over?", "take-over feat-1"),
    ] {
        let rig = rig(read_for(decision), &asking(question, "exit 0"));
        let step = rig.start(decision, None).unwrap();
        let CohorteDecisionStep::Confirm { token, asks } = step else {
            panic!("{decision:?}: {step:?}");
        };
        assert_eq!(asks, format!("3 files\n{question} [yes/no]"));
        std::thread::sleep(QUIET);
        assert_eq!(rig.typed(), "", "{decision:?}");
        assert!(!rig.free(), "the turn is held while it is open");
        assert_eq!(rig.end(&token, true), Ok(Some(CohorteDecisionStep::Taken)));
        assert_eq!(rig.typed(), "yes\n", "{decision:?}");
        assert_eq!(rig.args(), argv);
        assert!(rig.free());
        // Valid once.
        assert_eq!(rig.end(&token, true), not_done(EXPIRED));
        assert_eq!(rig.run.runs(), 1);
    }
}

#[test]
fn two_confirmations_at_once_write_one_yes() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let token = rig.open(D::Ship);
    let (rig_ref, token) = (&rig, token.as_str());
    let (first, second) = std::thread::scope(|scope| {
        let commands = [(); 2].map(|_| {
            let script = rig_ref.reads.path("script");
            let hub = &rig_ref.hub;
            let acting = &rig_ref.acting;
            scope.spawn(move || {
                let commands = |kind, key: &GroupKey, args: &[String]| {
                    let native = crate::process_util::spawn(sh()).arg(&script);
                    super::command::command_with(kind, key, args, native)
                };
                let env = Env {
                    hub,
                    acting,
                    commands: &commands,
                    launch: &|_, _, _| unreachable!("nothing is started again"),
                    rules: rules(),
                };
                plain(end(&env, token, true))
            })
        });
        let [a, b] = commands.map(|handle| handle.join().unwrap());
        (a, b)
    });
    let taken = Ok(Some(CohorteDecisionStep::Taken));
    let expired = not_done(EXPIRED);
    assert!(
        (first == taken && second == expired) || (second == taken && first == expired),
        "{first:?} {second:?}"
    );
    assert_eq!(rig.typed(), "yes\n");
}

#[test]
fn cancel_writes_nothing_and_an_unknown_token_cancels_too() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let token = rig.open(D::Ship);
    assert_eq!(rig.end(&token, false), Ok(None));
    rig.assert_closed_unanswered();
    assert_eq!(rig.end(&token, false), Ok(None));
    assert_eq!(rig.end("nothing", false), Ok(None));
    assert_eq!(rig.end(&token, true), not_done(EXPIRED));
}

#[test]
fn an_open_confirmation_expires_unanswered() {
    let mut rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    rig.rules.hold = Duration::from_millis(200);
    let token = rig.open(D::Ship);
    eventually(|| rig.free());
    rig.assert_closed_unanswered();
    assert_eq!(rig.end(&token, true), not_done(EXPIRED));
}

#[test]
fn another_action_on_the_ticket_closes_it_and_goes_on() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let token = rig.open(D::Ship);
    let commands = rig.reads.commands();
    let asked = act::act_with(
        &rig.hub,
        &rig.acting,
        ("a", "t-1"),
        CohorteAction::Resume,
        &commands,
        act::LIMITS,
    );
    // Not offered by this read: it went as far as reading, past the turn.
    assert_eq!(plain(asked), not_done(MOVED_ON));
    rig.assert_closed_unanswered();
    assert_eq!(rig.end(&token, true), not_done(EXPIRED));
}

#[test]
fn another_start_closes_the_one_that_was_open() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let first = rig.open(D::Ship);
    let second = rig.open(D::Ship);
    assert_ne!(first, second);
    assert_eq!(rig.end(&first, true), not_done(EXPIRED));
    assert_eq!(rig.typed(), "");
    assert_eq!(rig.end(&second, true), Ok(Some(CohorteDecisionStep::Taken)));
}

#[test]
fn quitting_hangs_it_up_unanswered() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    rig.open(D::Ship);
    rig.hub.stop_all();
    rig.assert_closed_unanswered();
}

#[test]
fn a_ticket_that_changed_between_the_two_clicks_gets_no_yes() {
    let mut moved = read_for(D::Ship);
    moved["feature"]["checkpoint"]["openedAt"] = json!("2026-12-15T10:00:00Z");
    for now in [moved.to_string(), read_for(D::Merge).to_string()] {
        let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
        let token = rig.open(D::Ship);
        rig.reads.write("read.json", &now);
        assert_eq!(rig.end(&token, true), not_done(MOVED_ON));
        rig.assert_closed_unanswered();
    }
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let token = rig.open(D::Ship);
    rig.reads.write("read.json", "nope");
    let (code, _) = rig.end(&token, true).unwrap_err();
    assert_eq!(code, ErrorCode::CohorteReadFailed);
    rig.assert_closed_unanswered();
}

#[test]
fn a_start_the_fresh_read_does_not_allow_runs_nothing() {
    let rig = rig(read_for(D::Ship), &asking("Ship it?", "exit 0"));
    let shown = since(&rig.read);
    assert_eq!(rig.start(D::Merge, None), not_done(MOVED_ON));
    assert_eq!(rig.start_asked(D::Ship, None, None), not_done(MOVED_ON));
    let earlier = shown.map(|at| at - 1);
    assert_eq!(rig.start_asked(D::Ship, None, earlier), not_done(MOVED_ON));
    let turn = rig.acting.claim("a", "t-1").unwrap();
    assert_eq!(rig.start(D::Ship, None), not_done(BUSY));
    drop(turn);
    rig.reads.write("read.json", "nope");
    let (code, _) = rig.start(D::Ship, None).unwrap_err();
    assert_eq!(code, ErrorCode::CohorteReadFailed);
    assert_eq!(rig.run.runs(), 0);
    assert!(rig.free());
}

#[test]
fn words_that_do_not_fit_read_and_run_nothing() {
    let rig = rig(read_for(D::Reframe), &asking("Reframe it?", "exit 0"));
    let long = "a".repeat(6_001);
    for (decision, words) in [
        (D::Reframe, None),
        (D::Reframe, Some(" \n ")),
        (D::Reframe, Some(long.as_str())),
        (D::Reframe, Some("secret\u{1b}[2J")),
        (D::Defer, Some("")),
        (D::Ship, Some("secret")),
        (D::Approve, Some("secret")),
        (D::Answer, None),
        (D::Correct, None),
    ] {
        let (code, message) = rig.start(decision, words).unwrap_err();
        assert_eq!(code, ErrorCode::InvalidInput, "{decision:?} {words:?}");
        assert!(!message.contains("secret"), "{message}");
    }
    assert_eq!((rig.reads.runs(), rig.run.runs()), (0, 0));
}

#[test]
fn a_question_that_is_not_the_recognised_one_gets_no_answer() {
    for question in ["Ship this?", "Merge it?"] {
        let mut rig = rig(read_for(D::Ship), &asking(question, "exit 0"));
        rig.rules.silence = Duration::from_secs(3);
        assert_eq!(
            rig.start(D::Ship, None),
            Ok(CohorteDecisionStep::Unexpected {
                says: format!("3 files\n{question} [yes/no]"),
                confirmed: false,
            })
        );
        rig.assert_closed_unanswered();
    }
}

#[test]
fn a_second_question_after_the_yes_gets_no_answer() {
    let body = "record $$\nprintf 'Ship it? [yes/no] '\nIFS= read -r line\n\
                printf '%s\\n' \"$line\" >> typed\nprintf 'Sure? [yes/no] '\n\
                stty -icanon min 1 time 0\ncat >> typed";
    let mut rig = rig(read_for(D::Ship), body);
    rig.rules.silence = Duration::from_secs(3);
    let token = rig.open(D::Ship);
    assert_eq!(
        rig.end(&token, true),
        Ok(Some(CohorteDecisionStep::Unexpected {
            says: "Sure? [yes/no]".into(),
            confirmed: true,
        }))
    );
    for process in rig.run.recorded() {
        process.wait_until_dead();
    }
    assert_eq!(rig.typed(), "yes\n");
    assert!(rig.free());
}

#[test]
fn the_exit_code_says_what_happened() {
    let refused = |words: &str| Err((ErrorCode::CohorteRefused, words.to_string()));
    for (ending, expected) in [
        ("exit 0", Ok(CohorteDecisionStep::Taken)),
        ("exit 2", Ok(CohorteDecisionStep::Taken)),
        ("exit 3", Ok(CohorteDecisionStep::Taken)),
        ("exit 4", not_done(ELSEWHERE)),
        ("echo 'not on a branch'; exit 1", refused("not on a branch")),
        ("exit 1", not_done(UNCONFIRMED)),
    ] {
        // After the yes, and by itself before any prompt.
        let after = rig(read_for(D::Validate), &asking("Validate it?", ending));
        assert_eq!(after.start(D::Validate, None), expected, "{ending}");
        let before = rig(read_for(D::Validate), ending);
        assert_eq!(before.start(D::Validate, None), expected, "{ending}");
        assert!(after.free() && before.free());
    }
}

#[test]
fn a_slow_run_is_not_hung_up() {
    let body = "printf 'Validate it? [yes/no] '\nIFS= read -r line\necho working\n\
                while [ ! -f go ]; do sleep 0.05; done\necho done > done";
    let mut rig = rig(read_for(D::Validate), body);
    // Shorter than the wait, but long enough for a shell to start on a busy Windows machine.
    rig.rules.silence = Duration::from_secs(2);
    rig.rules.answer = Duration::from_secs(4);
    assert_eq!(rig.start(D::Validate, None), not_done(UNCONFIRMED));
    assert!(!rig.free(), "the turn is held while it runs");
    rig.run.touch("go");
    eventually(|| rig.run.read("done") == "done\n");
    eventually(|| rig.free());
}

/// Abandon's `learn` stage can outlast the wait and then ask something.
#[test]
fn a_second_question_after_the_wait_is_closed_unanswered() {
    let body = "record $$\nprintf 'Validate it? [yes/no] '\nIFS= read -r line\n\
                printf '%s\\n' \"$line\" >> typed\necho working\n\
                while [ ! -f go ]; do sleep 0.05; done\nprintf 'Sure? [yes/no] '\n\
                stty -icanon min 1 time 0\ncat >> typed";
    let mut rig = rig(read_for(D::Validate), body);
    rig.rules.silence = Duration::from_secs(1);
    rig.rules.answer = Duration::from_secs(2);
    assert_eq!(rig.start(D::Validate, None), not_done(UNCONFIRMED));
    let processes = rig.run.recorded();
    // Quiet for longer than the silence, with no question: it goes on.
    std::thread::sleep(Duration::from_millis(1500));
    assert!(processes.iter().all(|process| process.alive()));
    assert!(!rig.free());
    rig.run.touch("go");
    eventually(|| rig.free());
    for process in processes {
        process.wait_until_dead();
    }
    assert_eq!(rig.typed(), "yes\n");
}

/// A hang-up can be ignored: the process group is then killed.
#[cfg(unix)]
#[test]
fn a_program_that_ignores_the_hang_up_is_killed_after_the_grace() {
    let body = "trap '' HUP\nrecord $$\nprintf 'Ship it? [yes/no] '\n\
                IFS= read -r line\nprintf '%s\\n' \"$line\" >> typed\nsleep 120";
    let rig = rig(read_for(D::Ship), body);
    let token = rig.open(D::Ship);
    assert_eq!(rig.end(&token, false), Ok(None));
    rig.assert_closed_unanswered();
}

/// Windows' console asks where the cursor is before the program starts. A Unix PTY does not, so the
/// stand-in asks itself.
#[cfg(unix)]
#[test]
fn a_cursor_query_is_answered_and_is_the_only_other_thing_written() {
    let body = "stty -icanon -echo min 1 time 0\nprintf '\\033[6n'\n\
                dd bs=1 count=6 of=reply 2>/dev/null\nstty icanon\n\
                printf 'Validate it? [yes/no] '\nIFS= read -r line\nprintf %s \"$line\" > typed";
    let rig = rig(read_for(D::Validate), body);
    assert_eq!(rig.start(D::Validate, None), Ok(CohorteDecisionStep::Taken));
    assert_eq!(rig.run.read("reply"), "\u{1b}[1;1R");
    assert_eq!(rig.typed(), "yes");
}

#[test]
fn an_inherited_run_id_reaches_the_command() {
    let body = "printf %s \"${COHORTE_RUN_ID-unset}\" > got\nexit 0";
    let rig = rig(read_for(D::Validate), body);
    assert_eq!(rig.start(D::Validate, None), Ok(CohorteDecisionStep::Taken));
    assert_eq!(rig.run.read("got"), "inherited");
}

/// What the production launcher does to a program that carries words, run in a real PTY.
#[test]
fn words_arrive_byte_for_byte_and_never_through_cmd() {
    let words = "  --detach \"quoted\" 'single' %PATH% !x! & | < > ^ ` $(x) é 😀\t\n\
                 second line\r\nthird \\\" and a final \\";
    let note = format!("--note={words}");
    let install = Install::new("");
    let key = GroupKey::new(None, None);
    let shim = Program {
        exe: install.shim().to_string_lossy().into_owned(),
        args: vec!["checkpoint".into(), note.clone()],
        name: "cohorte".into(),
        spawn_cwd: None,
        cwd: String::new(),
        env: vec![("COHORTE_RUN_ID".into(), Some("r1".into()))],
    };
    let program = carrying_words(&key, shim, Some(install.node())).expect("node and its entry");
    assert_eq!(
        program.env,
        [("COHORTE_RUN_ID".to_string(), Some("r1".to_string()))]
    );
    let mut spawned = crate::shell::spawn_program(&program, 1000, 200).unwrap();
    let mut reader = spawned.reader;
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    spawned.child.wait().unwrap();
    assert_eq!(install.argv(), ["checkpoint".to_string(), note]);
    assert!(!install.went_through_cmd());

    // Without node, or its entry, nothing is built.
    let shim = |exe: std::path::PathBuf| Program {
        exe: exe.to_string_lossy().into_owned(),
        args: Vec::new(),
        name: "cohorte".into(),
        spawn_cwd: None,
        cwd: String::new(),
        env: Vec::new(),
    };
    assert!(carrying_words(&key, shim(install.shim()), None).is_none());
    // The same rule as the answers typed in the app.
    assert!(words_command_from(&key, &[], &install.shim(), None).is_none());
    // A distro finds its own.
    let distro = GroupKey::new(None, Some("Ubuntu"));
    assert!(carrying_words(&distro, shim("wsl.exe".into()), None).is_some());
}

// ---------- against the captured prompts ----------

/// A capture, without the end of line of its file.
fn captured(text: &str) -> &str {
    text.trim_end_matches(['\r', '\n'])
}

/// Prints `prompt` as it is, records every byte typed into it, then ends.
fn printing(prompt: &str) -> String {
    format!(
        "record $$\nprintf '%s' '{prompt}'\n\
         IFS= read -r line\nprintf '%s\\n' \"$line\" >> typed\n\
         stty -icanon min 0 time 3\ncat >> typed\nexit 0"
    )
}

fn with_the_captured(read: Value, prompt: &str) -> Rig {
    let mut rig = rig(read, &printing(prompt));
    rig.rules.table = RULES.table;
    rig.rules.silence = Duration::from_secs(5);
    rig
}

fn titled(title: &str) -> Value {
    let mut read = read_for(D::Validate);
    read["ticket"]["title"] = json!(title);
    read
}

#[test]
fn a_captured_prompt_holds_the_title_as_cohorte_writes_it() {
    let capture = captured(include_str!("fixtures/v1.16.0/prompt-validate.txt"));
    // The page shows this title without its marks, and cut: the prompt does not.
    let title = format!("Export the **ledger** {}", "x".repeat(220));
    let prompt = capture.replace("Export the ledger", &title);
    let rig = with_the_captured(titled(&title), &prompt);
    assert_eq!(rig.start(D::Validate, None), Ok(CohorteDecisionStep::Taken));
    assert_eq!(rig.typed(), "yes\n");
}

#[test]
fn a_captured_prompt_of_another_title_gets_no_answer() {
    let capture = captured(include_str!("fixtures/v1.16.0/prompt-validate.txt"));
    let rig = with_the_captured(titled("Export the **ledger**"), capture);
    assert_eq!(
        rig.start(D::Validate, None),
        Ok(CohorteDecisionStep::Unexpected {
            says: capture.trim_end().to_string(),
            confirmed: false,
        })
    );
    rig.assert_closed_unanswered();
}

#[test]
fn a_captured_prompt_printed_as_a_finished_line_gets_no_yes() {
    let capture = captured(include_str!("fixtures/v1.16.0/prompt-validate.txt"));
    for end in ["\n", "\r\n"] {
        let mut rig = with_the_captured(titled("Export the ledger"), &format!("{capture}{end}"));
        rig.rules.silence = Duration::from_secs(3);
        assert_eq!(
            rig.start(D::Validate, None),
            Ok(CohorteDecisionStep::Unexpected {
                says: capture.trim_end().to_string(),
                confirmed: false,
            }),
            "{end:?}"
        );
        rig.assert_closed_unanswered();
    }
}

#[test]
fn a_captured_prompt_holds_the_feature_id_and_is_answered_at_the_second_click() {
    let capture = captured(include_str!("fixtures/v1.16.0/prompt-take-over-held.txt"));
    let prompt = capture.replace("retry-mails", "feat-1");
    let rig = with_the_captured(read_for(D::TakeOver), &prompt);
    let token = rig.open(D::TakeOver);
    assert_eq!(rig.typed(), "");
    assert_eq!(rig.end(&token, true), Ok(Some(CohorteDecisionStep::Taken)));
    assert_eq!(rig.typed(), "yes\n");
}

#[test]
fn a_title_that_changed_between_the_two_clicks_gets_no_yes() {
    let capture = captured(include_str!("fixtures/v1.16.0/prompt-reject.txt"));
    let rig = with_the_captured(titled("Print the agenda"), capture);
    let token = rig.open(D::Reject);
    rig.reads
        .write("read.json", &titled("Print the minutes").to_string());
    assert_eq!(rig.end(&token, true), not_done(MOVED_ON));
    rig.assert_closed_unanswered();
}

/// Cohorte 1.16.0 and 1.17.0 refuse an approval with `--detach` and no note.
#[test]
fn an_approval_cohorte_refuses_shows_its_words() {
    let mut rig = rig(read_for(D::Approve), "echo '--note is required'\nexit 1");
    rig.rules.table = RULES.table;
    assert_eq!(
        rig.start(D::Approve, None),
        Err((ErrorCode::CohorteRefused, "--note is required".into()))
    );
    assert_eq!(rig.args(), "checkpoint feat-1 approve --detach");
    assert!(rig.free());
}

/// Cohorte 1.17.1 takes it, and asks nothing.
#[test]
fn an_approval_that_asks_nothing_is_taken() {
    let mut rig = rig(read_for(D::Approve), "exit 0");
    rig.rules.table = RULES.table;
    assert_eq!(rig.start(D::Approve, None), Ok(CohorteDecisionStep::Taken));
    assert_eq!(rig.args(), "checkpoint feat-1 approve --detach");
    assert!(rig.free());
}

/// FR-10: nothing but the webview's two commands starts or ends a decision.
#[test]
fn no_other_part_of_the_core_reaches_a_decision() {
    fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.iter().any(|f| f.starts_with(src.join("cli"))));
    for file in files {
        // The domain itself, and the registration of its commands.
        if file.starts_with(src.join("cohorte")) || file == src.join("main.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for name in ["start_decision", "end_decision", "Confirms", "confirm::"] {
            assert!(!text.contains(name), "{}: {name}", file.display());
        }
    }
}
