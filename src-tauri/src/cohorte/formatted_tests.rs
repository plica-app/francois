//! specs/read-a-ticket-s-text-formatted-and-find-cohorte.md: what each text the webview formats
//! looks like once read, from the list's rows to an epic's page (FR-5, FR-6, contract §5).

use super::activity::activity;
use super::detail::{read_detail, CohorteTicketDetail};
use super::document::{parse_hello, Document, Hello};
use super::{epic, lane, talk, Member};
use serde_json::{json, Value};

const PERMISSION: &str = "rm `x` **/*.log";

fn document(tickets: Value, features: Value, waiting: Value) -> Document {
    let line = json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": tickets,
        "features": features,
        "waiting": waiting,
    });
    match parse_hello(&line.to_string()) {
        Hello::Read(document) => document,
        other => panic!("not a hello: {other:?}"),
    }
}

fn members() -> [Member; 1] {
    [Member::new("p1", "app", "/w/app")]
}

/// The row of ticket `t`, waiting with one wait of `kind`.
fn row(title: &str, kind: &str, detail: &str) -> Value {
    let document = document(
        json!([{"project": {"root": "/w/app"}, "id": "t", "title": title, "status": "building"}]),
        json!([{"project": {"root": "/w/app"}, "id": "t", "phase": "autopilot"}]),
        json!([{"project": {"root": "/w/app"}, "kind": kind, "feature": "t", "detail": detail}]),
    );
    let mut rows = lane::ordered(lane::rows(&document, &members()));
    serde_json::to_value(rows.remove(0)).unwrap()
}

#[test]
fn a_rows_title_and_reason_come_with_their_parts() {
    let row = row("Add `x`", "question", "**Which** one?");
    assert_eq!(row["title"], "Add x");
    assert_eq!(
        row["titleParts"],
        json!([{"text": "Add "}, {"text": "x", "code": true}])
    );
    assert_eq!(row["detail"], "Which one?");
    assert_eq!(
        row["detailParts"],
        json!([{"text": "Which", "strong": true}, {"text": " one?"}])
    );
}

#[test]
fn a_row_with_nothing_styled_has_no_parts() {
    let row = row("Add x", "question", "Which one?");
    assert!(row.get("titleParts").is_none() && row.get("detailParts").is_none());
}

#[test]
fn what_a_permission_asks_is_untouched_in_its_row() {
    let asked = row("t", "permission", PERMISSION);
    assert_eq!(asked["ask"], "permission");
    assert_eq!(asked["detail"], PERMISSION);
    assert!(asked.get("detailParts").is_none());

    let question = row("t", "question", PERMISSION);
    assert_eq!(question["detail"], "rm x **/*.log");
    assert_eq!(
        question["detailParts"],
        json!([{"text": "rm "}, {"text": "x", "code": true}, {"text": " **/*.log"}])
    );
}

#[test]
fn a_reason_that_is_only_marks_gives_way_to_the_waits() {
    let document = document(
        json!([{"project": {"root": "/w/app"}, "id": "t", "status": "building"}]),
        json!([{"project": {"root": "/w/app"}, "id": "t", "phase": "cp2",
                "checkpoint": {"reason": "` `"}}]),
        json!([{"project": {"root": "/w/app"}, "kind": "gate", "ref": "t",
                "detail": "the _wait's_"}]),
    );
    let rows = lane::ordered(lane::rows(&document, &members()));
    assert_eq!(rows[0].detail.as_deref(), Some("the wait's"));
}

fn detail_of(answer: Value) -> CohorteTicketDetail {
    read_detail(&answer, "p1", "t", false)
}

fn answer(ticket: Value, feature: Value, waiting: Value) -> Value {
    json!({
        "schema": "cohorte.autopilot-status/1",
        "ticket": ticket,
        "feature": feature,
        "waiting": waiting,
    })
}

#[test]
fn a_ticket_keeps_its_markdown_source_and_a_tab_is_four_spaces() {
    let block = "- one\n\t- **two**";
    let spaced = "- one\n    - **two**";
    let d = detail_of(answer(
        json!({"title": "The **export**", "status": "building", "need": block, "value": block,
               "criteria": [block]}),
        json!({"phase": "autopilot", "plan": {
            "summary": block,
            "criteria": [{"id": "C1", "text": block}],
            "contract": block,
            "surfaces": [{"key": "core", "tasks": [block, {"text": block}]}],
            "risks": [block], "assumptions": [block], "coherence": [block], "questions": [block],
        }}),
        json!([]),
    ));
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["title"], "The export");
    assert_eq!(
        json["titleParts"],
        json!([{"text": "The "}, {"text": "export", "strong": true}])
    );
    assert_eq!(json["need"], spaced);
    assert_eq!(json["value"], spaced);
    assert_eq!(json["criteria"], json!([spaced]));
    let plan = d.plan.unwrap();
    assert_eq!(plan.summary, spaced);
    assert_eq!(plan.criteria[0].text, spaced);
    assert_eq!(plan.contract.as_deref(), Some(spaced));
    assert_eq!(plan.surfaces[0].tasks, [spaced, spaced]);
    for list in [plan.risks, plan.assumptions, plan.coherence, plan.questions] {
        assert_eq!(list, [spaced]);
    }
}

#[test]
fn a_permissions_reason_is_exactly_what_is_asked_tab_included() {
    let d = detail_of(answer(
        json!({"status": "building"}),
        json!({"phase": "autopilot"}),
        json!([{"kind": "permission", "what": "rm\t`x` **/*.log"}]),
    ));
    assert_eq!(d.ask.unwrap().reason.as_deref(), Some("rm `x` **/*.log"));
}

#[test]
fn the_notes_of_the_flow_lose_their_marks() {
    let d = detail_of(answer(
        json!({"status": "building"}),
        json!({"phase": "autopilot",
               "decisions": [{"stage": "cp1", "chosen": "approve", "rationale": "- **fine**"}],
               "stages": [{"stage": "build", "status": "done", "note": "## `two` files"}]}),
        json!([]),
    ));
    let notes: Vec<_> = d.flow.iter().filter_map(|l| l.note.as_deref()).collect();
    assert_eq!(notes, ["fine", "two files"]);
}

fn run_of(note: &str) -> (Value, Value) {
    let answer = json!({
        "schema": "cohorte.ticket-detail/1",
        "feature": {"stages": [{"runId": "r1", "stage": "build", "note": note}]},
        "detail": {},
    });
    let activity = serde_json::to_value(activity(&answer).unwrap()).unwrap();
    (activity["runs"][0].clone(), activity["cut"].clone())
}

#[test]
fn a_runs_note_is_one_line_with_its_parts() {
    let (run, cut) = run_of("\x1b[31m- ran `tests`\x1b[0m\n> ok");
    assert_eq!(run["note"], "ran tests ok");
    assert_eq!(
        run["noteParts"],
        json!([{"text": "ran "}, {"text": "tests", "code": true}, {"text": " ok"}])
    );
    assert!(cut.is_null());

    let (run, cut) = run_of(&format!("**{}**", "n".repeat(301)));
    assert_eq!(run["note"], "n".repeat(300));
    assert_eq!(
        run["noteParts"],
        json!([{"text": "n".repeat(300), "strong": true}])
    );
    assert_eq!(cut, true);

    let (run, _) = run_of("` `");
    assert!(run.get("note").is_none() && run.get("noteParts").is_none());
}

#[test]
fn a_conversations_title_comes_from_the_first_line_of_its_need() {
    let entry = json!({"runId": "r-1", "state": "writing", "need": "## Add `x`\n- please"});
    let talk = serde_json::to_value(talk::talk(&entry, "p1").unwrap()).unwrap();
    assert_eq!(talk["title"], "Add x");
    assert_eq!(
        talk["titleParts"],
        json!([{"text": "Add "}, {"text": "x", "code": true}])
    );
    assert_eq!(talk["need"], "## Add `x`\n- please");
}

#[test]
fn an_epic_and_its_tickets_come_with_their_title_parts() {
    let block = "a\n\t- b";
    let spaced = "a\n    - b";
    let list = json!({"tickets": [
        {"id": "e", "type": "epic", "title": "The `epic`", "need": block, "value": block},
        {"id": "a", "parent": "e", "title": "**One**"},
        {"id": "b", "parent": "e", "title": "Two"},
    ]});
    let page = epic::detail(&list, None, "p1", "e", false).unwrap();
    let json = serde_json::to_value(page).unwrap();
    assert_eq!(json["title"], "The epic");
    assert_eq!(
        json["titleParts"],
        json!([{"text": "The "}, {"text": "epic", "code": true}])
    );
    assert_eq!(json["goal"], spaced);
    assert_eq!(json["value"], spaced);
    assert_eq!(
        json["tickets"][0]["titleParts"],
        json!([{"text": "One", "strong": true}])
    );
    assert!(json["tickets"][1].get("titleParts").is_none());

    let feed = document(
        json!([{"project": {"root": "/w/app"}, "id": "e", "type": "epic",
                "title": "The `epic`", "status": "backlog"}]),
        json!([]),
        json!([]),
    );
    let rows = epic::ordered(epic::rows(&feed, &members()));
    let row = serde_json::to_value(&rows[0]).unwrap();
    assert_eq!(row["title"], "The epic");
    assert_eq!(
        row["titleParts"],
        json!([{"text": "The "}, {"text": "epic", "code": true}])
    );
}
