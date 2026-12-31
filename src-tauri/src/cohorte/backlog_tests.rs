use crate::cohorte::document::{parse_hello, Document, Hello};
use crate::cohorte::{epic, lane};
use crate::cohorte::{CohorteEpicDetail, CohorteEpicRow, CohorteLane, CohorteTicketRow, Member};
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("fixtures/v1.18.0/hello-epics.synthetic.ndjson");
const ROOT: &str = "/sandbox/app";

fn read(line: &str) -> Document {
    match parse_hello(line) {
        Hello::Read(document) => document,
        other => panic!("not a hello: {other:?}"),
    }
}

fn member() -> Member {
    Member::new("p1", "app", ROOT)
}

/// A ticket of the feed at [`ROOT`]; `extra` adds or replaces properties.
fn ticket(id: &str, extra: Value) -> Value {
    let mut ticket = json!({"project": {"root": ROOT}, "id": id, "status": "backlog"});
    for (name, value) in extra.as_object().unwrap() {
        ticket[name] = value.clone();
    }
    ticket
}

fn epic_entry(id: &str, extra: Value) -> Value {
    let mut entry = ticket(id, json!({"type": "epic", "parent": null}));
    for (name, value) in extra.as_object().unwrap() {
        entry[name] = value.clone();
    }
    entry
}

fn hello(tickets: Vec<Value>) -> Document {
    read(
        &json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": tickets})
            .to_string(),
    )
}

fn tickets_of(document: &Document) -> Vec<CohorteTicketRow> {
    lane::ordered(lane::rows(document, &[member()]))
}

fn epics_of(document: &Document) -> Vec<CohorteEpicRow> {
    epic::ordered(epic::rows(document, &[member()]))
}

fn ids(rows: &[CohorteTicketRow]) -> Vec<&str> {
    rows.iter().map(|r| r.id.as_str()).collect()
}

fn epic_ids(rows: &[CohorteEpicRow]) -> Vec<&str> {
    rows.iter().map(|r| r.id.as_str()).collect()
}

fn row_json(document: &Document, id: &str) -> Value {
    let rows = tickets_of(document);
    serde_json::to_value(rows.iter().find(|r| r.id == id).expect(id)).unwrap()
}

// ---------- FR-1 ----------

#[test]
fn a_project_is_grouped_when_a_ticket_has_the_property_parent() {
    let grouped = |extra: Value| hello(vec![ticket("a", json!({})), ticket("b", extra)]).grouped;
    assert!(!grouped(json!({})));
    for parent in [Value::Null, json!("e"), json!(7), json!({"id": "e"})] {
        assert!(grouped(json!({ "parent": parent })), "{parent}");
    }
    assert!(!hello(Vec::new()).grouped);
}

#[test]
fn an_older_feed_gives_the_rows_and_epics_it_gave_before() {
    let older = |id: &str, extra: Value| {
        let mut t = ticket(id, extra);
        t["key"] = json!("A-1");
        t
    };
    let document = hello(vec![
        older("z", json!({"priority": "low", "dependsOn": ["a"]})),
        older("a", json!({"priority": "high"})),
        older("e", json!({"type": "epic", "status": "backlog"})),
        older("f", json!({"type": "epic", "status": "parked"})),
    ]);
    assert!(!document.grouped);
    let rows = tickets_of(&document);
    assert_eq!(ids(&rows), ["z", "a"]);
    let shown = serde_json::to_value(&rows).unwrap();
    assert!(shown[0].get("epic").is_none() && shown[0].get("waitsFor").is_none());
    let epics = epics_of(&document);
    assert_eq!(epic_ids(&epics), ["e", "f"]);
    assert_eq!(epics[1].lane, epic::CohorteEpicLane::Unknown);
    let shown = serde_json::to_value(&epics).unwrap();
    assert!(shown[0].get("progress").is_none());
}

// ---------- the fixture ----------

#[test]
fn the_fixture_is_grouped_under_its_epics() {
    let document = read(FIXTURE.trim());
    assert!(document.grouped);
    let rows = tickets_of(&document);
    let backlog: Vec<_> = rows
        .iter()
        .filter(|r| r.lane == CohorteLane::Backlog)
        .map(|r| (r.id.as_str(), r.epic.as_deref()))
        .collect();
    assert_eq!(
        backlog,
        [
            ("csv-export", Some("exports")),
            // Medium, waiting for none: by the epic's key number, no epic last.
            ("tax-rules", Some("billing")),
            ("reset-password", None),
            ("orphan", None),
            // Those that wait.
            ("send-invoices", Some("billing")),
            ("pdf-export", Some("exports")),
        ]
    );
    assert_eq!(
        row_json(&document, "send-invoices")["waitsFor"],
        json!(["tax-rules"])
    );
    assert!(row_json(&document, "tax-rules").get("waitsFor").is_none());
}

#[test]
fn the_fixtures_epics_are_in_the_backlog_with_their_progress() {
    let epics = epics_of(&read(FIXTURE.trim()));
    assert_eq!(
        serde_json::to_value(&epics).unwrap(),
        json!([
            {"id": "billing", "projectId": "p1", "title": "Billing", "key": "AGD-4",
             "lane": "backlog", "state": "backlog",
             "run": {"running": true, "total": 0, "merged": 0, "active": 0, "waiting": 0},
             "progress": {"done": 1, "total": 4}},
            {"id": "exports", "projectId": "p1", "title": "Exports", "key": "AGD-30",
             "lane": "backlog", "state": "backlog", "progress": {"done": 0, "total": 2}},
        ])
    );
}

// ---------- FR-4 ----------

/// The Backlog order of tickets `a` and `b` of a grouped feed, `a` listed first.
fn pair(a: Value, b: Value) -> Vec<String> {
    let with = |mut t: Value| {
        t["parent"] = t.get("parent").cloned().unwrap_or(Value::Null);
        t
    };
    let document = hello(vec![
        epic_entry("e2", json!({"key": "E-10"})),
        epic_entry("e1", json!({"key": "E-9"})),
        epic_entry("e0", json!({})),
        with(ticket("a", a)),
        with(ticket("b", b)),
        with(ticket("z-open", json!({"priority": "low", "key": "K-999"}))),
    ]);
    tickets_of(&document)
        .into_iter()
        .map(|r| r.id)
        .filter(|id| id != "z-open")
        .collect()
}

#[test]
fn priority_comes_first_and_anything_else_is_medium() {
    let of = |a: Value, b: Value| pair(json!({ "priority": a }), json!({ "priority": b }));
    assert_eq!(of(json!("low"), json!("medium")), ["b", "a"]);
    assert_eq!(of(json!("medium"), json!("high")), ["b", "a"]);
    for odd in [json!("urgent"), json!(3), Value::Null] {
        assert_eq!(of(odd.clone(), json!("high")), ["b", "a"], "{odd}");
        assert_eq!(of(json!("low"), odd.clone()), ["b", "a"], "{odd}");
        assert_eq!(of(odd.clone(), json!("medium")), ["a", "b"], "{odd}");
    }
}

#[test]
fn a_ticket_that_waits_for_none_comes_before_one_that_waits() {
    assert_eq!(
        pair(json!({"dependsOn": ["z-open"]}), json!({})),
        ["b", "a"]
    );
}

#[test]
fn then_the_number_of_the_epics_key_then_its_own_then_the_id() {
    let under = |parent: &str| json!({ "parent": parent });
    assert_eq!(pair(under("e2"), under("e1")), ["b", "a"]);
    // An epic without a key, and no epic, come last.
    assert_eq!(pair(under("e0"), under("e2")), ["b", "a"]);
    assert_eq!(pair(json!({}), under("e2")), ["b", "a"]);

    let keyed = |a: Value, b: Value| pair(json!({ "key": a }), json!({ "key": b }));
    assert_eq!(keyed(json!("K-10"), json!("K-9")), ["b", "a"]);
    for none in [Value::Null, json!("K-"), json!("9999999999999999999999999")] {
        assert_eq!(keyed(none.clone(), json!("K-99")), ["b", "a"], "{none}");
    }
    assert_eq!(keyed(json!("K-1"), json!("K-1")), ["a", "b"]);
}

#[test]
fn the_project_name_comes_before_everything() {
    let document = |root: &str, id: &str, priority: &str| {
        read(
            &json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": [
                {"project": {"root": root}, "id": id, "status": "backlog", "parent": null,
                 "priority": priority},
            ]})
            .to_string(),
        )
    };
    let mut all = lane::rows(
        &document("/w/z", "a", "high"),
        &[Member::new("p2", "Zulu", "/w/z")],
    );
    all.extend(lane::rows(
        &document("/w/a", "b", "low"),
        &[Member::new("p1", "alpha", "/w/a")],
    ));
    assert_eq!(ids(&lane::ordered(all)), ["b", "a"]);
}

// ---------- waits for (FR-4, FR-5, SEC-2) ----------

fn waits(depends_on: Value, others: Vec<Value>) -> Value {
    let mut tickets = vec![ticket(
        "a",
        json!({"parent": null, "dependsOn": depends_on}),
    )];
    tickets.extend(others);
    row_json(&hello(tickets), "a")["waitsFor"].clone()
}

#[test]
fn a_dependency_counts_only_while_listed_and_not_done() {
    let on = |status: &str| waits(json!(["b"]), vec![ticket("b", json!({ "status": status }))]);
    for status in ["backlog", "validate", "building", "pr", "parked"] {
        assert_eq!(on(status), json!(["b"]), "{status}");
    }
    for status in ["done", "rejected"] {
        assert_eq!(on(status), Value::Null, "{status}");
    }
    // Unlisted, an epic, and ill-typed ones.
    assert_eq!(waits(json!(["nothing"]), Vec::new()), Value::Null);
    assert_eq!(
        waits(json!(["e"]), vec![epic_entry("e", json!({}))]),
        Value::Null
    );
    for bad in [json!("b"), json!(7), json!([7, null, {"id": "b"}])] {
        let got = waits(bad.clone(), vec![ticket("b", json!({}))]);
        assert_eq!(got, Value::Null, "{bad}");
    }
}

#[test]
fn the_phase_says_done_too_and_an_abandoned_ticket_is_not() {
    let with_phase = |phase: &str| {
        let line = json!({"schema": "cohorte.watch-event/1", "type": "hello",
            "tickets": [
                ticket("a", json!({"parent": null, "dependsOn": ["b"]})),
                ticket("b", json!({"status": "building"})),
            ],
            "features": [{"project": {"root": ROOT}, "id": "f", "ticketId": "b", "phase": phase}],
        });
        row_json(&read(&line.to_string()), "a")["waitsFor"].clone()
    };
    assert_eq!(with_phase("done"), Value::Null);
    assert_eq!(with_phase("abandoned"), json!(["b"]));
}

#[test]
fn a_dependency_on_itself_or_in_a_cycle_only_changes_the_order() {
    assert_eq!(waits(json!(["a", "a"]), Vec::new()), json!(["a"]));
    let document = hello(vec![
        ticket("a", json!({"parent": null, "dependsOn": ["b"]})),
        ticket("b", json!({"parent": null, "dependsOn": ["a"]})),
    ]);
    assert_eq!(ids(&tickets_of(&document)), ["a", "b"]);
    assert_eq!(row_json(&document, "b")["waitsFor"], json!(["a"]));
}

#[test]
fn at_most_fifty_dependencies_are_kept() {
    let others: Vec<Value> = (0..60)
        .map(|n| ticket(&format!("t{n}"), json!({})))
        .collect();
    let all: Vec<_> = (0..60).map(|n| format!("t{n}")).collect();
    let got = waits(json!(all), others);
    assert_eq!(got.as_array().unwrap().len(), 50);
}

// ---------- epics (FR-2, FR-3, FR-5) ----------

fn progress_and_lane(epic_status: &str, children: &[&str], runs: Value) -> (Value, Value) {
    let mut tickets = vec![epic_entry("e", json!({ "status": epic_status }))];
    tickets.extend(
        children
            .iter()
            .enumerate()
            .map(|(n, status)| ticket(&format!("t{n}"), json!({"parent": "e", "status": status}))),
    );
    let line = json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": tickets,
                      "runs": runs});
    let row = serde_json::to_value(&epics_of(&read(&line.to_string()))[0]).unwrap();
    (row["progress"].clone(), row["lane"].clone())
}

#[test]
fn an_epic_is_over_when_all_its_tickets_are_done() {
    let none = json!([]);
    let done = |done: u32, total: u32| json!({"done": done, "total": total});
    assert_eq!(
        progress_and_lane("backlog", &["done", "done"], none.clone()),
        (done(2, 2), json!("done"))
    );
    assert_eq!(
        progress_and_lane("done", &["done", "backlog", "rejected"], none.clone()),
        (done(1, 2), json!("backlog"))
    );
    assert_eq!(
        progress_and_lane("backlog", &["rejected", "rejected"], none.clone()),
        (done(0, 0), json!("done"))
    );
    for (status, lane) in [
        ("done", "done"),
        ("rejected", "done"),
        ("backlog", "backlog"),
        ("parked", "backlog"),
    ] {
        assert_eq!(
            progress_and_lane(status, &[], none.clone()),
            (done(0, 0), json!(lane)),
            "{status}"
        );
    }
}

#[test]
fn the_run_of_a_grouped_epic_does_not_decide_its_lane() {
    for (state, running) in [("done", false), ("running", true)] {
        let runs = json!([{"project": {"root": ROOT}, "epic": {"id": "e"}, "state": state,
                           "running": running, "tickets": []}]);
        assert_eq!(
            progress_and_lane("backlog", &["backlog"], runs).1,
            json!("backlog"),
            "{state}"
        );
    }
}

#[test]
fn a_parent_that_is_no_listed_epic_is_no_epic() {
    let document = hello(vec![
        ticket("a", json!({"parent": "b"})),
        ticket("b", json!({"parent": "nothing"})),
        ticket("c", json!({"parent": 7})),
    ]);
    for id in ["a", "b", "c"] {
        assert!(row_json(&document, id).get("epic").is_none(), "{id}");
    }
}

#[test]
fn the_epics_of_the_backlog_go_by_key_number_then_id_and_over_ones_keep_their_order() {
    let document = hello(vec![
        epic_entry("late", json!({"key": "E-10"})),
        epic_entry("none-b", json!({})),
        epic_entry("over-z", json!({"status": "done", "key": "E-2"})),
        epic_entry("none-a", json!({})),
        epic_entry("early", json!({"key": "E-9"})),
        epic_entry("over-a", json!({"status": "done", "key": "E-1"})),
    ]);
    assert_eq!(
        epic_ids(&epics_of(&document)),
        ["early", "late", "none-a", "none-b", "over-z", "over-a"]
    );
}

/// One grouped feed holding the tickets of two projects, at `/w/a` and `/w/b`.
fn two_projects(a: Value, b: Value) -> Document {
    let at = |root: &str, mut ticket: Value| {
        ticket["project"] = json!({ "root": root });
        ticket
    };
    hello(vec![at("/w/a", a), at("/w/b", b)])
}

#[test]
fn a_parent_naming_an_epic_of_another_project_is_no_epic() {
    let document = two_projects(
        ticket("a", json!({"parent": "e"})),
        epic_entry("e", json!({})),
    );
    let members = [
        Member::new("p1", "app", "/w/a"),
        Member::new("p2", "other", "/w/b"),
    ];
    let rows = lane::ordered(lane::rows(&document, &members));
    assert_eq!(ids(&rows), ["a"]);
    assert!(rows[0].epic.is_none());
    let epics = epic::ordered(epic::rows(&document, &members));
    let shown = serde_json::to_value(&epics).unwrap();
    assert_eq!(shown[0]["progress"], json!({"done": 0, "total": 0}));
}

#[test]
fn the_epics_of_the_backlog_go_by_project_name_before_key_number() {
    let document = two_projects(
        epic_entry("zulu-epic", json!({"key": "E-1"})),
        epic_entry("alpha-epic", json!({"key": "E-9"})),
    );
    let members = [
        Member::new("p2", "Zulu", "/w/a"),
        Member::new("p1", "alpha", "/w/b"),
    ];
    assert_eq!(
        epic_ids(&epic::ordered(epic::rows(&document, &members))),
        ["alpha-epic", "zulu-epic"]
    );
}

#[test]
fn projects_of_both_kinds_list_the_ungrouped_first() {
    let older = read(
        &json!({"schema": "cohorte.watch-event/1", "type": "hello", "tickets": [
            {"project": {"root": "/w/old"}, "id": "old-2", "status": "backlog"},
            {"project": {"root": "/w/old"}, "id": "old-1", "status": "backlog"},
            {"project": {"root": "/w/old"}, "id": "old-epic", "status": "backlog", "type": "epic"},
        ]})
        .to_string(),
    );
    let newer = hello(vec![
        ticket("new", json!({"parent": null, "priority": "high"})),
        epic_entry("new-epic", json!({})),
        ticket("child", json!({"parent": "new-epic", "status": "validate"})),
    ]);
    let old = [Member::new("p2", "zulu", "/w/old")];
    let new = [member()];
    let mut rows = lane::rows(&newer, &new);
    rows.extend(lane::rows(&older, &old));
    // Other lanes keep today's order.
    assert_eq!(
        ids(&lane::ordered(rows)),
        ["child", "old-2", "old-1", "new"]
    );
    let mut epics = epic::rows(&newer, &new);
    epics.extend(epic::rows(&older, &old));
    assert_eq!(epic_ids(&epic::ordered(epics)), ["old-epic", "new-epic"]);
}

// ---------- the epic page ----------

fn page(list: &[Value], run: Option<&Value>, grouped: bool) -> CohorteEpicDetail {
    let list = json!({"schema": "cohorte.ticket-list/1", "tickets": list});
    epic::detail(&list, run, "p1", "e", grouped).expect("the epic")
}

fn child(id: &str, extra: Value) -> Value {
    ticket(id, {
        let mut extra = extra;
        extra["parent"] = json!("e");
        extra
    })
}

#[test]
fn the_page_has_the_record_of_the_epic() {
    let epic = epic_entry(
        "e",
        json!({"value": "Saves\r\nan hour", "requester": "Product", "priority": "high",
               "created": "2026-12-14"}),
    );
    let shown = serde_json::to_value(page(&[epic], None, true)).unwrap();
    assert_eq!(shown["value"], "Saves\nan hour");
    assert_eq!(shown["requester"], "Product");
    assert_eq!(shown["priority"], "high");
    assert_eq!(shown["createdAt"], 1_797_249_600_000u64);
    assert_eq!(shown["progress"], json!({"done": 0, "total": 0}));
}

#[test]
fn a_record_line_cohorte_does_not_give_is_absent() {
    let bad = [
        json!({}),
        json!({"value": "  ", "requester": "", "priority": null, "created": "soon"}),
        json!({"value": 1, "requester": ["a"], "priority": {}, "created": 7}),
    ];
    for extra in bad {
        let shown = page(&[epic_entry("e", extra.clone())], None, true);
        let shown = serde_json::to_value(shown).unwrap();
        for name in ["value", "requester", "priority", "createdAt"] {
            assert!(shown.get(name).is_none(), "{name} {extra}");
        }
    }
}

#[test]
fn the_texts_of_the_record_are_cut() {
    let long = "x".repeat(5_000);
    let epic = epic_entry(
        "e",
        json!({"value": long, "requester": long, "priority": long}),
    );
    let shown = page(&[epic], None, true);
    assert_eq!(shown.value.unwrap().len(), 4_000);
    assert_eq!(shown.requester.unwrap().len(), 200);
    assert_eq!(shown.priority.unwrap().len(), 40);
}

#[test]
fn the_pages_progress_and_keys_come_from_its_list() {
    let list = [
        epic_entry("e", json!({})),
        child("a", json!({"status": "done", "key": "K-1"})),
        child(
            "b",
            json!({"status": "building", "feature": {"phase": "done"}}),
        ),
        child(
            "c",
            json!({"status": "building", "feature": {"phase": "abandoned"}}),
        ),
        child("d", json!({"status": "rejected", "key": "k".repeat(60)})),
    ];
    let shown = page(&list, None, false);
    assert_eq!((shown.progress.done, shown.progress.total), (2, 3));
    assert_eq!(shown.tickets[0].key.as_deref(), Some("K-1"));
    assert!(shown.tickets[1].key.is_none());
}

#[test]
fn outside_the_run_a_grouped_page_follows_the_backlogs_order() {
    let list = [
        epic_entry("e", json!({})),
        child("low", json!({"priority": "low"})),
        child("waits", json!({"priority": "high", "dependsOn": ["low"]})),
        child("k10", json!({"key": "K-10"})),
        child("k9", json!({"key": "K-9"})),
        child("high", json!({"priority": "high"})),
        child("in-run", json!({"priority": "low"})),
    ];
    let order = |grouped: bool, run: Option<&Value>| -> Vec<String> {
        page(&list, run, grouped)
            .tickets
            .into_iter()
            .map(|t| t.id)
            .collect()
    };
    let run = json!({"run": {"order": ["in-run"], "tickets": []}});
    assert_eq!(
        order(true, Some(&run)),
        ["in-run", "high", "waits", "k9", "k10", "low"]
    );
    assert_eq!(
        order(true, None),
        ["high", "waits", "k9", "k10", "in-run", "low"]
    );
    assert_eq!(
        order(false, Some(&run)),
        ["in-run", "low", "waits", "k10", "k9", "high"]
    );
}

// ---------- the project's state ----------

#[test]
fn the_snapshot_says_which_project_is_grouped_and_the_page_follows_it() {
    use crate::cohorte::testutil::*;
    use crate::cohorte::{GroupKey, Hub};
    use std::collections::BTreeMap;

    for (line, grouped) in [
        (FIXTURE.trim().to_string(), Some(true)),
        (crate::cohorte::testutil::hello(ROOT, &["a"]), None),
    ] {
        let feed = FakeCohorte::new("backlog-feed", SERVE);
        feed.set_hello(&line);
        let launch = feed.launch();
        let hub = Hub::new(
            Box::new(move |_| launch.clone()),
            Box::new(|_| {}),
            patient_timing(),
        );
        hub.apply(
            BTreeMap::from([(GroupKey::new(None, None), vec![member()])]),
            Vec::new(),
        );
        eventually(|| !hub.snapshot().tickets.is_empty());
        let state = serde_json::to_value(&hub.snapshot().projects[0]).unwrap();
        assert_eq!(
            state.get("grouped").and_then(Value::as_bool),
            grouped,
            "{state}"
        );
        if grouped.is_some() {
            let (_, seen) = hub.locate_epic("p1", "billing").expect("the epic");
            assert!(seen.grouped && seen.has_run);
        }
        hub.stop_all();
    }
}
