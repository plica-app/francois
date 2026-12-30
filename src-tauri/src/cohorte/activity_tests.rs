use crate::cohorte::changes::parse_more;
use serde_json::{json, Value};

const READY: &str = include_str!("fixtures/v1.16.0/ticket-detail-ready.json");
const RUNNING: &str = include_str!("fixtures/v1.16.0/ticket-detail.json");

fn more_of(answer: &Value) -> Value {
    serde_json::to_value(parse_more(answer.to_string().as_bytes())).unwrap()
}

fn answer(stages: Value, detail: Value) -> Value {
    let mut detail = detail;
    if detail.is_null() {
        detail = json!({});
    }
    json!({"schema": "cohorte.ticket-detail/1", "feature": {"stages": stages}, "detail": detail})
}

fn activity_of(stages: Value) -> Value {
    more_of(&answer(stages, Value::Null))["activity"].clone()
}

fn runs_of(stages: Value) -> Vec<Value> {
    activity_of(stages)["runs"].as_array().unwrap().clone()
}

fn stage(extra: Value) -> Value {
    let mut stage = json!({"stage": "build", "runId": "r1", "status": "done"});
    for (key, value) in extra.as_object().unwrap() {
        stage[key] = value.clone();
    }
    stage
}

fn run_of(extra: Value) -> Value {
    runs_of(json!([stage(extra)]))[0].clone()
}

fn finding(severity: Value, place: Value, problem: Value) -> Value {
    json!({"severity": severity, "where": place, "problem": problem})
}

fn findings_of(findings: Value) -> Value {
    let detail = json!({"findings": findings});
    more_of(&answer(json!([]), detail))["activity"].clone()
}

#[test]
fn the_real_answer_reads_into_the_contract_shape() {
    let value: Value = serde_json::from_str(READY).unwrap();
    let activity = more_of(&value)["activity"].clone();
    let runs = activity["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 6);
    assert_eq!(
        runs[1],
        json!({"id": "bd89f11b", "stage": "review", "state": "done", "model": "sonnet",
               "verdict": "REVISE", "startedAt": 1_798_629_147_118u64,
               "endedAt": 1_798_629_149_157u64, "costUsd": 0.3})
    );
    assert!(runs[2].get("costUsd").is_none());
    assert_eq!(runs[2]["state"], "failed");
    assert_eq!(
        runs[3]["note"],
        "run again after continue at CP2 (same model)"
    );
    assert_eq!(
        activity["findings"],
        json!([{"severity": "LOW", "where": "api/x.ts:9", "problem": "naming"}])
    );
    assert_eq!(activity["leftAside"], json!([]));
    assert!(activity.get("cut").is_none());
}

#[test]
fn a_taken_ticket_with_no_run_yet_still_has_an_activity() {
    let value: Value = serde_json::from_str(RUNNING).unwrap();
    assert_eq!(
        more_of(&value)["activity"],
        json!({"runs": [], "findings": [], "leftAside": []})
    );
}

#[test]
fn activity_is_absent_without_a_detail_and_a_feature_object() {
    let base = "cohorte.ticket-detail/1";
    for value in [
        json!({"schema": base, "detail": {}}),
        json!({"schema": base, "detail": {}, "feature": null}),
        json!({"schema": base, "detail": {}, "feature": "f"}),
        json!({"schema": base, "feature": {}}),
        json!({"schema": base, "feature": {}, "detail": []}),
        // 1.15 ignores `--detail`.
        json!({"schema": "cohorte.ticket-show/1", "feature": {}, "detail": {}}),
        json!({"schema": "cohorte.ticket-detail/2", "feature": {}, "detail": {}}),
    ] {
        assert!(more_of(&value).get("activity").is_none(), "{value}");
    }
}

#[test]
fn each_field_of_a_run_is_left_out_when_missing_null_or_of_the_wrong_type() {
    let bare = json!({"id": "r1", "stage": "build", "state": "done"});
    for extra in [
        json!({}),
        json!({"model": null, "verdict": null, "note": null, "startedAt": null,
               "endedAt": null, "costUsd": null}),
        json!({"model": 1, "verdict": [], "note": {}, "startedAt": 5,
               "endedAt": "soon", "costUsd": "0.5"}),
        json!({"model": "", "note": " ", "costUsd": -1}),
    ] {
        assert_eq!(run_of(extra.clone()), bare, "{extra}");
    }
    // A figure that is published is kept, 0 included.
    assert_eq!(run_of(json!({"costUsd": 0}))["costUsd"], 0.0);
}

#[test]
fn a_run_without_an_id_or_a_stage_is_left_out() {
    let stages = json!([
        {"stage": "build", "status": "done"},
        {"runId": "r", "status": "done"},
        {"stage": 1, "runId": "r"},
        {"stage": "build", "runId": null},
        "build",
        null,
    ]);
    assert!(runs_of(stages).is_empty());
    for stages in [json!(null), json!("x"), json!({})] {
        assert!(runs_of(stages).is_empty());
    }
}

#[test]
fn the_state_is_cohortes_or_unknown() {
    for state in ["running", "done", "failed", "stopped"] {
        assert_eq!(run_of(json!({"status": state}))["state"], state);
    }
    for state in [json!("paused"), json!(null), json!(3)] {
        assert_eq!(run_of(json!({"status": state}))["state"], "unknown");
    }
}

#[test]
fn a_merge_of_the_default_branch_is_left_out() {
    let runs = runs_of(json!([
        stage(json!({"stage": "sync", "runId": "s"})),
        stage(json!({"stage": "ship", "runId": "p"})),
    ]));
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["stage"], "ship");
}

#[test]
fn only_the_200_newest_runs_are_kept_oldest_first() {
    let stages: Vec<_> = (0..201)
        .map(|i| stage(json!({"runId": format!("r{i}")})))
        .collect();
    let activity = activity_of(json!(stages));
    let runs = activity["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 200);
    assert_eq!(runs[0]["id"], "r1");
    assert_eq!(runs[199]["id"], "r200");
    assert_eq!(activity["cut"], true);
    // A left-out sync is no cut.
    let syncs = json!([stage(json!({"stage": "sync"}))]);
    assert!(activity_of(syncs).get("cut").is_none());
}

#[test]
fn long_texts_of_a_run_are_shortened_and_said() {
    for (field, key, max) in [
        ("runId", "id", 200),
        ("stage", "stage", 40),
        ("model", "model", 40),
        ("verdict", "verdict", 40),
        ("note", "note", 300),
    ] {
        let activity = activity_of(json!([stage(json!({ field: "x".repeat(max + 1) }))]));
        let value = activity["runs"][0][key].as_str().unwrap();
        assert_eq!(value.len(), max, "{key}");
        assert_eq!(activity["cut"], true, "{key}");
        let exact = activity_of(json!([stage(json!({ field: "x".repeat(max) }))]));
        assert!(exact.get("cut").is_none(), "{key}");
    }
}

#[test]
fn a_note_is_one_clean_line() {
    let note = "\x1b[31mred\x1b[0m\nnext\u{202e}\x07";
    assert_eq!(run_of(json!({ "note": note }))["note"], "red next");
}

#[test]
fn findings_keep_their_lines_and_lose_what_hides() {
    let activity = findings_of(json!([finding(
        json!("MEDIUM"),
        json!("a.rs:1\n"),
        json!("\x1b[1mone\r\ntwo\u{2066}")
    )]));
    assert_eq!(
        activity["findings"],
        json!([{"severity": "MEDIUM", "where": "a.rs:1", "problem": "one\ntwo"}])
    );
}

#[test]
fn a_finding_needs_a_severity_and_a_problem_but_not_a_place() {
    let activity = findings_of(json!([
        finding(json!("LOW"), json!(null), json!("kept")),
        finding(json!("LOW"), json!(2), json!("kept too")),
        finding(json!(null), json!("a"), json!("x")),
        finding(json!("LOW"), json!("a"), json!(" ")),
        finding(json!("LOW"), json!("a"), json!(4)),
        "text",
    ]));
    assert_eq!(
        activity["findings"],
        json!([{"severity": "LOW", "problem": "kept"}, {"severity": "LOW", "problem": "kept too"}])
    );
    for wrong in [json!(null), json!("x"), json!({})] {
        assert_eq!(findings_of(wrong)["findings"], json!([]));
    }
}

#[test]
fn what_was_left_aside_is_read_the_same_way() {
    let detail = json!({"deferred": [finding(json!("LOW"), json!("b"), json!("later"))]});
    let activity = more_of(&answer(json!([]), detail))["activity"].clone();
    assert_eq!(
        activity["leftAside"],
        json!([{"severity": "LOW", "where": "b", "problem": "later"}])
    );
}

#[test]
fn findings_past_their_limits_are_cut_and_said() {
    let many: Vec<_> = (0..101)
        .map(|i| finding(json!("LOW"), json!("a"), json!(format!("p{i}"))))
        .collect();
    for key in ["findings", "deferred"] {
        let detail = json!({ key: many });
        let activity = more_of(&answer(json!([]), detail))["activity"].clone();
        let shown = if key == "deferred" {
            "leftAside"
        } else {
            "findings"
        };
        assert_eq!(activity[shown].as_array().unwrap().len(), 100);
        assert_eq!(activity[shown][0]["problem"], "p0");
        assert_eq!(activity["cut"], true);
    }
    for (field, max) in [("severity", 40), ("where", 1000), ("problem", 4000)] {
        let mut long = finding(json!("LOW"), json!("a"), json!("p"));
        long[field] = json!("x".repeat(max + 1));
        let activity = findings_of(json!([long]));
        assert_eq!(activity["findings"][0][field].as_str().unwrap().len(), max);
        assert_eq!(activity["cut"], true, "{field}");
    }
}
