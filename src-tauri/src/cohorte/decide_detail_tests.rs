use crate::cohorte::changes::parse_more;
use serde_json::{json, Value};

const RESERVATIONS: &str = include_str!("fixtures/v1.16.0/ticket-detail-reservations.json");
const READY: &str = include_str!("fixtures/v1.16.0/ticket-detail-ready.synthetic.json");
const OUT_OF_REACH: &str =
    include_str!("fixtures/v1.16.0/ticket-detail-out-of-reach.synthetic.json");
const RED: &str = include_str!("fixtures/v1.16.0/ticket-detail-red.synthetic.json");
// Written by Cohorte 1.16.0; only the worktree path was changed.
const REAL_READY: &str = include_str!("fixtures/v1.16.0/ticket-detail-ready.json");
const REAL_OUT_OF_REACH: &str = include_str!("fixtures/v1.16.0/ticket-detail-out-of-reach.json");
const REAL_RED: &str = include_str!("fixtures/v1.16.0/ticket-detail-red.json");
const AT: u64 = 1_798_624_800_000; // 2026-12-30T10:00:00Z

fn more(answer: &str) -> Value {
    serde_json::to_value(parse_more(answer.as_bytes())).unwrap()
}

fn answer_with(name: &str, part: Value) -> Value {
    let mut detail = serde_json::Map::new();
    detail.insert(name.into(), part);
    json!({"schema": "cohorte.ticket-detail/1", "detail": detail})
}

fn decide_of(part: Value) -> Value {
    more(&answer_with("decide", part).to_string())["decide"].clone()
}

fn red_of(part: Value) -> Value {
    red_in(json!("pr"), part)
}

/// The red checks of a feature in `phase`.
fn red_in(phase: Value, part: Value) -> Value {
    let mut answer = answer_with("red", part);
    answer["feature"] = json!({"phase": phase});
    more(&answer.to_string())["red"].clone()
}

fn criteria(total: Value, open: Value, proven: Value) -> Value {
    decide_of(json!({
        "criteria": {"total": total, "open": open},
        "proven": {"n": proven, "ids": ["C1", "C2", "C3"], "by": ["tests"]},
        "unproven": [{"text": "a"}, {"text": "b"}],
    }))
}

fn counts(decide: &Value) -> [u64; 4] {
    ["total", "notProven", "proven", "unknown"].map(|k| decide["criteria"][k].as_u64().unwrap())
}

fn empty_criteria() -> Value {
    json!({"total": 0, "notProven": 0, "proven": 0, "unknown": 0,
           "open": [], "provenIds": [], "provenBy": []})
}

#[test]
fn the_real_stop_on_an_open_point_reads_into_the_contract_shape() {
    let more = more(RESERVATIONS);
    assert!(more.get("red").is_none() && more.get("changes").is_none());
    assert_eq!(
        more["decide"],
        json!({
            "since": 1_798_625_082_803_u64,
            "points": [{
                "kind": "ambiguity",
                "where": "core",
                "what": "how Cohorte marks a file whose lines it did not count in the --detail answer",
                "needs": "a real `ticket show --detail` answer with an uncounted file, or your ok on reading a null or missing figure (or an `uncounted: true` flag) as not counted",
            }],
            "items": [],
            "criteria": empty_criteria(),
            "choices": [],
            "costUsd": 4.319,
        })
    );
}

#[test]
fn the_real_ready_ticket_reads_into_the_contract_shape() {
    let more = more(REAL_READY);
    assert!(more.get("red").is_none());
    assert_eq!(
        more["decide"],
        json!({
            "since": 1_798_629_157_173_u64,
            "ready": true,
            "points": [],
            "items": [],
            "criteria": {
                "total": 2, "notProven": 1, "proven": 1, "unknown": 0,
                "open": [{"text": "C2 a runtime check", "why": "the smoke check did not run"}],
                "provenIds": [{"id": "C1", "text": "export works"}],
                "provenBy": ["review"],
            },
            "choices": [{"question": "Which validation library?", "chosen": "zod",
                         "why": "the spec settles it"}],
            "smallChoices": 1,
            "leftAside": {"counts": [{"severity": "LOW", "n": 1}], "first": "Naming"},
            "costUsd": 1.35,
            "workMs": 10_521,
            "waitedMs": 1_015,
        })
    );
}

#[test]
fn the_real_stop_on_an_item_no_stage_can_do_reads_into_the_contract_shape() {
    let more = more(REAL_OUT_OF_REACH);
    assert!(more.get("red").is_none());
    assert_eq!(
        more["decide"],
        json!({
            "since": 1_798_628_814_624_u64,
            "points": [],
            "items": [{
                "item": "The reading of a ticket ready to ship, a stop on items and red checks is checked only against fixtures written from the schema",
                "why": "No real ticket in those states has been observed",
                "needs": "A real `cohorte ticket show <id> --detail --json` answer for each of the three states",
            }],
            "criteria": empty_criteria(),
            "choices": [],
            "leftAside": {
                "counts": [{"severity": "MEDIUM", "n": 2}, {"severity": "LOW", "n": 5}],
                "first": "When a successful detailed read still has decide.since !== ask.since, the tab says *Reading what there is to decide…* although nothing is being read. This can persist for a lost or permission ask, whose since comes from the waiting entry (src-tauri/src/cohorte/detail.rs:482-503) while decide.since is checkpoint.openedAt.",
            },
            "costUsd": 6.6259,
        })
    );
}

#[test]
fn a_ticket_ready_to_ship_reads_every_field() {
    assert_eq!(
        more(READY)["decide"],
        json!({
            "since": AT,
            "ready": true,
            "points": [],
            "items": [],
            "criteria": {
                "total": 5, "notProven": 2, "proven": 3, "unknown": 0,
                "open": [{"text": "Large lists stay fast", "why": "no test", "deferred": true}],
                "provenIds": [
                    {"id": "C1", "text": "The file opens in a spreadsheet"},
                    {"id": "C2", "text": "An empty list exports the headers"},
                    {"id": "C9"},
                ],
                "provenBy": ["tests", "review"],
            },
            "choices": [{"question": "Which separator?", "chosen": "Comma", "why": "the default"}],
            "smallChoices": 4,
            "leftAside": {"counts": [{"severity": "LOW", "n": 2}], "first": "A name is unclear"},
            "costUsd": 6.5,
            "workMs": 600_000,
            "waitedMs": 120_000,
        })
    );
}

#[test]
fn items_no_stage_can_do_and_what_could_not_be_read() {
    let decide = more(OUT_OF_REACH)["decide"].clone();
    assert_eq!(
        decide["items"],
        json!([
            {"item": "Sign the installer", "why": "no certificate", "needs": "a certificate"},
            {"item": "Try it on a phone", "why": "no device"},
        ])
    );
    assert_eq!(decide["unread"], "the review's report could not be read");
    assert_eq!(decide["criteria"], empty_criteria());
    assert!(decide.get("ready").is_none() && decide.get("leftAside").is_none());
    assert!(decide.get("workMs").is_none() && decide.get("waitedMs").is_none());
}

#[test]
fn counts_that_do_not_add_up_go_to_unknown() {
    for (given, read) in [
        ((json!(10), json!(2), json!(3)), [10, 2, 3, 5]),
        ((json!(3), json!(2), json!(3)), [3, 2, 1, 0]),
        ((json!(1), json!(9), json!(9)), [1, 1, 0, 0]),
        ((json!(4), json!(null), json!("3")), [4, 0, 0, 4]),
        ((json!(null), json!(2), json!(3)), [0, 0, 0, 0]),
        ((json!(4), json!(-1), json!(1.5)), [4, 0, 0, 4]),
    ] {
        let (total, open, proven) = given;
        let decide = criteria(total.clone(), open.clone(), proven.clone());
        assert_eq!(counts(&decide), read, "{total} {open} {proven}");
        // Never more described or named than counted.
        let listed = |k: &str| decide["criteria"][k].as_array().unwrap().len() as u64;
        assert!(listed("open") <= read[1] && listed("provenIds") <= read[2]);
    }
}

#[test]
fn what_could_not_be_read_never_counts_as_proven() {
    let decide = decide_of(json!({"criteria": {"total": 3, "open": 0}, "unread": "no report"}));
    assert_eq!(counts(&decide), [3, 0, 0, 3]);
}

#[test]
fn a_decide_or_a_red_that_is_not_an_object_is_absent() {
    for part in [json!(null), json!("x"), json!(1), json!([]), json!(true)] {
        assert_eq!(decide_of(part.clone()), Value::Null, "{part}");
        assert_eq!(red_of(part.clone()), Value::Null, "{part}");
    }
    for answer in [
        json!({"schema": "cohorte.ticket-detail/1", "detail": {}}),
        // 1.15 ignores `--detail`.
        json!({"schema": "cohorte.ticket-show/1", "detail": {"decide": {}, "red": {"pr": 1}}}),
        json!({"schema": "cohorte.ticket-detail/2", "detail": {"decide": {}, "red": {"pr": 1}}}),
    ] {
        assert_eq!(more(&answer.to_string()), json!({}), "{answer}");
    }
}

#[test]
fn a_part_that_is_missing_or_of_the_wrong_type_is_left_out() {
    let bare = json!({"points": [], "items": [], "criteria": empty_criteria(), "choices": []});
    assert_eq!(decide_of(json!({})), bare);
    for wrong in [json!(null), json!(7), json!("x"), json!({"a": 1})] {
        let decide = decide_of(json!({
            "kind": wrong, "points": wrong, "items": wrong, "unproven": wrong,
            "criteria": wrong, "proven": wrong, "findings": wrong, "decided": wrong,
            "time": wrong, "unread": if wrong.is_string() { json!(3) } else { wrong.clone() },
        }));
        assert_eq!(decide, bare, "{wrong}");
    }
    let entries = decide_of(json!({
        "points": [{}, "x", {"what": ""}, {"what": "kept", "kind": 1, "needs": null}],
        "items": [{"why": "no item"}, {"item": "kept", "why": []}],
        "decided": {"choices": [{"question": "q"}, {"chosen": "c"},
                                {"question": "q", "chosen": "c", "why": 2}], "steps": -1},
        "time": {"workMs": "1", "waitedMs": -5},
        "findings": {"counts": [{"severity": "low"}, {"n": 1}, {"severity": "high", "n": 1}],
                     "first": ""},
    }));
    assert_eq!(entries["points"], json!([{"what": "kept"}]));
    assert_eq!(entries["items"], json!([{"item": "kept"}]));
    assert_eq!(
        entries["choices"],
        json!([{"question": "q", "chosen": "c"}])
    );
    assert!(entries.get("smallChoices").is_none() && entries.get("workMs").is_none());
    assert!(entries.get("waitedMs").is_none());
    assert_eq!(
        entries["leftAside"],
        json!({"counts": [{"severity": "high", "n": 1}]})
    );
    // Without its counts, what was left aside is not said at all.
    assert!(decide_of(json!({"findings": {"first": "a"}}))
        .get("leftAside")
        .is_none());
}

#[test]
fn texts_and_lists_are_cut_to_the_limits_and_said_so() {
    let whole = decide_of(json!({"unread": "x".repeat(4_000)}));
    assert!(whole.get("cut").is_none());
    let long = decide_of(json!({"unread": "x".repeat(4_001)}));
    assert_eq!(long["unread"].as_str().unwrap().len(), 4_000);
    assert_eq!(long["cut"], true);
    let many: Vec<_> = (0..101).map(|i| json!({"what": format!("p{i}")})).collect();
    let many = decide_of(json!({"points": many}));
    assert_eq!(many["points"].as_array().unwrap().len(), 100);
    assert_eq!(many["cut"], true);
}

#[test]
fn hostile_text_is_plain_and_keeps_its_lines() {
    let decide = decide_of(json!({"points": [{"what": "a\u{1b}\u{202e}b\r\n<b>c</b>"}]}));
    assert_eq!(decide["points"][0]["what"], "ab\n<b>c</b>");
}

// ---------- red checks ----------

#[test]
fn red_checks_read_into_the_contract_shape() {
    let more = more(RED);
    assert!(more.get("decide").is_none());
    assert_eq!(
        more["red"],
        json!({
            "pr": 352,
            "failed": [
                {"name": "test (ubuntu)", "tookMs": 92_000,
                 "errors": ["error[E0425]: cannot find value `x`"]},
                {"name": "lint", "errors": [], "why": "no log was published"},
            ],
            "other": [{"name": "deploy", "conclusion": "SKIPPED"}],
            "passed": 3,
            "repair": "start",
            "note": "Cohorte can repair these.",
        })
    );
}

#[test]
fn the_real_red_checks_read_into_the_contract_shape() {
    let more = more(REAL_RED);
    assert!(more.get("decide").is_none());
    // Its `why`, `note` and `tookMs` are empty or null: left out, not sent empty.
    assert_eq!(
        more["red"],
        json!({
            "pr": 7,
            "failed": [{"name": "test", "errors": ["error: boom"]}],
            "other": [],
            "passed": 0,
            "repair": "start",
        })
    );
}

#[test]
fn each_next_is_a_repair_and_a_new_one_is_unknown() {
    for word in [
        "start",
        "ask",
        "off",
        "other",
        "gone",
        "unpushed",
        "late",
        "elsewhere",
    ] {
        assert_eq!(red_of(json!({"pr": 1, "next": word}))["repair"], word);
    }
    for next in [json!("later"), json!(null), json!(3)] {
        assert_eq!(red_of(json!({"pr": 1, "next": next}))["repair"], "unknown");
    }
    assert_eq!(red_of(json!({"pr": 1}))["repair"], "unknown");
}

#[test]
fn start_is_a_repair_only_on_a_pull_request() {
    let start = json!({"pr": 1, "next": "start"});
    // At checkpoint 2 the repair is *Continue*.
    assert_eq!(red_in(json!("cp2"), start.clone())["repair"], "ask");
    for phase in [json!("cp3"), json!("autopilot"), json!(null), json!(3)] {
        let red = red_in(phase.clone(), start.clone());
        assert_eq!(red["repair"], "unknown", "{phase}");
    }
    // With no feature at all.
    assert_eq!(
        more(&answer_with("red", start).to_string())["red"]["repair"],
        "unknown"
    );
    // The other words do not depend on the phase.
    let off = json!({"pr": 1, "next": "off"});
    assert_eq!(red_in(json!("cp2"), off)["repair"], "off");
}

#[test]
fn red_checks_without_a_pull_request_number_are_absent() {
    for pr in [json!(null), json!("352"), json!(-1)] {
        assert_eq!(red_of(json!({"pr": pr, "next": "start"})), Value::Null);
    }
    assert_eq!(
        red_of(json!({"pr": 2, "failed": "x", "other": 1, "passed": null, "note": 4})),
        json!({"pr": 2, "failed": [], "other": [], "repair": "unknown"})
    );
}

#[test]
fn errors_and_notes_are_cut_to_their_limits() {
    let errors: Vec<_> = (0..21).map(|_| "e".repeat(1_001)).collect();
    let red = red_of(json!({
        "pr": 1,
        "failed": [{"errors": []}, {"name": "j\u{202e}", "errors": errors, "tookMs": "1"}],
        "other": [{"conclusion": "x"}, {"name": "o"}],
        "note": "n".repeat(1_001),
    }));
    let job = &red["failed"][0];
    assert_eq!(
        (red["failed"].as_array().unwrap().len(), &job["name"]),
        (1, &json!("j"))
    );
    assert!(job.get("tookMs").is_none());
    assert_eq!(job["errors"].as_array().unwrap().len(), 20);
    assert_eq!(job["errors"][0].as_str().unwrap().len(), 1_000);
    assert_eq!(red["other"], json!([{"name": "o", "conclusion": ""}]));
    assert_eq!(red["note"].as_str().unwrap().len(), 1_000);
    assert_eq!(red["cut"], true);
}
