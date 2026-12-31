use super::*;
use crate::cohorte::CohorteAsk;
use serde_json::{json, Value};
use CohorteLineId as Id;
use CohorteLineState as State;

const CP1: &str = include_str!("fixtures/v1.0.1/status-cp1.json");
const CP2: &str = include_str!("fixtures/v1.0.1/status-cp2-answer-at-terminal.json");
const FRAMING: &str = include_str!("fixtures/v1.0.1/status-framing.json");
const QUESTION: &str = include_str!("fixtures/v1.0.1/status-question.synthetic.json");
const MERGED: &str = include_str!("fixtures/v1.0.1/status-pr-merged.synthetic.json");
const SHOW: &str = include_str!("fixtures/v1.0.1/ticket-show.synthetic.json");

fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn detail(text: &str) -> CohorteTicketDetail {
    read_detail(&value(text), "p1", "asked", false)
}

fn line(d: &CohorteTicketDetail, id: Id) -> &CohorteFlowLine {
    d.flow.iter().find(|l| l.id == id).expect("a line")
}

#[test]
fn a_plan_waiting_for_approval_is_read_whole() {
    let d = detail(CP1);
    assert_eq!(d.current, Some(Id::Checkpoint1));
    assert_eq!(d.state, "cp1");
    let ask = d.ask.as_ref().unwrap();
    assert_eq!(ask.kind, CohorteAsk::Checkpoint);
    assert_eq!(ask.line, Some(Id::Checkpoint1));
    assert_eq!(ask.checkpoint, Some(1));
    assert_eq!(ask.reason.as_deref(), Some("the plan is ready"));
    assert!(ask.since.is_some() && ask.questions.is_empty());
    let plan = d.plan.as_ref().unwrap();
    assert_eq!(plan.summary, "An export endpoint and a button.");
    assert_eq!(plan.criteria[0].id, "C1");
    assert_eq!(plan.surfaces[0].tasks, ["endpoint"]);
    assert_eq!(plan.assumptions, ["UTF-8"]);
    assert_eq!(plan.contract.as_deref(), Some("GET /export.csv"));
    assert_eq!(line(&d, Id::Plan).state, State::Done);
    assert_eq!(d.branch.as_deref(), Some("feature/export-csv"));
    // Empty texts and Cohorte's "?" are not facts.
    assert_eq!((d.value, d.size, d.requester), (None, None, None));
    assert_eq!(d.cost_usd, Some(0.0));
}

#[test]
fn checkpoint_2_after_a_stopped_fix() {
    let d = detail(CP2);
    assert_eq!(d.current, Some(Id::Checkpoint2));
    assert_eq!(line(&d, Id::Checkpoint1).state, State::Done);
    assert!(line(&d, Id::Checkpoint1).ended_at.is_some());
    assert_eq!(line(&d, Id::Build).state, State::Done);
    assert_eq!(line(&d, Id::Review).state, State::Failed);
    assert_eq!(line(&d, Id::Checkpoint2).state, State::Waiting);
    assert_eq!(line(&d, Id::Verify).state, State::Todo);
    assert_eq!(line(&d, Id::Review).cost_usd, Some(0.3));
    assert_eq!(d.rounds, Some(1));
    assert!(d.ask.unwrap().reason.unwrap().starts_with("fix asks:"));
}

#[test]
fn a_busy_lead_runs_and_a_waiting_one_asks() {
    let d = detail(FRAMING);
    assert_eq!(d.current, Some(Id::Plan));
    assert_eq!(line(&d, Id::Plan).state, State::Running);
    assert_eq!(d.ask, None);

    let mut waiting = value(FRAMING);
    waiting["feature"]["driver"] = Value::Null;
    let d = read_detail(&waiting, "p1", "export-csv", false);
    assert_eq!(line(&d, Id::Plan).state, State::Waiting);
    let ask = d.ask.unwrap();
    assert_eq!(ask.kind, CohorteAsk::Lead);
    assert_eq!(ask.reason.as_deref(), Some("the lead waits for your reply"));
    assert_eq!((ask.since, ask.checkpoint), (None, None));
}

#[test]
fn questions_come_from_the_waiting_entries() {
    let d = detail(QUESTION);
    let ask = d.ask.unwrap();
    assert_eq!(ask.kind, CohorteAsk::Question);
    assert_eq!(ask.checkpoint, Some(2));
    assert_eq!(
        ask.questions,
        [CohorteQuestion {
            question: "Which auth provider?".into(),
            options: vec!["OIDC".into(), "Password".into()],
        }]
    );
    assert_eq!(d.criteria, ["can sign in"]);
    assert_eq!(d.plan, None);
}

#[test]
fn a_permission_shows_what_is_asked_and_offers_the_terminal() {
    let mut asked = value(QUESTION);
    asked["waiting"] = json!([{"kind": "permission", "run": "r1", "what": "Bash: npm publish"}]);
    let d = read_detail(&asked, "p1", "add-login", false);
    let ask = d.ask.as_ref().unwrap();
    assert_eq!(ask.kind, CohorteAsk::Permission);
    assert_eq!(ask.reason.as_deref(), Some("Bash: npm publish"));
    assert_eq!((ask.checkpoint, ask.questions.len()), (None, 0));
    assert_eq!(d.decisions[0], CohorteDecision::Answer);
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["ask"]["kind"], "permission");
    assert_eq!(json["decisions"], json!(["answer", "reframe", "abandon"]));
    assert!(json.get("terminal").is_none());
}

#[test]
fn the_captured_answers_give_their_decisions() {
    use CohorteDecision as D;
    assert_eq!(detail(CP1).decisions, [D::Abandon]);
    assert_eq!(detail(CP2).decisions, [D::Answer, D::Reframe, D::Abandon]);
    // A live driver and a running drive: nothing is asked, nothing to decide.
    assert_eq!(detail(FRAMING).decisions, []);
    assert_eq!(detail(SHOW).decisions, [D::Validate, D::Reject]);
    assert_eq!(detail(MERGED).decisions, []);
    assert_eq!(detail(LOST).decisions, [D::TakeOver]);
}

#[test]
fn a_merged_pull_request_with_no_stages() {
    let d = detail(MERGED);
    assert_eq!((d.current, d.ask.as_ref()), (None, None));
    assert_eq!(line(&d, Id::Merge).state, State::Done);
    assert_eq!(line(&d, Id::Ship).state, State::Done);
    for id in [Id::Plan, Id::Build, Id::Review, Id::Verify] {
        assert_eq!(line(&d, id).state, State::Unknown, "{id:?}");
    }
    assert_eq!(
        d.pr,
        Some(CohortePullRequest {
            number: 7,
            state: Some("MERGED".into()),
            checks: Some("passing".into()),
        })
    );
    assert_eq!(d.size.as_deref(), Some("S"));
}

#[test]
fn a_ticket_nobody_took_has_its_need_and_no_feature_facts() {
    let d = detail(SHOW);
    assert_eq!(d.current, Some(Id::Ticket));
    assert_eq!(d.state, "validate");
    let ask = d.ask.as_ref().unwrap();
    assert_eq!(ask.kind, CohorteAsk::Validate);
    assert_eq!((ask.line, ask.reason.as_ref()), (Some(Id::Ticket), None));
    assert_eq!(
        d.need.as_deref(),
        Some("A user who forgot it is locked out\nThey call support")
    );
    // The bad entry is skipped.
    assert_eq!(d.criteria, ["a reset link is emailed"]);
    assert_eq!(d.depends_on, ["add-login"]);
    assert_eq!(d.requester.as_deref(), Some("Product"));
    // A bare date reads as that day's noon, UTC.
    assert_eq!(d.created_at, Some(1_797_249_600_000));
    assert!(d.branch.is_none() && d.cost_usd.is_none() && d.pr.is_none());
}

#[test]
fn an_unknown_phase_and_stage_are_never_guessed() {
    let mut odd = value(CP2);
    odd["feature"]["phase"] = json!("acceptance");
    odd["feature"]["checkpoint"] = Value::Null;
    odd["rest"] = Value::Null;
    let d = read_detail(&odd, "p1", "export-csv", false);
    assert_eq!((d.current, d.ask.as_ref()), (None, None));
    assert_eq!(d.state, "acceptance");

    odd["feature"]["phase"] = json!("autopilot");
    odd["feature"]["stages"] = json!([{"stage": "dance", "status": "done"}, 4, {}]);
    let d = read_detail(&odd, "p1", "export-csv", false);
    assert_eq!(d.current, None);
    assert_eq!(line(&d, Id::Build).state, State::Unknown);
}

#[test]
fn a_failure_falls_back_to_the_error_text() {
    let mut failed = value(CP2);
    failed["feature"]["phase"] = json!("failed");
    failed["feature"]["checkpoint"] = Value::Null;
    failed["feature"]["error"] = json!("the build broke");
    failed["rest"] = Value::Null;
    let d = read_detail(&failed, "p1", "export-csv", false);
    let ask = d.ask.as_ref().unwrap();
    assert_eq!(ask.kind, CohorteAsk::Failed);
    assert_eq!(ask.line, Some(Id::Review));
    assert_eq!(ask.reason.as_deref(), Some("the build broke"));
    assert_eq!(line(&d, Id::Review).state, State::Failed);
}

#[test]
fn every_string_is_stripped_and_cut() {
    let mut hostile = value(QUESTION);
    hostile["ticket"]["title"] = json!(format!("a\u{1b}\u{202e}\nb{}", "x".repeat(400)));
    hostile["ticket"]["need"] = json!("one\r\n\ttwo\u{0}\u{2066}");
    hostile["feature"]["checkpoint"]["reason"] = json!("r".repeat(3_000));
    let options: Vec<_> = (0..30).map(|_| json!({"label": "o".repeat(400)})).collect();
    hostile["waiting"][0]["questions"][0] =
        json!({"question": "q".repeat(2_000), "options": options});
    let d = read_detail(&hostile, "p1", "add-login", false);
    assert!(d.title.starts_with("a bx"));
    assert_eq!(d.title.chars().count(), 200);
    assert_eq!(d.need.as_deref(), Some("one\n    two"));
    let ask = d.ask.unwrap();
    assert_eq!(ask.reason.unwrap().len(), 2_000);
    assert_eq!(ask.questions[0].question.len(), 1_000);
    assert_eq!(ask.questions[0].options.len(), 20);
    assert_eq!(ask.questions[0].options[0].len(), 300);
}

const LOST: &str = include_str!("fixtures/v1.9.0/status-lost.synthetic.json");

#[test]
fn a_lost_ticket_is_known_from_the_answers_wait_or_from_the_feed() {
    let d = detail(LOST);
    let ask = d.ask.as_ref().unwrap();
    assert_eq!(ask.kind, CohorteAsk::Lost);
    assert_eq!(ask.line, Some(Id::Build));
    assert_eq!(
        ask.reason.as_deref(),
        Some("The process driving this ticket is gone")
    );
    assert!(ask.since.is_some() && ask.questions.is_empty());
    assert_eq!(line(&d, Id::Build).state, State::Failed);

    // Only the feed says it: no wait in the answer.
    let mut unflagged = value(LOST);
    unflagged["waiting"] = json!([]);
    assert_eq!(read_detail(&unflagged, "p1", "export-csv", false).ask, None);
    let d = read_detail(&unflagged, "p1", "export-csv", true);
    let ask = d.ask.unwrap();
    assert_eq!(ask.kind, CohorteAsk::Lost);
    assert_eq!((ask.reason, ask.since), (None, None));

    // It wins over the question and the checkpoint.
    let d = read_detail(&value(QUESTION), "p1", "add-login", true);
    let ask = d.ask.unwrap();
    assert_eq!(ask.kind, CohorteAsk::Lost);
    assert_eq!((ask.checkpoint, ask.questions.len()), (None, 0));
    assert_eq!(serde_json::to_value(ask).unwrap()["kind"], "lost");

    // A finished ticket is never lost.
    let d = read_detail(&value(MERGED), "p1", "add-login", true);
    assert_eq!(d.ask, None);
}

const PAUSE_PENDING: &str = include_str!("fixtures/v1.0.1/status-pause-pending.json");
const NO_CONTROL: &str = include_str!("fixtures/v1.0.1/status-no-control.json");

fn offered_by(answer: &Value) -> (Vec<CohorteAction>, Option<CohortePending>) {
    let d = read_detail(answer, "p1", "remind-patients", false);
    (d.actions, d.pending)
}

#[test]
fn a_backlog_ticket_nobody_took_can_be_taken() {
    let mut backlog = value(SHOW);
    backlog["ticket"]["status"] = json!("backlog");
    assert_eq!(offered_by(&backlog), (vec![CohorteAction::Take], None));
    for status in ["discussion", "validate", "done", "building"] {
        backlog["ticket"]["status"] = json!(status);
        assert_eq!(offered_by(&backlog), (vec![], None), "{status}");
    }
    // An epic is never taken from here.
    backlog["ticket"]["status"] = json!("backlog");
    backlog["ticket"]["type"] = json!("epic");
    assert_eq!(offered_by(&backlog), (vec![], None));
}

#[test]
fn a_ticket_in_progress_that_nobody_took_runs_nothing() {
    for (status, plan) in [("building", None), ("framing", Some(State::Todo))] {
        let mut answer = value(SHOW);
        answer["ticket"]["status"] = json!(status);
        let d = read_detail(&answer, "p1", "asked", false);
        assert_eq!(d.state, status);
        assert_eq!((d.ask.as_ref(), d.actions.as_slice()), (None, &[][..]));
        assert!(d.flow.iter().all(|l| l.state != State::Running), "{status}");
        assert_eq!(d.current, plan.map(|_| Id::Plan), "{status}");
        if let Some(state) = plan {
            assert_eq!(line(&d, Id::Plan).state, state);
        }
    }
}

#[test]
fn the_title_is_shown_without_its_marks() {
    let mut answer = value(SHOW);
    answer["ticket"]["title"] = json!("**Reset** the `pass_word`");
    assert_eq!(
        read_detail(&answer, "p1", "asked", false).title,
        "Reset the pass_word"
    );
    answer["ticket"]["title"] = json!("` `");
    assert_eq!(read_detail(&answer, "p1", "a_b_c", false).title, "a_b_c");
}

#[test]
fn a_running_autopilot_offers_what_its_control_allows() {
    use CohorteAction::{Pause, Resume, Stop};
    let none = (vec![], None);
    assert_eq!(offered_by(&value(NO_CONTROL)), (vec![Pause, Stop], None));
    assert_eq!(
        offered_by(&value(PAUSE_PENDING)),
        (vec![Resume, Stop], Some(CohortePending::Pause))
    );

    let mut answer = value(NO_CONTROL);
    answer["control"] = json!({"action": "cancel"});
    assert_eq!(offered_by(&answer), (vec![], Some(CohortePending::Stop)));
    for control in [json!({"action": "dance"}), json!({}), json!("pause")] {
        answer["control"] = control;
        assert_eq!(offered_by(&answer), none, "{}", answer["control"]);
    }
    // A Cohorte with no such action publishes no key at all.
    answer.as_object_mut().unwrap().remove("control");
    assert_eq!(offered_by(&answer), none);
    // Any other phase.
    let mut answer = value(NO_CONTROL);
    answer["feature"]["phase"] = json!("ship");
    assert_eq!(offered_by(&answer), none);
}

#[test]
fn a_ticket_that_asks_something_offers_nothing() {
    for text in [CP1, CP2, QUESTION, LOST, MERGED] {
        assert_eq!(offered_by(&value(text)), (vec![], None));
    }
    let pending = read_detail(&value(PAUSE_PENDING), "p1", "remind-patients", true);
    assert!(pending.ask.is_some());
    assert_eq!((pending.actions, pending.pending), (vec![], None));
    let mut epic = value(NO_CONTROL);
    epic["ticket"]["type"] = json!("epic");
    assert_eq!(offered_by(&epic), (vec![], None));
}

#[test]
fn actions_and_pending_serialize_to_the_contract_shape() {
    let json = serde_json::to_value(detail(PAUSE_PENDING)).unwrap();
    assert_eq!(json["actions"], json!(["resume", "stop"]));
    assert_eq!(json["pending"], "pause");
    let json = serde_json::to_value(detail(CP1)).unwrap();
    assert_eq!(json["actions"], json!([]));
    assert!(json.get("pending").is_none());
}

#[test]
fn only_the_expected_schema_major_is_an_answer() {
    let answer =
        |schema: &str| format!(r#"{{"schema":"{schema}","ticket":{{"id":"a"}}}}"#).into_bytes();
    let kind = Answer::Ticket;
    assert!(parse_answer(&answer("cohorte.ticket-show/1"), kind).is_some());
    assert!(parse_answer(&answer("cohorte.ticket-show/1.4"), kind).is_some());
    for schema in [
        "cohorte.ticket-show/2",
        "cohorte.autopilot-status/1",
        "cohorte.ticket-show",
    ] {
        assert!(parse_answer(&answer(schema), kind).is_none(), "{schema}");
    }
    assert!(parse_answer(b"error: nope", kind).is_none());
    assert!(parse_answer(br#"{"schema":"cohorte.ticket-show/1"}"#, kind).is_none());
    assert!(parse_answer(CP1.as_bytes(), Answer::Autopilot).is_some());
}

#[test]
fn the_detail_serializes_to_the_contract_shape() {
    let json = serde_json::to_value(detail(CP2)).unwrap();
    assert_eq!(json["projectId"], "p1");
    assert_eq!(json["id"], "asked");
    assert_eq!(json["current"], "checkpoint2");
    assert_eq!(json["costUsd"], 0.8);
    assert_eq!(json["ask"]["kind"], "checkpoint");
    assert_eq!(json["ask"]["line"], "checkpoint2");
    assert_eq!(json["ask"]["questions"], json!([]));
    assert!(json["createdAt"].is_u64() && json["updatedAt"].is_u64());
    assert_eq!(json["dependsOn"], json!([]));
    assert!(json.get("pr").is_none() && json.get("value").is_none());
    let build = &json["flow"][3];
    assert_eq!(build["id"], "build");
    assert_eq!(build["state"], "done");
    assert!(build["startedAt"].is_u64() && build["durationMs"].is_u64());
    assert!(build.get("verdict").is_none() && build.get("note").is_none());
    assert_eq!(json["plan"]["coherence"], json!([]));
}

// ---------- notes, feedback, the ticket's own pull request ----------

/// The ticket nobody took, with one of its fields replaced.
fn ticket_with(field: &str, text: Value) -> CohorteTicketDetail {
    let mut answer = value(SHOW);
    answer["ticket"][field] = text;
    read_detail(&answer, "p1", "asked", false)
}

#[test]
fn notes_keep_their_markdown_line_for_line() {
    let notes = "## Context\n\n- one\n  - nested\n\n```sh\nif true; then\n    echo ok\nfi\n```";
    let d = ticket_with("notes", json!(notes.replace('\n', "\r\n")));
    assert_eq!(d.notes.as_deref(), Some(notes));
    assert!(!d.notes_cut);
}

#[test]
fn a_tab_in_the_notes_keeps_four_spaces_of_indentation() {
    let notes = "- one\n\t- nested\n\n```sh\nif true; then\n\techo ok\nfi\n```";
    let d = ticket_with("notes", json!(notes));
    assert_eq!(d.notes, Some(notes.replace('\t', "    ")));
}

#[test]
fn blank_and_missing_notes_are_absent() {
    for notes in [json!(null), json!(""), json!(" \n \u{1b} "), json!(4)] {
        let d = ticket_with("notes", notes.clone());
        assert_eq!((d.notes, d.notes_cut), (None, false), "{notes}");
    }
    let mut answer = value(SHOW);
    answer["ticket"].as_object_mut().unwrap().remove("notes");
    let d = read_detail(&answer, "p1", "asked", false);
    assert_eq!((d.notes, d.notes_cut), (None, false));
}

#[test]
fn notes_past_their_limit_are_cut_and_said_to_be() {
    let d = ticket_with("notes", json!("é".repeat(20_000)));
    assert_eq!(d.notes.unwrap().chars().count(), 20_000);
    assert!(!d.notes_cut);
    let d = ticket_with("notes", json!("é".repeat(20_001)));
    assert_eq!(d.notes.unwrap().chars().count(), 20_000);
    assert!(d.notes_cut);
}

#[test]
fn notes_and_feedback_lose_control_and_bidi_characters() {
    let dirty = "a\u{1b}\u{202e}\u{2066}\u{200f}b\u{0}\nc";
    let d = ticket_with("notes", json!(dirty));
    assert_eq!(d.notes.as_deref(), Some("ab\nc"));
    let d = ticket_with("feedback", json!([dirty]));
    assert_eq!(d.feedback, ["ab\nc"]);
}

#[test]
fn feedback_is_read_in_order_within_its_limits() {
    let d = ticket_with(
        "feedback",
        json!(["first", 7, null, "", {"text": "second"}, {}, "third"]),
    );
    assert_eq!(d.feedback, ["first", "second", "third"]);
    let d = ticket_with("feedback", json!(vec!["é".repeat(4_001); 101]));
    assert_eq!(d.feedback.len(), 100);
    assert_eq!(d.feedback[0].chars().count(), 4_000);
    for feedback in [json!(null), json!("not a list")] {
        assert!(ticket_with("feedback", feedback).feedback.is_empty());
    }
}

/// The number only: the ticket says nothing else about its pull request.
fn numbered(number: u64) -> Option<CohortePullRequest> {
    Some(CohortePullRequest {
        number,
        state: None,
        checks: None,
    })
}

#[test]
fn the_pull_request_written_on_the_ticket_is_read() {
    for pr in [json!("#349"), json!("349"), json!(349)] {
        assert_eq!(ticket_with("pr", pr.clone()).pr, numbered(349), "{pr}");
    }
    for pr in [
        json!("https://github.com/example/app/pull/349"),
        json!("soon"),
        json!("#"),
        json!("##349"),
        json!("+349"),
        json!(" 349"),
        json!("349 merged"),
        json!(-1),
        json!({"number": 349}),
    ] {
        assert_eq!(ticket_with("pr", pr.clone()).pr, None, "{pr}");
    }
}

#[test]
fn cohortes_record_of_the_pull_request_wins() {
    let mut answer = value(MERGED);
    answer["ticket"]["pr"] = json!("#349");
    let d = read_detail(&answer, "p1", "add-login", false);
    assert_eq!(d.pr.map(|pr| pr.number), Some(7));
}

#[test]
fn a_pull_request_only_on_the_ticket_changes_no_step_and_offers_nothing() {
    // In review by the tracker's word, with no record of Cohorte's.
    let mut in_review = value(SHOW);
    in_review["ticket"]["status"] = json!("pr");
    for answer in [value(SHOW), value(CP2), in_review] {
        let without = read_detail(&answer, "p1", "asked", false);
        let mut written = answer.clone();
        written["ticket"]["pr"] = json!("#349");
        let with = read_detail(&written, "p1", "asked", false);
        assert_eq!(with.pr, numbered(349));
        assert!(!with.decisions.contains(&CohorteDecision::Merge));
        assert_eq!(with.decisions, without.decisions);
        assert_eq!((with.flow, with.current), (without.flow, without.current));
    }
}

#[test]
fn notes_feedback_and_the_pull_request_serialize_to_the_contract_shape() {
    let json = serde_json::to_value(detail(SHOW)).unwrap();
    assert_eq!(json["feedback"], json!([]));
    assert!(json.get("notes").is_none() && json.get("notesCut").is_none());

    let mut answer = value(SHOW);
    answer["ticket"]["notes"] = json!("n".repeat(20_001));
    answer["ticket"]["feedback"] = json!(["smaller"]);
    answer["ticket"]["pr"] = json!("#349");
    let json = serde_json::to_value(read_detail(&answer, "p1", "asked", false)).unwrap();
    assert_eq!(json["notesCut"], true);
    assert_eq!(json["notes"].as_str().map(str::len), Some(20_000));
    assert_eq!(json["feedback"], json!(["smaller"]));
    assert_eq!(json["pr"], json!({"number": 349}));
}
