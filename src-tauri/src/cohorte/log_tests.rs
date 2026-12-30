use super::*;
use crate::cohorte::command::{wsl_args, Kind};
use crate::cohorte::testutil::*;
use crate::cohorte::{CohorteEvent, GroupKey, Hub, Member};
use crate::ipc::ErrorCode;
use crate::process_util::CommandBuilder;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

const FINISHED: &str = include_str!("fixtures/v1.16.0/ticket-log.json");
const FOLLOWED: &str = include_str!("fixtures/v1.16.0/ticket-log-follow.ndjson");

const FOLLOW: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

// ---------- one document ----------

fn read(value: Value) -> Option<Value> {
    parse_log(&value.to_string()).map(|log| serde_json::to_value(log).unwrap())
}

fn document(run: Value, lines: Value) -> Value {
    json!({"schema": "cohorte.ticket-log/1", "ticket": "t", "run": run, "lines": lines})
}

fn lines_of(lines: Value) -> Vec<Value> {
    read(document(json!(null), lines)).unwrap()["lines"]
        .as_array()
        .unwrap()
        .clone()
}

fn line(text: &str) -> Value {
    json!({"kind": "text", "text": text})
}

#[test]
fn the_real_documents_read_into_the_contract_shape() {
    let finished = read(serde_json::from_str(FINISHED).unwrap()).unwrap();
    assert!(!finished["lines"].as_array().unwrap().is_empty());
    let followed: Vec<_> = FOLLOWED.lines().map(parse_log).collect();
    assert_eq!(followed.len(), 6);
    let first = serde_json::to_value(followed[0].as_ref().unwrap()).unwrap();
    assert_eq!(
        first["run"],
        json!({"id": "4bdb9086", "stage": "fix", "running": true})
    );
    assert_eq!(first["lines"][1]["kind"], "tool");
    assert!(first["lines"][0].get("cut").is_none());
}

#[test]
fn no_run_and_no_stage_are_left_out() {
    assert_eq!(
        read(document(json!(null), json!([]))),
        Some(json!({"lines": []}))
    );
    let run = json!({"id": "r", "stage": null, "running": false});
    assert_eq!(
        read(document(run, json!([]))).unwrap()["run"],
        json!({"id": "r", "running": false})
    );
}

#[test]
fn a_line_of_an_unknown_kind_is_kept_and_one_without_text_is_not() {
    for kind in ["text", "tool", "info", "error", "you"] {
        assert_eq!(
            lines_of(json!([{"kind": kind, "text": "a"}]))[0]["kind"],
            kind
        );
    }
    for kind in [json!("shout"), json!(null), json!(1)] {
        assert_eq!(
            lines_of(json!([{"kind": kind, "text": "a"}]))[0]["kind"],
            "unknown"
        );
    }
    let lines = json!([{"kind": "text"}, {"text": null}, {"text": 3}, {"text": ""}, "x", null]);
    assert!(lines_of(lines).is_empty());
}

#[test]
fn escapes_and_hidden_characters_are_removed_and_line_breaks_kept() {
    let text = "\x1b]0;t\x07\x1b[31mred\x1b[0m\u{202e}\u{200f}\x07\x00\r\nnext";
    assert_eq!(lines_of(json!([line(text)]))[0]["text"], "red\nnext");
}

#[test]
fn a_long_line_is_cut_and_said() {
    let lines = lines_of(json!([line(&"x".repeat(8001)), line(&"y".repeat(8000))]));
    assert_eq!(lines[0]["text"].as_str().unwrap().len(), 8000);
    assert_eq!(lines[0]["cut"], true);
    assert!(lines[1].get("cut").is_none());
}

#[test]
fn only_the_200_newest_lines_are_kept() {
    let many: Vec<_> = (0..201).map(|i| line(&format!("l{i}"))).collect();
    let lines = lines_of(json!(many));
    assert_eq!(lines.len(), 200);
    assert_eq!(lines[0]["text"], "l1");
}

#[test]
fn anything_else_is_not_a_document() {
    let run = json!({"id": "r", "stage": "fix", "running": true});
    let mut another_major = document(run.clone(), json!([]));
    another_major["schema"] = json!("cohorte.ticket-log/2");
    let mut later_minor = another_major.clone();
    later_minor["schema"] = json!("cohorte.ticket-log/1.1");
    assert!(read(later_minor).is_some());
    for value in [
        another_major,
        json!({"schema": "cohorte.error/1", "error": {"message": "no"}}),
        json!({"schema": "cohorte.ticket-log/1", "run": null}),
        document(run, json!({})),
        document(json!("r"), json!([])),
        document(json!({"stage": "fix", "running": true}), json!([])),
        json!([]),
    ] {
        assert!(read(value.clone()).is_none(), "{value}");
    }
    assert!(parse_log("noise").is_none());
}

#[test]
fn the_events_serialize_to_the_contract_shape() {
    let log = parse_log(&document(json!(null), json!([])).to_string()).unwrap();
    let event = CohorteEvent::Log {
        follow_id: "f".into(),
        log,
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!({"type": "cohorte.log", "followId": "f", "log": {"lines": []}})
    );
    let event = CohorteEvent::LogFailed {
        follow_id: "f".into(),
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!({"type": "cohorte.logFailed", "followId": "f"})
    );
}

// ---------- the argv ----------

#[test]
fn the_follow_takes_the_ticket_and_the_root_and_nothing_else() {
    let args = log_args("t-1", "/w/app");
    assert_eq!(
        args,
        [
            "ticket",
            "log",
            "t-1",
            "--follow",
            "--json",
            "--project",
            "/w/app"
        ]
    );
    let wsl = wsl_args(Kind::Read, "Ubuntu", None, &args);
    assert_eq!(wsl[5], crate::wsl::WSL_EXEC_UNTIL_EOF);
    assert!(wsl.ends_with(&[["cohorte".to_string()].as_slice(), &args].concat()));
}

// ---------- the follow ----------

/// A log document with one line.
fn doc(run: &str, text: &str) -> String {
    let run = json!({"id": run, "stage": "fix", "running": true});
    document(run, json!([line(text)])).to_string()
}

fn command(fake: &FakeCohorte) -> CommandBuilder {
    fake.commands()(
        Kind::Read,
        &GroupKey::new(None, None),
        &log_args("t-1", "/w"),
    )
}

type Sent = (Sender<CohorteEvent>, Receiver<CohorteEvent>);

fn channel() -> Sent {
    std::sync::mpsc::channel()
}

fn start(follows: &Follows, id: &str, fake: &FakeCohorte, sent: &Sent) {
    let tx = sent.0.clone();
    follows.start(id.into(), command(fake), WAIT, move |event| {
        let _ = tx.send(event);
    });
}

fn next(sent: &Sent) -> Value {
    serde_json::to_value(sent.1.recv_timeout(WAIT).expect("an event")).unwrap()
}

fn nothing_more(sent: &Sent) {
    let more = sent.1.recv_timeout(QUIET);
    assert!(more.is_err(), "{more:?}");
}

fn text_of(event: &Value) -> &str {
    event["log"]["lines"][0]["text"].as_str().unwrap()
}

#[test]
fn documents_arrive_in_order_another_run_included_and_silence_is_fine() {
    let fake = FakeCohorte::new("follow-order", "cat log; exec sleep 120");
    fake.write(
        "log",
        &format!(
            "{}\n{}\n\n{}\n",
            doc("a", "1"),
            doc("a", "2"),
            doc("b", "3")
        ),
    );
    let (follows, sent) = (Follows::default(), channel());
    start(&follows, FOLLOW, &fake, &sent);
    for (run, text) in [("a", "1"), ("a", "2"), ("b", "3")] {
        let event = next(&sent);
        assert_eq!(event["type"], "cohorte.log");
        assert_eq!(event["followId"], FOLLOW);
        assert_eq!(event["log"]["run"]["id"], run);
        assert_eq!(text_of(&event), text);
    }
    nothing_more(&sent);
    assert_eq!(
        fake.read("args").trim(),
        "ticket log t-1 --follow --json --project /w"
    );
    assert_eq!(fake.read("run_id"), "unset");
    follows.close();
}

#[test]
fn any_end_nobody_asked_for_is_a_failure() {
    for (tag, body) in [
        ("follow-exit0", "cat log"),
        ("follow-exit1", "cat log; exit 1"),
        ("follow-noise", "cat log; echo boom; exec sleep 120"),
    ] {
        let fake = FakeCohorte::new(tag, body);
        fake.write("log", &format!("{}\n", doc("a", "1")));
        let (follows, sent) = (Follows::default(), channel());
        start(&follows, FOLLOW, &fake, &sent);
        assert_eq!(next(&sent)["type"], "cohorte.log", "{tag}");
        assert_eq!(
            next(&sent),
            json!({"type": "cohorte.logFailed", "followId": FOLLOW}),
            "{tag}"
        );
        nothing_more(&sent);
        follows.close();
    }
}

#[test]
fn no_first_document_in_time_is_a_failure_and_kills_the_process() {
    let fake = FakeCohorte::new("follow-slow", "record $$; exec sleep 120");
    let (follows, sent) = (Follows::default(), channel());
    let tx = sent.0.clone();
    let within = Duration::from_millis(if cfg!(windows) { 10_000 } else { 500 });
    follows.start(FOLLOW.into(), command(&fake), within, move |event| {
        let _ = tx.send(event);
    });
    eventually(|| fake.read("pids").lines().count() == 1);
    let process = fake.recorded().remove(0);
    assert_eq!(next(&sent)["type"], "cohorte.logFailed");
    process.wait_until_dead();
}

#[test]
fn a_program_that_does_not_start_is_a_failure() {
    let (follows, sent) = (Follows::default(), channel());
    let tx = sent.0.clone();
    let missing = crate::process_util::spawn("francois-no-such-cohorte-1a2b");
    follows.start(FOLLOW.into(), missing, WAIT, move |event| {
        let _ = tx.send(event);
    });
    assert_eq!(next(&sent)["type"], "cohorte.logFailed");
}

/// A follow that sent its first document, and the processes it started.
fn followed(follows: &Follows, fake: &FakeCohorte, id: &str, sent: &Sent) -> Vec<Proc> {
    fake.write("hello", &format!("{}\n", doc("a", "1")));
    start(follows, id, fake, sent);
    assert_eq!(next(sent)["followId"], id);
    fake.processes()
}

#[test]
fn ending_it_kills_the_whole_tree_and_sends_no_failure() {
    let fake = FakeCohorte::new("follow-end", SERVE_WITH_CHILD);
    let (follows, sent) = (Follows::default(), channel());
    let processes = followed(&follows, &fake, FOLLOW, &sent);
    // Another id ends nothing.
    follows.unfollow(OTHER);
    assert!(processes.iter().all(Proc::alive), "{processes:?}");
    follows.unfollow(FOLLOW);
    for process in processes {
        process.wait_until_dead();
    }
    nothing_more(&sent);
}

#[test]
fn a_new_follow_ends_the_one_before_it_first() {
    let old = FakeCohorte::new("follow-old", SERVE_WITH_CHILD);
    let new = FakeCohorte::new("follow-new", SERVE_WITH_CHILD);
    let (follows, sent) = (Follows::default(), channel());
    let processes = followed(&follows, &old, FOLLOW, &sent);
    new.write("hello", &format!("{}\n", doc("b", "2")));
    start(&follows, OTHER, &new, &sent);
    for process in processes {
        process.wait_until_dead();
    }
    let event = next(&sent);
    assert_eq!(event["followId"], OTHER);
    assert_eq!(event["type"], "cohorte.log");
    // The old id ends nothing now.
    let processes = new.processes();
    follows.unfollow(FOLLOW);
    assert!(processes.iter().all(Proc::alive), "{processes:?}");
    nothing_more(&sent);
    follows.close();
}

#[test]
fn a_follow_unfollowed_before_it_starts_starts_nothing() {
    let fake = FakeCohorte::new("follow-late", SERVE);
    fake.write("hello", &format!("{}\n", doc("a", "1")));
    let (follows, sent) = (Follows::default(), channel());
    follows.unfollow(FOLLOW);
    start(&follows, FOLLOW, &fake, &sent);
    nothing_more(&sent);
    assert_eq!(fake.runs(), 0);
}

#[test]
fn closing_kills_the_tree_and_nothing_starts_afterwards() {
    let fake = FakeCohorte::new("follow-close", SERVE_WITH_CHILD);
    let (follows, sent) = (Follows::default(), channel());
    let processes = followed(&follows, &fake, FOLLOW, &sent);
    follows.close();
    for process in processes {
        process.wait_until_dead();
    }
    start(&follows, OTHER, &fake, &sent);
    nothing_more(&sent);
    assert_eq!(fake.runs(), 1);
}

// ---------- the request ----------

/// A hub that knows ticket `t-1` of project `p`.
fn hub(watch: &FakeCohorte) -> Arc<Hub> {
    watch.set_hello(&hello("/w/app", &["t-1"]));
    let launch = watch.launch();
    let hub = Hub::new(
        Box::new(move |_| launch.clone()),
        Box::new(|_| {}),
        patient_timing(),
    );
    let plan = BTreeMap::from([(
        GroupKey::new(None, None),
        vec![Member::new("p", "app", "/w/app")],
    )]);
    hub.apply(plan, Vec::new());
    eventually(|| hub.locate("p", "t-1").is_some());
    hub
}

#[test]
fn a_follow_is_of_a_known_ticket_under_a_uuid() {
    let watch = FakeCohorte::new("follow-hub", SERVE);
    let hub = hub(&watch);
    let fake = FakeCohorte::new("follow-request", SERVE);
    fake.write("hello", &format!("{}\n", doc("a", "1")));
    let (follows, sent) = (Follows::default(), channel());
    let commands = fake.commands();
    let ask = |id: &str, follow: &str| {
        let tx = sent.0.clone();
        follow_log(&hub, &follows, "p", id, follow, &commands, move |event| {
            let _ = tx.send(event);
        })
    };
    for (id, follow) in [
        ("t-2", FOLLOW),
        ("--help", FOLLOW),
        ("t-1", "not-a-uuid"),
        ("t-1", ""),
    ] {
        let error = ask(id, follow).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput, "{id} {follow}");
    }
    assert_eq!(fake.runs(), 0);
    ask("t-1", FOLLOW).unwrap();
    assert_eq!(next(&sent)["type"], "cohorte.log");
    assert_eq!(
        fake.read("args").trim(),
        "ticket log t-1 --follow --json --project /w/app"
    );
    follows.close();
    hub.stop_all();
}
