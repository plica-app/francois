use super::*;
use crate::cohorte::command::words_command_from;
use crate::cohorte::testutil::*;
use crate::cohorte::{CohorteTicketAsk, Member};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

const STATUS: &str = include_str!("fixtures/v1.0.1/status-question.synthetic.json");
const CP1: &str = include_str!("fixtures/v1.0.1/status-cp1.json");
const DETAIL: &str = include_str!("fixtures/v1.16.0/ticket-detail-question.synthetic.json");
const ANSWERED: &str = include_str!("fixtures/v1.16.0/ticket-answer.synthetic.json");
const PERSON_ONLY: &str = include_str!("fixtures/v1.0.1/error-person-only.json");
/// Captured from Cohorte 1.16.0.
const REAL_DETAIL: &str = include_str!("fixtures/v1.16.0/ticket-detail-question.json");
const REAL_ANSWERED: &str = include_str!("fixtures/v1.16.0/ticket-answer.json");

const UNCONFIRMED: &str = "Cohorte did not confirm. The ticket shows what it reports.";
const STORE: &str = "Which store should hold the drafts?";
const SCREENS: &str = "Which screens get it?";

fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn chosen(chosen: &[usize]) -> CohorteQuestionAnswer {
    CohorteQuestionAnswer {
        chosen: chosen.to_vec(),
        words: None,
    }
}

fn words(chosen: &[usize], words: &str) -> CohorteQuestionAnswer {
    CohorteQuestionAnswer {
        chosen: chosen.to_vec(),
        words: Some(words.into()),
    }
}

/// One answer per question of the fixture.
fn both() -> Vec<CohorteQuestionAnswer> {
    vec![chosen(&[0]), chosen(&[2, 1])]
}

fn not_done(message: &str) -> Result<(), (ErrorCode, String)> {
    Err((ErrorCode::CohorteActionFailed, message.into()))
}

#[test]
fn an_answer_reads_from_the_contract_shape() {
    let read = |v: Value| serde_json::from_value::<CohorteQuestionAnswer>(v).ok();
    assert_eq!(read(json!({"chosen": [1]})), Some(chosen(&[1])));
    assert_eq!(
        read(json!({"chosen": [], "words": " a "})),
        Some(words(&[], " a "))
    );
    assert_eq!(read(json!({"words": "a"})), None);
    assert_eq!(read(json!({"chosen": [-1]})), None);
}

#[test]
fn cohortes_answer_is_read_row_by_row() {
    let request = Answering {
        request: "q7",
        answers: &[],
        start: &|_, _| None,
    };
    let outcome = |out: &str| {
        request
            .answer(out.as_bytes())
            .map_err(|e| (e.code, e.message))
    };
    assert_eq!(outcome(ANSWERED), Ok(()));
    for out in [
        "",
        "nope",
        r#"{"schema":"cohorte.ticket-answer/1"}"#,
        r#"{"schema":"cohorte.ticket-answer/1","answered":"q8"}"#,
        r#"{"schema":"cohorte.ticket-answer/1","answered":true}"#,
        r#"{"schema":"cohorte.ticket-answer/2","answered":"q7"}"#,
        r#"{"schema":"cohorte.detached/1","detached":{}}"#,
        r#"{"schema":"cohorte.error/1","error":{}}"#,
    ] {
        assert_eq!(outcome(out), not_done(UNCONFIRMED), "{out}");
    }
    let (code, message) = outcome(PERSON_ONLY).unwrap_err();
    assert_eq!(code, ErrorCode::CohorteRefused);
    assert!(message.contains("cohorte ticket move"));
}

#[test]
fn cohortes_real_answer_is_a_confirmation_of_its_request_only() {
    let outcome = |request| {
        Answering {
            request,
            answers: &[],
            start: &|_, _| None,
        }
        .answer(REAL_ANSWERED.as_bytes())
        .map_err(|e| (e.code, e.message))
    };
    assert_eq!(outcome("one"), Ok(()));
    assert_eq!(outcome("two"), not_done(UNCONFIRMED));
}

#[test]
fn a_real_request_is_shown_and_answered() {
    let rig = rig();
    rig.shows(&value(REAL_DETAIL));
    let request = rig.page(WAIT).request.expect("the request");
    assert!(request.answerable);
    let id = request.id.as_str();

    let mut answered = value(REAL_ANSWERED);
    answered["answered"] = json!(id);
    rig.install.answers(&answered.to_string());
    let answers = [
        chosen(&[0]),
        chosen(&[1]),
        words(&[], "as we said"),
        chosen(&[0]),
    ];
    assert_eq!(rig.send(id, &answers), Ok(()));
    assert_eq!(rig.install.argv()[4], id);
    let published = &value(REAL_DETAIL)["detail"]["questions"][0]["questions"];
    let text = |i: usize| published[i]["question"].as_str().unwrap().to_string();
    assert_eq!(
        rig.sent_answers(),
        json!({
            text(0): "Not confirmed + text (Recommended)",
            text(1): "Treat as gone",
            text(2): "as we said",
            text(3): "Keep it (Recommended)",
        })
    );
}

/// A hub that knows ticket `t-1` (taken as `feat-1`), a stand-in that answers both reads, and an
/// install of Cohorte that records what it is sent.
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

fn rig_with(status: &str, second: &str) -> Rig {
    let feed = FakeCohorte::new("question-feed", SERVE);
    let project = json!({"root": "/w/a"});
    let hello = json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [{"project": project, "id": "t-1", "status": "framing"}],
        "features": [{"project": project, "id": "feat-1", "ticketId": "t-1"}],
    });
    feed.set_hello(&hello.to_string());
    let reads = FakeCohorte::new(
        "question-reads",
        &format!(
            "case \"$*\" in\n*--detail*) echo \"$*\" > detail_args; {second} ;;\n*) cat read.json ;;\nesac"
        ),
    );
    reads.write("read.json", status);
    reads.write("detail.json", DETAIL);
    let install = Install::new(ANSWERED);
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
        hub,
        acting: Acting::default(),
    }
}

fn rig() -> Rig {
    rig_with(STATUS, "cat detail.json")
}

impl Rig {
    fn page(&self, second: Duration) -> CohorteTicketAsk {
        let commands = self.reads.commands();
        read::ticket_with(&self.hub, "a", "t-1", &commands, second)
            .expect("the page")
            .ask
            .expect("an ask")
    }

    fn send_through(
        &self,
        start: Start,
        request: &str,
        answers: &[CohorteQuestionAnswer],
    ) -> Result<(), (ErrorCode, String)> {
        let request = Answering {
            request,
            answers,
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

    fn send(
        &self,
        request: &str,
        answers: &[CohorteQuestionAnswer],
    ) -> Result<(), (ErrorCode, String)> {
        let shim = self.install.shim();
        let start = |key: &GroupKey, args: &[String]| {
            words_command_from(key, args, &shim, Some(self.install.node()))
        };
        self.send_through(&start, request, answers)
    }

    /// The JSON of the last answer sent, read back.
    fn sent_answers(&self) -> Value {
        value(&self.install.argv()[6])
    }

    /// The second read answers this.
    fn shows(&self, detail: &Value) {
        self.reads.write("detail.json", &detail.to_string());
    }
}

/// The fixture with its request `q7` changed.
fn changed(change: impl Fn(&mut Value)) -> Value {
    let mut detail = value(DETAIL);
    change(&mut detail["detail"]["questions"][3]);
    detail
}

#[test]
fn a_question_is_read_twice_for_the_page() {
    let rig = rig();
    let ask = rig.page(WAIT);
    let request = ask.request.expect("the request");
    assert_eq!((request.id.as_str(), request.answerable), ("q7", true));
    assert!(!ask.questions.is_empty());
    assert_eq!(rig.reads.runs(), 2);
    assert_eq!(
        rig.reads.read("detail_args").trim(),
        "ticket show t-1 --detail --json --project /w/a"
    );
}

#[test]
fn another_ask_has_no_second_read() {
    let rig = rig_with(CP1, "cat detail.json");
    assert_eq!(rig.page(WAIT).request, None);
    assert_eq!(rig.reads.runs(), 1);
}

#[test]
fn a_second_read_that_fails_still_gives_the_page_and_sends_nothing() {
    for second in [
        "exit 1",
        "cat detail.json; exit 1",
        "echo nope",
        "echo '{\"schema\":\"cohorte.ticket-detail/2\"}'",
        "echo '{\"schema\":\"cohorte.ticket-show/1\"}'",
    ] {
        let rig = rig_with(STATUS, second);
        let ask = rig.page(WAIT);
        assert_eq!(ask.request, None, "{second}");
        assert!(!ask.questions.is_empty(), "{second}");
        assert_eq!(
            rig.send("q7", &both()),
            Err((ErrorCode::CohorteReadFailed, act::UNREAD.into())),
            "{second}"
        );
        assert_eq!(rig.install.sent(), 0);
    }
}

#[test]
fn a_second_read_that_hangs_still_gives_the_page() {
    let rig = rig_with(STATUS, "exec sleep 60");
    let limit = Duration::from_secs(if cfg!(windows) { 15 } else { 3 });
    let ask = rig.page(limit);
    assert_eq!(ask.request, None);
    assert!(!ask.questions.is_empty());
}

#[test]
fn one_command_carries_every_answer() {
    let rig = rig();
    assert_eq!(rig.send("q7", &both()), Ok(()));
    let argv = rig.install.argv();
    let json = argv[6].clone();
    assert_eq!(
        argv,
        [
            "ticket",
            "answer",
            "t-1",
            "--to",
            "q7",
            "--answers",
            json.as_str(),
            "--json",
            "--no-interactive",
            "--project",
            "/w/a"
        ]
    );
    // Labels as published, in the order shown.
    assert_eq!(
        rig.sent_answers(),
        json!({STORE: "Memory (Recommended)", SCREENS: "Page (Recommended), Palette"})
    );
    assert_eq!((rig.install.sent(), rig.reads.runs()), (1, 2));
}

#[test]
fn own_words_arrive_as_they_are() {
    let rig = rig();
    let said = "  --detach \"quoted\" 'single' %PATH% !x! & | < > ^ ` $(x) é è 😀\t\n\
                second line\r\nthird \\\" and a final \\  ";
    assert_eq!(
        rig.send("q7", &[words(&[], said), words(&[2, 0], said)]),
        Ok(())
    );
    assert_eq!(
        rig.sent_answers(),
        json!({STORE: said, SCREENS: format!("List, Palette, {said}")})
    );
    assert!(
        !rig.install.went_through_cmd(),
        "the words went through cmd.exe"
    );
}

#[test]
fn the_keys_and_labels_are_cohortes_own_texts() {
    let rig = rig();
    let question = "  Which\u{1b} one?\u{202e}\n";
    rig.shows(&changed(|request| {
        request["questions"] = json!([{
            "question": question,
            "options": [{"label": "a\u{0} (recommended) "}]
        }]);
    }));
    assert_eq!(rig.send("q7", &[chosen(&[0])]), Ok(()));
    assert_eq!(
        rig.sent_answers(),
        json!({question: "a\u{0} (recommended) "})
    );
}

#[test]
fn a_request_behind_another_one_is_still_answered() {
    let rig = rig();
    let mut detail = value(DETAIL);
    let entries = detail["detail"]["questions"].as_array_mut().unwrap();
    let mut second = entries[3].clone();
    second["requestId"] = json!("q9");
    entries.push(second);
    rig.shows(&detail);
    // The page keeps showing the first.
    assert_eq!(rig.page(WAIT).request.expect("the request").id, "q7");

    let mut answered = value(ANSWERED);
    answered["answered"] = json!("q9");
    rig.install.answers(&answered.to_string());
    assert_eq!(rig.send("q9", &both()), Ok(()));
    assert_eq!(rig.install.argv()[4], "q9");
}

#[test]
fn a_request_that_is_not_there_to_answer_runs_nothing() {
    let other_stage = changed(|request| request["stage"] = json!("lead"));
    for detail in [
        changed(|request| request["requestId"] = json!("q8")),
        changed(|request| request["answer"] = json!("terminal")),
        changed(|request| request["kept"] = json!(true)),
        other_stage,
        json!({"schema": "cohorte.ticket-detail/1", "detail": {"questions": []}}),
    ] {
        let rig = rig();
        rig.shows(&detail);
        assert_eq!(rig.send("q7", &both()), not_done(GONE), "{detail}");
        assert_eq!(rig.install.sent(), 0);
    }
    // The stage moved on: the ticket asks something else now.
    let moved = rig_with(CP1, "cat detail.json");
    assert_eq!(moved.send("q7", &both()), not_done(GONE));
    assert_eq!((moved.install.sent(), moved.reads.runs()), (0, 1));
    // The core refuses what only a terminal takes, whatever the screen says.
    let terminal = rig();
    terminal.shows(&changed(|request| request["answer"] = json!("terminal")));
    assert_eq!(terminal.send("q-term", &[chosen(&[0])]), not_done(GONE));
    assert_eq!(terminal.install.sent(), 0);
}

#[test]
fn an_answer_that_is_wrong_in_itself_reads_and_runs_nothing() {
    let rig = rig();
    let long = "a".repeat(6_001);
    let half = "😀".repeat(1_501);
    for answers in [
        vec![],
        vec![chosen(&[0]); 21],
        vec![chosen(&[])],
        vec![chosen(&[1, 1])],
        vec![chosen(&[20])],
        vec![words(&[], "")],
        vec![words(&[], " \n ")],
        vec![words(&[], "secret\u{1b}")],
        vec![words(&[], &long)],
        vec![words(&[], &half), words(&[], &half)],
    ] {
        let (code, message) = rig.send("q7", &answers).unwrap_err();
        assert_eq!(code, ErrorCode::InvalidInput, "{answers:?}");
        assert!(!message.contains("secret"), "{message}");
    }
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
}

#[test]
fn answers_that_do_not_fit_the_questions_run_nothing() {
    let rig = rig();
    for answers in [
        vec![chosen(&[0])],
        vec![chosen(&[0]), chosen(&[0]), chosen(&[0])],
        vec![chosen(&[2]), chosen(&[0])],
        vec![chosen(&[0]), chosen(&[3])],
        vec![chosen(&[0, 1]), chosen(&[0])],
        vec![words(&[0], "secret"), chosen(&[0])],
    ] {
        assert_eq!(
            rig.send("q7", &answers),
            Err((ErrorCode::InvalidInput, UNFIT.into())),
            "{answers:?}"
        );
    }
    assert_eq!(rig.install.sent(), 0);
}

#[test]
fn a_busy_ticket_runs_nothing_and_no_failure_repeats_the_words() {
    let rig = rig();
    let answers = [words(&[], "secret"), words(&[], "secret")];
    let turn = rig.acting.claim("a", "t-1").unwrap();
    assert_eq!(rig.send("q7", &answers), not_done(act::BUSY));
    assert_eq!((rig.install.sent(), rig.reads.runs()), (0, 0));
    drop(turn);

    let none: Start = &|_, _| None;
    assert_eq!(
        rig.send_through(none, "q7", &answers),
        not_done(answer::NOT_UNCHANGED)
    );
    let missing: Start = &|_, _| Some(crate::process_util::spawn("francois-no-such-cohorte-1a2b"));
    for error in [
        rig.send_through(missing, "q7", &answers),
        rig.send("q8", &answers),
        {
            rig.install.answers("nope");
            rig.send("q7", &answers)
        },
        {
            rig.reads.write("read.json", "nope");
            rig.send("q7", &answers)
        },
    ] {
        let (_, message) = error.unwrap_err();
        assert!(!message.contains("secret"), "{message}");
    }
    assert!(rig.acting.claim("a", "t-1").is_some());
}
