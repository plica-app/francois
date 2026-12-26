//! Reply, approve, correct and continue, in the user's own words
//! (specs/approve-a-plan-reply-to-the-lead-and-answer-chec.md). Run by [`super::act`]'s runner;
//! the words are never logged, kept or put in an error.

use super::act::{self, Acting, CohorteAction, Limits, Request};
use super::command;
use super::detail::CohorteTicketDetail;
use super::read::{self, Commands};
use super::{CohorteAsk, GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Declared in the contract's order.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteAnswer {
    Reply,
    Approve,
    Correct,
    Continue,
}

/// In UTF-16 code units, as the contract counts them.
const WORDS_MAX: usize = 6_000;

const ELSEWHERE: &str = "Another process is driving this ticket. Your answer was not sent.";
const NOT_UNCHANGED: &str = "This installation of Cohorte cannot receive your words unchanged. \
                             Nothing was sent. Answer in a terminal.";

/// FR-1: what can be answered from here, and whether only a terminal takes it.
pub(super) fn offered(
    value: &Value,
    kind: CohorteAsk,
    checkpoint: Option<u8>,
) -> (Vec<CohorteAnswer>, bool) {
    use CohorteAnswer::{Approve, Continue, Correct, Reply};
    let stop = &value["feature"]["checkpoint"];
    let terminal = [stop, &value["rest"]]
        .iter()
        .any(|place| place["answerAt"].as_str() == Some("terminal"));
    if terminal && matches!(kind, CohorteAsk::Checkpoint | CohorteAsk::Lead) {
        return (Vec::new(), true);
    }
    let answers = match (kind, checkpoint) {
        (CohorteAsk::Lead, _) => vec![Reply],
        (CohorteAsk::Checkpoint, Some(1)) => vec![Reply, Approve],
        (CohorteAsk::Checkpoint, Some(2)) => match stop["cause"].as_str() {
            Some("security" | "out-of-reach") => vec![Correct],
            _ => vec![Correct, Continue],
        },
        _ => Vec::new(),
    };
    (answers, false)
}

/// Why these words cannot be sent as they are. Never repeats them.
fn words_problem(words: &str) -> Option<&'static str> {
    let hidden = |c: char| c.is_control() && !matches!(c, '\n' | '\t');
    if words.trim().is_empty() {
        Some("The text is empty.")
    } else if words.encode_utf16().count() > WORDS_MAX {
        Some("The text is too long.")
    } else if words.replace("\r\n", "\n").chars().any(hidden) {
        Some("The text holds a hidden control character. Remove it to send.")
    } else {
        None
    }
}

/// How the run that carries the words is built. `None`: they cannot reach Cohorte unchanged.
type Start<'a> = &'a dyn Fn(&GroupKey, &[String]) -> Option<CommandBuilder>;

struct Words<'a> {
    answer: CohorteAnswer,
    words: &'a str,
    asked_at: Option<u64>,
    start: Start<'a>,
}

impl Request for Words<'_> {
    /// FR-2 and FR-3: the answer must still be offered for the ask that was on screen. Always the
    /// ticket's id, never the feature's.
    fn args(&self, detail: &CohorteTicketDetail, id: &str, found: &Located) -> Option<Vec<String>> {
        let ask = detail
            .ask
            .as_ref()
            .filter(|ask| ask.answers.contains(&self.answer) && ask.since == self.asked_at)?;
        let head: &[&str] = match self.answer {
            CohorteAnswer::Reply if ask.kind == CohorteAsk::Lead => &["lead", id],
            CohorteAnswer::Reply | CohorteAnswer::Correct => &["checkpoint", id, "correct"],
            CohorteAnswer::Approve => &["checkpoint", id, "approve"],
            CohorteAnswer::Continue => &["checkpoint", id, "continue"],
        };
        // One argument: words that start with `--` cannot read as a flag.
        let note = format!("--note={}", self.words);
        let root = read::root_argument(found);
        let tail = [
            &note,
            "--detach",
            "--json",
            "--no-interactive",
            "--project",
            &root,
        ];
        Some(head.iter().chain(&tail).map(|a| a.to_string()).collect())
    }

    fn command(
        &self,
        _commands: Commands,
        key: &GroupKey,
        args: &[String],
    ) -> Result<CommandBuilder, AppError> {
        (self.start)(key, args).ok_or_else(|| act::failed(NOT_UNCHANGED))
    }

    /// FR-6: a take's rules, and one more for a ticket another process drives.
    fn answer(&self, out: &[u8]) -> Result<(), AppError> {
        let elsewhere = serde_json::from_slice::<Value>(out).is_ok_and(|value| {
            (act::is_schema(&value, "cohorte.detached/")
                && value.get("detached") == Some(&Value::Null)
                && value["exitCode"].as_i64() == Some(4))
                || (act::is_schema(&value, "cohorte.flow-step/")
                    && value["rest"]["waiting"].as_str() == Some("elsewhere"))
        });
        if elsewhere {
            return Err(act::failed(ELSEWHERE));
        }
        act::answer(CohorteAction::Take, out)
    }
}

/// `francois:cohorte:answer`. Blocks until Cohorte has answered.
pub(super) fn answer(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    answer: CohorteAnswer,
    words: &str,
    asked_at: Option<u64>,
) -> Result<(), AppError> {
    let request = Words {
        answer,
        words,
        asked_at,
        start: &command::words_command,
    };
    send(hub, acting, ticket, request, &command::command, act::LIMITS)
}

/// The words are checked before anything is read or run.
fn send(
    hub: &Hub,
    acting: &Acting,
    ticket: (&str, &str),
    request: Words,
    commands: Commands,
    limits: Limits,
) -> Result<(), AppError> {
    if let Some(why) = words_problem(request.words) {
        return Err(AppError::new(ErrorCode::InvalidInput, why));
    }
    act::act_with(hub, acting, ticket, request, commands, limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cohorte::command::{wsl_args, Kind};
    use crate::cohorte::detail::read_detail;
    use serde_json::json;
    use CohorteAnswer::{Approve, Continue, Correct, Reply};

    const CP1: &str = include_str!("fixtures/v1.0.1/status-cp1.json");
    const CP2: &str = include_str!("fixtures/v1.0.1/status-cp2-answer-at-terminal.json");
    const FRAMING: &str = include_str!("fixtures/v1.0.1/status-framing.json");
    const QUESTION: &str = include_str!("fixtures/v1.0.1/status-question.synthetic.json");
    const LOST: &str = include_str!("fixtures/v1.9.0/status-lost.synthetic.json");
    const LEAD: &str = include_str!("fixtures/v1.10.0/status-lead.synthetic.json");
    const DETACHED: &str = include_str!("fixtures/v1.0.1/take-detached.json");
    const PERSON_ONLY: &str = include_str!("fixtures/v1.0.1/error-person-only.json");

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn ask(answer: &Value) -> crate::cohorte::CohorteTicketAsk {
        read_detail(answer, "p1", "export-csv", false)
            .ask
            .expect("an ask")
    }

    /// Checkpoint 2 with an answer taken from here.
    fn cp2() -> Value {
        let mut cp2 = value(CP2);
        cp2["rest"]["answerAt"] = Value::Null;
        cp2["feature"]["checkpoint"]["answerAt"] = Value::Null;
        cp2
    }

    fn waiting_lead() -> Value {
        let mut framing = value(FRAMING);
        framing["feature"]["driver"] = Value::Null;
        framing
    }

    #[test]
    fn checkpoint_1_takes_a_reply_or_an_approval_and_a_waiting_lead_a_reply() {
        let cp1 = ask(&value(CP1));
        assert_eq!(
            (cp1.answers, cp1.terminal_only),
            (vec![Reply, Approve], false)
        );
        assert_eq!(cp1.lead, None);
        let lead = ask(&waiting_lead());
        assert_eq!((lead.answers, lead.terminal_only), (vec![Reply], false));
        assert_eq!(lead.lead, None);
    }

    #[test]
    fn continue_is_not_offered_after_a_security_or_out_of_reach_stop() {
        let mut answer = cp2();
        assert_eq!(ask(&answer).answers, [Correct, Continue]);
        for (cause, answers) in [
            (json!("security"), vec![Correct]),
            (json!("out-of-reach"), vec![Correct]),
            (json!("not-converging"), vec![Correct, Continue]),
            (json!("a-word-of-later"), vec![Correct, Continue]),
            (json!(7), vec![Correct, Continue]),
            (json!(null), vec![Correct, Continue]),
        ] {
            answer["feature"]["checkpoint"]["cause"] = cause.clone();
            assert_eq!(ask(&answer).answers, answers, "{cause}");
        }
    }

    #[test]
    fn what_only_a_terminal_takes_offers_nothing_and_says_so() {
        // As captured: both places say it.
        let captured = ask(&value(CP2));
        assert_eq!((captured.answers, captured.terminal_only), (vec![], true));
        for mut answer in [cp2(), value(CP1), waiting_lead()] {
            answer["rest"]["answerAt"] = json!("terminal");
            let ask = ask(&answer);
            assert_eq!((ask.answers, ask.terminal_only), (vec![], true));
        }
        let mut answer = cp2();
        answer["feature"]["checkpoint"]["answerAt"] = json!("terminal");
        assert!(ask(&answer).terminal_only);
    }

    #[test]
    fn every_other_ask_offers_nothing() {
        let mut cp3 = cp2();
        cp3["feature"]["checkpoint"]["kind"] = json!("cp3");
        let mut unnumbered = cp2();
        unnumbered["feature"]["checkpoint"]["kind"] = json!("cp9");
        let mut failed = cp2();
        failed["feature"]["phase"] = json!("failed");
        let mut question = value(QUESTION);
        question["rest"]["answerAt"] = json!("terminal");
        let validate = json!({"ticket": {"status": "validate"}});
        for other in [cp3, unnumbered, failed, question, value(LOST), validate] {
            let ask = ask(&other);
            assert_eq!(ask.answers, [], "{:?}", ask.kind);
            assert!(!ask.terminal_only, "{:?}", ask.kind);
            assert_eq!(ask.lead, None);
        }
    }

    #[test]
    fn what_the_lead_asks_is_only_on_a_lead_ask() {
        let lead = ask(&value(LEAD));
        assert_eq!(lead.kind, CohorteAsk::Lead);
        assert_eq!(lead.lead.unwrap().questions.unwrap().len(), 2);
        let mut checkpoint = value(CP1);
        checkpoint["feature"]["questions"] = value(LEAD)["feature"]["questions"].clone();
        checkpoint["rest"]["message"] = json!("a message");
        assert_eq!(ask(&checkpoint).lead, None);
    }

    #[test]
    fn the_ask_serializes_to_the_contract_shape() {
        let json = serde_json::to_value(ask(&value(CP1))).unwrap();
        assert_eq!(json["answers"], json!(["reply", "approve"]));
        assert!(json.get("terminalOnly").is_none() && json.get("lead").is_none());
        let json = serde_json::to_value(ask(&value(CP2))).unwrap();
        assert_eq!(json["answers"], json!([]));
        assert_eq!(json["terminalOnly"], true);
    }

    #[test]
    fn an_answer_reads_from_the_contract_words() {
        let read = |word: &str| serde_json::from_value::<CohorteAnswer>(word.into()).ok();
        assert_eq!(
            ["reply", "approve", "correct", "continue", "reject"].map(read),
            [
                Some(Reply),
                Some(Approve),
                Some(Correct),
                Some(Continue),
                None
            ]
        );
    }

    fn outcome(out: &str) -> Result<(), (ErrorCode, String)> {
        let request = Words {
            answer: Reply,
            words: "w",
            asked_at: None,
            start: &|_, _| None,
        };
        request
            .answer(out.as_bytes())
            .map_err(|e| (e.code, e.message))
    }

    fn not_done(message: &str) -> Result<(), (ErrorCode, String)> {
        Err((ErrorCode::CohorteActionFailed, message.into()))
    }

    const UNCONFIRMED: &str = "Cohorte did not confirm. The ticket shows what it reports.";
    const ENDED_AT_ONCE: &str =
        "Cohorte stopped right after it started. The ticket shows what it reports.";

    #[test]
    fn cohortes_answer_is_read_row_by_row() {
        let ended = |code: &str| {
            format!(r#"{{"schema":"cohorte.detached/1","detached":null{code},"feature":{{}}}}"#)
        };
        for out in [
            DETACHED.to_string(),
            ended(r#","exitCode":0"#),
            ended(r#","exitCode":2"#),
        ] {
            assert_eq!(outcome(&out), Ok(()), "{out}");
        }
        for out in [
            ended(r#","exitCode":4"#),
            r#"{"schema":"cohorte.flow-step/1","rest":{"waiting":"elsewhere"}}"#.into(),
        ] {
            assert_eq!(outcome(&out), not_done(ELSEWHERE), "{out}");
        }
        for code in [r#","exitCode":1"#, r#","exitCode":3"#, ""] {
            assert_eq!(outcome(&ended(code)), not_done(ENDED_AT_ONCE), "{code}");
        }
        for out in [
            "",
            "error: nope",
            r#"{"schema":"cohorte.flow-step/1","rest":{"waiting":"cp1"}}"#,
            r#"{"schema":"cohorte.flow-step/2","rest":{"waiting":"elsewhere"}}"#,
            r#"{"schema":"cohorte.detached/2","detached":null,"exitCode":4}"#,
            r#"{"schema":"cohorte.detached/1"}"#,
        ] {
            assert_eq!(outcome(out), not_done(UNCONFIRMED), "{out}");
        }
        let (code, words) = outcome(PERSON_ONLY).unwrap_err();
        assert_eq!(code, ErrorCode::CohorteRefused);
        assert!(words.contains("cohorte ticket move"));
    }

    mod processes {
        use super::*;
        use crate::cohorte::command::{command, words_command_from};
        use crate::cohorte::testutil::*;
        use crate::cohorte::Member;
        use crate::process_util::resolve_program;
        use std::collections::BTreeMap;
        use std::path::PathBuf;
        use std::sync::Arc;

        /// Writes what it received and prints `answer.json`.
        const CLI_JS: &str = r#"
const fs = require('fs'), path = require('path')
const here = (name) => path.join(__dirname, name)
fs.writeFileSync(here('argv.json'), JSON.stringify(process.argv.slice(2)))
fs.appendFileSync(here('runs'), 'x\n')
process.stdout.write(fs.readFileSync(here('answer.json')))
"#;

        const ENTRY: &str = "node_modules/@plica/cohorte/bin";

        /// A hub that knows ticket `t-1` (taken as `feat-1`), a stand-in that reads it, and an
        /// install of Cohorte laid out as npm does on Windows, whose `.cmd` records that it ran.
        struct Rig {
            _feed: FakeCohorte,
            reads: FakeCohorte,
            install: TempDir,
            node: PathBuf,
            hub: Arc<Hub>,
            acting: Acting,
        }

        impl Drop for Rig {
            fn drop(&mut self) {
                self.hub.stop_all();
            }
        }

        fn rig(read: &Value) -> Rig {
            let feed = FakeCohorte::new("answer-feed", SERVE);
            let project = json!({"root": "/w/a"});
            let hello = json!({
                "schema": "cohorte.watch-event/1",
                "type": "hello",
                "tickets": [{"project": project, "id": "t-1", "status": "framing"}],
                "features": [{"project": project, "id": "feat-1", "ticketId": "t-1"}],
            });
            feed.set_hello(&hello.to_string());
            let reads = FakeCohorte::new("answer-reads", "cat read.json");
            reads.write("read.json", &read.to_string());
            let install = TempDir::new("answer-install");
            install.write(
                "cohorte.cmd",
                "@echo off\r\necho ran> \"%~dp0shim-ran\"\r\n",
            );
            install.write(&format!("{ENTRY}/cli.js"), CLI_JS);
            install.write(&format!("{ENTRY}/answer.json"), DETACHED);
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
                install,
                // Missing, it fails these tests: they are never skipped.
                node: resolve_program("node").expect("these tests need `node` on PATH"),
                hub,
                acting: Acting::default(),
            }
        }

        impl Rig {
            fn send(
                &self,
                answer: CohorteAnswer,
                words: &str,
                asked_at: Option<u64>,
            ) -> Result<(), (ErrorCode, String)> {
                let shim = PathBuf::from(self.install.path("cohorte.cmd"));
                let start = |key: &GroupKey, args: &[String]| {
                    words_command_from(key, args, &shim, Some(self.node.clone()))
                };
                self.send_through(&start, answer, words, asked_at)
            }

            fn send_through(
                &self,
                start: Start,
                answer: CohorteAnswer,
                words: &str,
                asked_at: Option<u64>,
            ) -> Result<(), (ErrorCode, String)> {
                let request = Words {
                    answer,
                    words,
                    asked_at,
                    start,
                };
                let commands = self.reads.commands();
                send(
                    &self.hub,
                    &self.acting,
                    ("a", "t-1"),
                    request,
                    &commands,
                    act::LIMITS,
                )
                .map_err(|e| (e.code, e.message))
            }

            fn file(&self, name: &str) -> String {
                std::fs::read_to_string(self.install.path(&format!("{ENTRY}/{name}")))
                    .unwrap_or_default()
            }

            /// The argv of the last answer sent.
            fn argv(&self) -> Vec<String> {
                serde_json::from_str(&self.file("argv.json")).expect("an answer was sent")
            }

            fn sent(&self) -> usize {
                self.file("runs").lines().count()
            }
        }

        fn since(read: &Value) -> Option<u64> {
            ask(read).since
        }

        #[test]
        fn each_answer_has_its_command_with_the_ticket_id() {
            for (read, answer, head) in [
                (waiting_lead(), Reply, &["lead", "t-1"][..]),
                (value(CP1), Reply, &["checkpoint", "t-1", "correct"]),
                (value(CP1), Approve, &["checkpoint", "t-1", "approve"]),
                (cp2(), Correct, &["checkpoint", "t-1", "correct"]),
                (cp2(), Continue, &["checkpoint", "t-1", "continue"]),
            ] {
                let rig = rig(&read);
                assert_eq!(
                    rig.send(answer, "go on", since(&read)),
                    Ok(()),
                    "{answer:?}"
                );
                let tail = [
                    "--note=go on",
                    "--detach",
                    "--json",
                    "--no-interactive",
                    "--project",
                    "/w/a",
                ];
                let expected = [head, &tail[..]].concat();
                assert_eq!(rig.argv(), expected, "{answer:?}");
                assert_eq!((rig.sent(), rig.reads.runs()), (1, 1));
                // Inside a distro the same argv ends the `wsl.exe` one, the words in one piece.
                let argv = rig.argv();
                let wsl = wsl_args(Kind::Action, "Ubuntu", None, &argv);
                assert!(wsl.ends_with(&argv));
                assert_eq!(wsl[wsl.len() - argv.len() - 1], "cohorte");
            }
        }

        /// FR-4 and FR-5: what the field holds is what Cohorte receives.
        #[test]
        fn the_words_arrive_as_they_are_in_one_argument() {
            let words = "  --detach \"quoted\" 'single' %PATH% !x! & | < > ^ ` $(x) é è 😀\t\n\
                         second line\r\nthird \\\" and a final \\";
            let rig = rig(&value(CP1));
            for words in [words, "--detach", "trailing spaces   ", "a\\"] {
                assert_eq!(rig.send(Approve, words, since(&value(CP1))), Ok(()));
                let argv = rig.argv();
                assert_eq!(argv.len(), 9, "{argv:?}");
                assert_eq!(argv[3], format!("--note={words}"));
            }
            assert!(
                !std::path::Path::new(&rig.install.path("shim-ran")).exists(),
                "the words went through cmd.exe"
            );
        }

        #[test]
        fn a_plan_that_changed_since_it_was_shown_is_not_answered() {
            let read = value(CP1);
            let shown = since(&read).unwrap();
            let rig = rig(&read);
            for asked_at in [Some(shown - 1), None] {
                assert_eq!(rig.send(Approve, "ok", asked_at), not_done(MOVED_ON));
            }
            assert_eq!(rig.sent(), 0);
        }

        const MOVED_ON: &str = "The ticket has moved on. Nothing was done.";

        #[test]
        fn an_answer_the_fresh_read_does_not_offer_runs_nothing() {
            let mut security = cp2();
            security["feature"]["checkpoint"]["cause"] = json!("security");
            for (read, answer) in [
                (security, Continue),
                (value(CP2), Correct),
                (value(CP1), Continue),
                (value(QUESTION), Reply),
                (value(FRAMING), Reply),
            ] {
                let asked_at = read_detail(&read, "a", "t-1", false)
                    .ask
                    .and_then(|ask| ask.since);
                let rig = rig(&read);
                assert_eq!(rig.send(answer, "ok", asked_at), not_done(MOVED_ON));
                assert_eq!((rig.sent(), rig.reads.runs()), (0, 1), "{answer:?}");
            }
        }

        #[test]
        fn words_that_cannot_be_sent_read_and_run_nothing() {
            let rig = rig(&waiting_lead());
            let long = "a".repeat(6_001);
            // 3001 emoji are 6002 UTF-16 units.
            let wide = "😀".repeat(3_001);
            for words in [
                "",
                " \n\t ",
                &long,
                &wide,
                "secret\u{0}",
                "secret\u{1b}[2J",
                "secret\u{7f}",
                "secret\u{9b}",
                "secret\rhidden",
            ] {
                let (code, message) = rig.send(Reply, words, None).unwrap_err();
                assert_eq!(code, ErrorCode::InvalidInput, "{words:?}");
                assert!(!message.contains("secret"), "{message}");
            }
            assert_eq!((rig.sent(), rig.reads.runs()), (0, 0));
            // Exactly at the limit is sent.
            assert_eq!(rig.send(Reply, &"😀".repeat(3_000), None), Ok(()));
            assert_eq!(rig.sent(), 1);
        }

        #[test]
        fn a_busy_ticket_runs_nothing_and_an_answer_frees_its_turn() {
            let rig = rig(&waiting_lead());
            let turn = rig.acting.claim("a", "t-1").unwrap();
            assert_eq!(
                rig.send(Reply, "ok", None),
                not_done("Another action is running on this ticket.")
            );
            assert_eq!((rig.sent(), rig.reads.runs()), (0, 0));
            drop(turn);
            assert_eq!(rig.send(Reply, "ok", None), Ok(()));
            assert!(rig.acting.claim("a", "t-1").is_some());
        }

        #[test]
        fn no_failure_repeats_the_words() {
            let rig = rig(&waiting_lead());
            let none: Start = &|_, _| None;
            assert_eq!(
                rig.send_through(none, Reply, "secret", None),
                not_done(NOT_UNCHANGED)
            );
            let missing: Start =
                &|_, _| Some(crate::process_util::spawn("francois-no-such-cohorte-1a2b"));
            for error in [
                rig.send_through(missing, Reply, "secret", None),
                rig.send(Approve, "secret", None),
                {
                    rig.install.write(&format!("{ENTRY}/answer.json"), "nope");
                    rig.send(Reply, "secret", None)
                },
                {
                    rig.reads.write("read.json", "nope");
                    rig.send(Reply, "secret", None)
                },
            ] {
                let (_, message) = error.unwrap_err();
                assert!(!message.contains("secret"), "{message}");
            }
            assert!(rig.acting.claim("a", "t-1").is_some());
        }

        #[test]
        fn an_answer_keeps_the_projects_account_and_an_inherited_run_id() {
            let key = GroupKey::new(Some("/cfg"), None);
            let built = words_command_from(&key, &[], std::path::Path::new("cohorte"), None)
                .unwrap()
                .env_overrides();
            let action = command(Kind::Action, &key, &[]).env_overrides();
            assert_eq!(built, action);
        }
    }
}
