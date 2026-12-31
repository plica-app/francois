use super::*;
use crate::cohorte::command::{words_command_from, wsl_args};
use crate::cohorte::testutil::*;
use crate::cohorte::Member;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

const DETACHED: &str = include_str!("fixtures/v1.12.0/detached-talk.synthetic.json");
const DROPPED: &str = include_str!("fixtures/v1.12.0/talk-dropped.synthetic.json");
const PERSON_ONLY: &str = include_str!("fixtures/v1.0.1/error-person-only.json");
const SINCE: &str = "2026-12-26T08:00:00Z";
/// `SINCE` as epoch ms.
const SHOWN: u64 = 1_798_272_000_000;

fn talk_of(state: &str) -> Value {
    json!({"project": {"root": "/w/a"}, "runId": "r-1", "need": "n", "state": state, "since": SINCE})
}

fn list(talks: Value) -> Value {
    json!({"schema": "cohorte.ticket-list/1", "tickets": [], "talks": talks})
}

/// A hub that knows `talks` of project `a`, a stand-in that reads them, and an install of Cohorte
/// that records what it is sent.
struct Rig {
    _feed: FakeCohorte,
    reads: FakeCohorte,
    install: Install,
    hub: Arc<Hub>,
    acting: Acting,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.hub.stop_all();
    }
}

fn rig_with(talks: Option<Value>) -> Rig {
    let feed = FakeCohorte::new("ask-feed", SERVE);
    let mut hello = json!({"schema": "cohorte.watch-event/1", "type": "hello"});
    if let Some(talks) = talks {
        hello["talks"] = talks;
    }
    feed.set_hello(&hello.to_string());
    let reads = FakeCohorte::new("ask-reads", "cat read.json");
    reads.write("read.json", &list(json!([talk_of("waits")])).to_string());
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
    eventually(|| hub.snapshot().projects[0].read == CohorteProjectRead::Ready);
    Rig {
        _feed: feed,
        reads,
        install: Install::new(DETACHED),
        hub,
        acting: Acting::default(),
    }
}

fn rig() -> Rig {
    rig_with(Some(json!([talk_of("waits")])))
}

type Outcome<T> = Result<T, (ErrorCode, String)>;

fn flat<T>(result: Result<T, AppError>) -> Outcome<T> {
    result.map_err(|e| (e.code, e.message))
}

impl Rig {
    fn run_through<T>(&self, words: Start, act: impl FnOnce(&Run) -> T) -> T {
        let shim = self.install.shim();
        let node = self.install.node();
        let reads = self.reads.commands();
        let action = move |kind, key: &GroupKey, args: &[String]| match kind {
            Kind::Read => reads(kind, key, args),
            // The drop has no words: it runs as any action does, through the same install.
            Kind::Action => words_command_from(key, args, &shim, Some(node.clone())).unwrap(),
        };
        act(&Run {
            commands: &action,
            words,
            limits: act::LIMITS,
        })
    }

    fn run<T>(&self, act: impl FnOnce(&Run) -> T) -> T {
        let shim = self.install.shim();
        let node = self.install.node();
        let words = move |key: &GroupKey, args: &[String]| {
            words_command_from(key, args, &shim, Some(node.clone()))
        };
        self.run_through(&words, act)
    }

    fn start(&self, project: &str, need: &str) -> Outcome<Option<String>> {
        flat(self.run(|run| start_with(&self.hub, &self.acting, project, need, run)))
    }

    fn reply(&self, words: &str, asked_at: Option<u64>) -> Outcome<()> {
        flat(
            self.run(|run| reply_with(&self.hub, &self.acting, ("a", "r-1"), words, asked_at, run)),
        )
    }

    fn drop_talk(&self) -> Outcome<()> {
        flat(self.run(|run| drop_with(&self.hub, &self.acting, ("a", "r-1"), run)))
    }

    fn answers(&self, out: &str) {
        self.install.answers(out);
    }

    fn reads_list(&self, talks: Value) {
        self.reads.write("read.json", &list(talks).to_string());
    }
}

fn refused(code: ErrorCode, message: &str) -> (ErrorCode, String) {
    (code, message.into())
}

fn not_done(message: &str) -> (ErrorCode, String) {
    refused(ErrorCode::CohorteActionFailed, message)
}

#[test]
fn a_start_sends_the_need_and_names_the_conversation() {
    let rig = rig();
    assert_eq!(rig.start("a", "a break"), Ok(Some("2b71f397".into())));
    assert_eq!(
        rig.install.argv(),
        [
            "ticket",
            "ask",
            "--need=a break",
            "--detach",
            "--json",
            "--no-interactive",
            "--project",
            "/w/a"
        ]
    );
    // It checks the last known state: nothing is read first.
    assert_eq!((rig.install.sent(), rig.reads.runs()), (1, 0));
}

#[test]
fn an_id_cohorte_does_not_give_or_that_is_not_one_is_absent() {
    let rig = rig();
    for talk in ["null", r#""--x""#, "7"] {
        rig.answers(&format!(
            r#"{{"schema":"cohorte.detached/1","detached":{{}},"talk":{talk}}}"#
        ));
        assert_eq!(rig.start("a", "n"), Ok(None), "{talk}");
    }
}

#[test]
fn a_reply_reads_first_and_goes_to_the_conversation() {
    let rig = rig();
    for state in ["asks", "waits", "failed", "lost"] {
        rig.reads_list(json!([talk_of(state)]));
        assert_eq!(rig.reply("yes", Some(SHOWN)), Ok(()), "{state}");
        assert_eq!(
            rig.install.argv(),
            [
                "ticket",
                "ask",
                "--to",
                "r-1",
                "--note=yes",
                "--detach",
                "--json",
                "--no-interactive",
                "--project",
                "/w/a"
            ]
        );
    }
    assert_eq!(
        rig.reads.read("args").trim(),
        "ticket list --json --project /w/a"
    );
}

#[test]
fn a_drop_reads_first_and_has_its_argv() {
    let rig = rig();
    rig.answers(DROPPED);
    for state in ["writing", "waits", "pondering"] {
        rig.reads_list(json!([talk_of(state)]));
        assert_eq!(rig.drop_talk(), Ok(()), "{state}");
    }
    assert_eq!(
        rig.install.argv(),
        [
            "ticket",
            "ask",
            "--drop",
            "r-1",
            "--json",
            "--no-interactive",
            "--project",
            "/w/a"
        ]
    );
}

#[test]
fn inside_a_distro_the_same_argv_ends_the_wsl_one() {
    let rig = rig();
    assert_eq!(rig.reply("--need=%PATH% \"x\"", Some(SHOWN)), Ok(()));
    let argv = rig.install.argv();
    let wsl = wsl_args(Kind::Action, "Ubuntu", None, &argv);
    assert!(wsl.ends_with(&argv));
    assert_eq!(wsl[wsl.len() - argv.len() - 1], "cohorte");
}

#[test]
fn the_words_arrive_as_they_are_in_one_argument() {
    let words = "  --detach \"quoted\" 'single' %PATH% !x! & | < > ^ ` $(x) é è 😀\t\n\
                 second line\r\nthird \\\" and a final \\";
    let rig = rig();
    for words in [words, "--detach", "trailing spaces   ", "a\\"] {
        assert!(rig.start("a", words).is_ok());
        let argv = rig.install.argv();
        assert_eq!(argv.len(), 8, "{argv:?}");
        assert_eq!(argv[2], format!("--need={words}"));
        assert_eq!(rig.reply(words, Some(SHOWN)), Ok(()));
        let argv = rig.install.argv();
        assert_eq!(argv.len(), 10, "{argv:?}");
        assert_eq!(argv[4], format!("--note={words}"));
    }
    assert!(
        !rig.install.went_through_cmd(),
        "the words went through cmd.exe"
    );
}

#[test]
fn bad_words_run_nothing() {
    let rig = rig();
    let long = "a".repeat(6_001);
    for words in ["", " \n ", long.as_str(), "secret\u{0}", "secret\rx"] {
        for outcome in [
            rig.start("a", words).map(|_| ()),
            rig.reply(words, Some(SHOWN)),
        ] {
            let (code, message) = outcome.unwrap_err();
            assert_eq!(code, ErrorCode::InvalidInput);
            assert!(!message.contains("secret"), "{message}");
        }
    }
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
}

#[test]
fn an_unknown_project_or_conversation_runs_nothing() {
    let rig = rig();
    assert_eq!(rig.start("zz", "n").unwrap_err().0, ErrorCode::InvalidInput);
    for (project, id) in [("zz", "r-1"), ("a", "r-2"), ("a", "--help")] {
        let outcomes = rig.run(|run| {
            [
                reply_with(&rig.hub, &rig.acting, (project, id), "ok", None, run),
                drop_with(&rig.hub, &rig.acting, (project, id), run),
            ]
        });
        for outcome in outcomes {
            assert_eq!(outcome.unwrap_err().code, ErrorCode::InvalidInput, "{id}");
        }
    }
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
}

#[test]
fn an_old_cohorte_starts_nothing() {
    let rig = rig_with(None);
    assert_eq!(rig.start("a", "n").unwrap_err(), not_done(OLD));
    assert_eq!(rig.reply("ok", Some(SHOWN)).unwrap_err(), not_done(OLD));
    assert_eq!(rig.drop_talk().unwrap_err(), not_done(OLD));
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
}

#[test]
fn a_project_that_cannot_be_chosen_says_why() {
    use CohorteProblem::{NoAnswer, OtherAccount};
    let state = |read, problem, talks| crate::cohorte::CohorteProjectState {
        project_id: "a".into(),
        read,
        revision: 1,
        problem,
        source: 1,
        talks,
        tracker: None,
        sync: None,
        grouped: None,
    };
    use CohorteProjectRead::{Loading, Ready, Unavailable};
    let other = OtherAccount {
        account_id: "work".into(),
        folder: None,
    };
    for (project, expected) in [
        (state(Loading, None, None), Err(not_done(LOADING))),
        (
            state(Unavailable, Some(NoAnswer), None),
            Err(not_done(UNREADABLE)),
        ),
        (
            state(Ready, Some(other), Some(true)),
            Err(not_done(OTHER_ACCOUNT)),
        ),
        (state(Ready, None, Some(false)), Err(not_done(OLD))),
        (state(Ready, None, Some(true)), Ok(())),
    ] {
        assert_eq!(flat(choosable(&project)), expected, "{project:?}");
    }
}

#[test]
fn a_conversation_that_moved_is_not_answered() {
    let rig = rig();
    // Another `since`, or none on screen.
    for asked_at in [Some(SHOWN - 1), None] {
        assert_eq!(rig.reply("ok", asked_at).unwrap_err(), not_done(MOVED_ON));
    }
    // A turn runs, it was filed, it is gone.
    for talks in [
        json!([talk_of("writing")]),
        json!([talk_of("filed")]),
        json!([]),
    ] {
        rig.reads_list(talks);
        assert_eq!(
            rig.reply("ok", Some(SHOWN)).unwrap_err(),
            not_done(MOVED_ON)
        );
    }
    for talks in [json!([talk_of("filed")]), json!([])] {
        rig.reads_list(talks);
        assert_eq!(rig.drop_talk().unwrap_err(), not_done(MOVED_ON));
    }
    assert_eq!(rig.install.sent(), 0);
}

#[test]
fn a_conversation_with_no_date_is_answered_without_one() {
    let mut undated = talk_of("waits");
    undated.as_object_mut().unwrap().remove("since");
    let rig = rig();
    rig.reads_list(json!([undated]));
    assert_eq!(rig.reply("ok", None), Ok(()));
}

#[test]
fn a_read_that_fails_or_says_no_talks_sends_nothing() {
    let rig = rig();
    for read in [
        "not json",
        r#"{"schema":"cohorte.ticket-list/2","talks":[]}"#,
    ] {
        rig.reads.write("read.json", read);
        let unread = refused(ErrorCode::CohorteReadFailed, UNREAD);
        assert_eq!(rig.reply("secret", Some(SHOWN)).unwrap_err(), unread);
        assert_eq!(rig.drop_talk().unwrap_err(), unread);
    }
    rig.reads.write(
        "read.json",
        r#"{"schema":"cohorte.ticket-list/1","tickets":[]}"#,
    );
    assert_eq!(rig.reply("ok", Some(SHOWN)).unwrap_err(), not_done(OLD));
    assert_eq!(rig.install.sent(), 0);
}

#[test]
fn one_send_at_a_time_per_conversation_and_one_start_per_project() {
    let rig = rig();
    let talk = rig.acting.claim("a", "talk:r-1").unwrap();
    assert_eq!(rig.reply("ok", Some(SHOWN)).unwrap_err(), not_done(BUSY));
    assert_eq!(rig.drop_talk().unwrap_err(), not_done(BUSY));
    let starting = rig.acting.claim("a", ":start").unwrap();
    assert_eq!(rig.start("a", "n").unwrap_err(), not_done(BUSY));
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
    drop((talk, starting));
    assert!(rig.start("a", "n").is_ok());
    assert_eq!(rig.reply("ok", Some(SHOWN)), Ok(()));
    assert!(rig.acting.claim("a", ":start").is_some());
}

#[test]
fn anything_else_is_not_confirmed_and_no_error_repeats_the_words() {
    let rig = rig();
    for out in [
        "",
        "secret",
        r#"{"schema":"cohorte.detached/1","detached":null,"exitCode":0}"#,
        r#"{"schema":"cohorte.detached/2","detached":{}}"#,
        r#"{"schema":"cohorte.talk/1","talk":{"dropped":true}}"#,
        r#"{"schema":"cohorte.error/1","error":{}}"#,
    ] {
        rig.answers(out);
        assert_eq!(
            rig.start("a", "secret").unwrap_err(),
            not_done(UNCONFIRMED),
            "{out}"
        );
        assert_eq!(
            rig.reply("secret", Some(SHOWN)).unwrap_err(),
            not_done(UNCONFIRMED),
            "{out}"
        );
    }
    for out in [
        DETACHED,
        r#"{"schema":"cohorte.talk/1","talk":{"dropped":false}}"#,
        r#"{"schema":"cohorte.talk/1"}"#,
    ] {
        rig.answers(out);
        assert_eq!(rig.drop_talk().unwrap_err(), not_done(UNCONFIRMED), "{out}");
    }
}

#[test]
fn a_refusal_carries_cohortes_words() {
    let rig = rig();
    rig.answers(PERSON_ONLY);
    for (code, words) in [
        rig.start("a", "n").unwrap_err(),
        rig.reply("n", Some(SHOWN)).unwrap_err(),
        rig.drop_talk().unwrap_err(),
    ] {
        assert_eq!(code, ErrorCode::CohorteRefused);
        assert!(words.contains("cohorte ticket move"));
    }
}

#[test]
fn words_that_cannot_reach_cohorte_unchanged_are_not_sent() {
    let rig = rig();
    let none: Start = &|_, _| None;
    let outcome = rig.run_through(none, |run| {
        start_with(&rig.hub, &rig.acting, "a", "secret", run)
    });
    assert_eq!(flat(outcome).unwrap_err(), not_done(NOT_UNCHANGED_START));
    let missing: Start = &|_, _| Some(crate::process_util::spawn("francois-no-such-cohorte-1a2b"));
    let outcome = rig.run_through(missing, |run| {
        reply_with(
            &rig.hub,
            &rig.acting,
            ("a", "r-1"),
            "secret",
            Some(SHOWN),
            run,
        )
    });
    assert_eq!(flat(outcome).unwrap_err(), not_done(NOT_STARTED));
}

#[test]
fn a_refused_start_says_to_write_it_and_a_refused_reply_to_answer() {
    let rig = rig();
    let none: Start = &|_, _| None;
    let started = rig.run_through(none, |run| {
        start_with(&rig.hub, &rig.acting, "a", "secret", run)
    });
    assert_eq!(
        flat(started).unwrap_err(),
        not_done(
            "This installation of Cohorte cannot receive your words unchanged. \
             Nothing was sent. Write it in a terminal."
        )
    );
    let replied = rig.run_through(none, |run| {
        reply_with(
            &rig.hub,
            &rig.acting,
            ("a", "r-1"),
            "secret",
            Some(SHOWN),
            run,
        )
    });
    assert_eq!(
        flat(replied).unwrap_err(),
        not_done(
            "This installation of Cohorte cannot receive your words unchanged. \
             Nothing was sent. Answer in a terminal."
        )
    );
}
