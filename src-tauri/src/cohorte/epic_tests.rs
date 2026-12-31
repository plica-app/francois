use super::*;
use crate::cohorte::command::{self, Kind};
use crate::cohorte::document::{parse_hello, Hello};
use crate::ipc::ErrorCode;
use serde_json::json;
use CohorteEpicAction::{Pause, Resume, Start, Stop};
use CohorteEpicHold as Hold;
use CohorteEpicLane as Lane;

const HELLO: &str = include_str!("fixtures/v1.0.1/watch-hello-runs.json");
const LIST_EPIC: &str = include_str!("fixtures/v1.0.1/ticket-list-epic.json");
const RUNNING_NO_CONTROL: &str = include_str!("fixtures/v1.0.1/run-running.json");
const PAUSE_NOTHING: &str = include_str!("fixtures/v1.0.1/run-pause-nothing.json");
const UNKNOWN_RUN: &str = include_str!("fixtures/v1.0.1/error-run-unknown.json");
const DETACHED: &str = include_str!("fixtures/v1.2.0/run-detached.json");
const WAITING: &str = include_str!("fixtures/v1.2.0/run-detached-waiting.json");
const CANCELLED: &str = include_str!("fixtures/v1.2.0/run-detached-cancelled.json");
const LIST: &str = include_str!("fixtures/v1.11.1/ticket-list.synthetic.json");
const RUN: &str = include_str!("fixtures/v1.11.1/run-status.json");
const LIST_112: &str = include_str!("fixtures/v1.12.0/ticket-list.synthetic.json");
const RUN_112: &str = include_str!("fixtures/v1.12.0/run-status.synthetic.json");

fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn member() -> Member {
    Member::new("p1", "app", "/sandbox/app")
}

fn document(line: &Value) -> Document {
    match parse_hello(&line.to_string()) {
        Hello::Read(document) => document,
        other => panic!("not a hello: {other:?}"),
    }
}

fn rows_of(line: &Value) -> Vec<CohorteEpicRow> {
    ordered(rows(&document(line), &[member()]))
}

/// A hello with one epic `e` of this status and these runs.
fn epic_hello(status: &str, runs: Value) -> Value {
    json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [{"project": {"root": "/sandbox/app"}, "id": "e", "type": "epic",
                     "status": status, "title": "E"}],
        "runs": runs,
    })
}

fn run_entry(state: &str, running: bool, states: &[&str]) -> Value {
    let tickets: Vec<_> = states.iter().map(|s| json!({ "state": s })).collect();
    json!({"project": {"root": "/sandbox/app"}, "epic": {"id": "e"}, "state": state,
           "running": running, "tickets": tickets})
}

// ---------- rows ----------

#[test]
fn an_epic_of_the_feed_is_a_row_with_its_runs_figures() {
    let rows = rows_of(&value(HELLO));
    assert_eq!(
        serde_json::to_value(&rows).unwrap(),
        json!([{
            "id": "billing", "projectId": "p1", "title": "Billing", "lane": "backlog",
            "state": "backlog",
            "run": {"running": false, "total": 3, "merged": 0, "active": 0, "waiting": 2}
        }])
    );
}

#[test]
fn the_lane_of_an_epic_first_match_wins() {
    let lane = |status: &str, runs: Value| rows_of(&epic_hello(status, runs))[0].lane;
    let run = |state, running| json!([run_entry(state, running, &[])]);
    assert_eq!(lane("backlog", run("done", true)), Lane::Done);
    for status in ["done", "rejected"] {
        assert_eq!(lane(status, run("running", true)), Lane::Done, "{status}");
    }
    assert_eq!(lane("parked", run("waiting", true)), Lane::Running);
    for status in [
        "validate",
        "discussion",
        "backlog",
        "framing",
        "building",
        "checkpoint",
        "pr",
    ] {
        assert_eq!(
            lane(status, run("waiting", false)),
            Lane::Backlog,
            "{status}"
        );
    }
    assert_eq!(lane("parked", json!([])), Lane::Unknown);
}

#[test]
fn the_figures_count_the_runs_own_states() {
    let states = [
        "done", "done", "running", "you", "shipped", "waiting", "odd",
    ];
    let rows = rows_of(&epic_hello(
        "backlog",
        json!([run_entry("running", true, &states)]),
    ));
    let run = rows[0].run.as_ref().unwrap();
    let figures = (
        run.figures.total,
        run.figures.merged,
        run.figures.active,
        run.figures.waiting,
    );
    assert_eq!(figures, (7, 2, 1, 1));
}

#[test]
fn no_runs_or_an_ill_typed_entry_drops_nothing_else() {
    let mut without = epic_hello("backlog", json!([]));
    without.as_object_mut().unwrap().remove("runs");
    assert!(rows_of(&without)[0].run.is_none());
    let bad = json!([7, {"epic": "e"}, run_entry("running", true, &["done"])]);
    let rows = rows_of(&epic_hello("backlog", bad));
    assert_eq!(rows[0].lane, Lane::Running);
    assert!(rows_of(&epic_hello("backlog", json!("nope")))[0]
        .run
        .is_none());
    // A run of another root or another epic is not this one's.
    let mut elsewhere = run_entry("done", true, &[]);
    elsewhere["project"]["root"] = json!("/sandbox/other");
    let mut another = run_entry("done", true, &[]);
    another["epic"]["id"] = json!("f");
    let rows = rows_of(&epic_hello("backlog", json!([elsewhere, another])));
    assert!(rows[0].run.is_none() && rows[0].lane == Lane::Backlog);
}

#[test]
fn of_two_runs_of_an_epic_the_first_named_is_read() {
    let runs = json!([
        run_entry("waiting", false, &["done"]),
        run_entry("done", true, &["done", "done"]),
    ]);
    let rows = rows_of(&epic_hello("backlog", runs));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lane, Lane::Backlog);
    assert_eq!(rows[0].run.as_ref().unwrap().figures.total, 1);
}

#[test]
fn rows_are_sorted_by_lane_then_cohortes_order_and_their_texts_are_cleaned() {
    let epic = |id: &str, status: &str| {
        json!({"project": {"root": "/sandbox/app"}, "id": id, "type": "epic", "status": status,
               "title": format!("T\u{1b}{id}\n{}", "x".repeat(300)), "key": "APP-\u{202e}1"})
    };
    let line = json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [epic("z", "done"), epic("b", "backlog"), epic("a", "backlog")],
    });
    let rows = rows_of(&line);
    let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["b", "a", "z"]);
    assert_eq!(rows[0].title.chars().count(), 200);
    assert!(rows[0].title.starts_with("Tb "));
    assert_eq!(rows[0].key.as_deref(), Some("APP-1"));
}

#[test]
fn every_title_of_an_epic_is_shown_without_its_marks() {
    let mut list = value(LIST);
    for ticket in list["tickets"].as_array_mut().unwrap() {
        ticket["title"] = json!("**A** `b_c` [d](e)");
    }
    let shown = page(&list, None, "follow-and-answer");
    assert_eq!(shown.title, "A b_c d (e)");
    assert!(shown.tickets.iter().all(|t| t.title == "A b_c d (e)"));
    let rows = rows_of(&json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [{"project": {"root": "/sandbox/app"}, "id": "e", "type": "epic",
                     "status": "backlog", "title": "_An_ `epic`"}],
    }));
    assert_eq!(rows[0].title, "An epic");
}

#[test]
fn an_epic_changes_no_ticket() {
    let hello = value(HELLO);
    let mut without = hello.clone();
    without["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|t| t["type"] != "epic");
    without.as_object_mut().unwrap().remove("runs");
    let tickets = |line: &Value| {
        crate::cohorte::lane::ordered(crate::cohorte::lane::rows(&document(line), &[member()]))
    };
    assert_eq!(tickets(&hello), tickets(&without));
    assert_eq!(tickets(&hello).len(), 3);
}

// ---------- the page ----------

fn page(list: &Value, run: Option<&Value>, id: &str) -> CohorteEpicDetail {
    detail(list, run, "p1", id, false).expect("the epic")
}

fn main_page() -> CohorteEpicDetail {
    page(&value(LIST), Some(&value(RUN)), "follow-and-answer")
}

#[test]
fn the_page_has_the_epic_its_tickets_in_the_runs_order_and_its_figures() {
    let shown = serde_json::to_value(main_page()).unwrap();
    assert_eq!(shown["id"], "follow-and-answer");
    assert_eq!(shown["projectId"], "p1");
    assert_eq!(shown["state"], "backlog");
    assert_eq!(shown["key"], "APP-1");
    assert_eq!(shown["goal"], "Answer tickets\nfrom the app");
    let ids: Vec<_> = shown["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["id"].as_str().unwrap(), t["inRun"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        ids,
        [
            ("see-my-tickets", true),
            ("see-where-it-stands", true),
            ("write-a-new-ticket", true),
            ("start-an-epic-run", true),
            ("added-later", false),
        ]
    );
    assert_eq!(
        shown["tickets"][3],
        json!({"id": "start-an-epic-run", "title": "Start an epic run", "state": "cp1",
               "dependsOn": ["see-where-it-stands"], "inRun": true})
    );
    assert_eq!(
        shown["run"],
        json!({
            "running": true, "paused": false, "startedAt": 1_798_033_085_633u64,
            "total": 4, "merged": 2, "active": 1, "waiting": 1,
            "totals": {"decisions": 108, "permissions": 29, "reviewRounds": 8,
                       "costUsd": 119.5213, "durationMs": 472_589_592u64,
                       "waitedMs": 145_887_376u64}
        })
    );
    assert_eq!(shown["left"], 3);
    assert_eq!(shown["notValidated"], 0);
    assert_eq!(shown["parallel"], 2);
    assert_eq!(shown["actions"], json!(["pause", "stop"]));
    assert!(shown.get("hold").is_none());
}

#[test]
fn without_a_run_every_ticket_is_in_and_cohortes_order_stands() {
    let shown = page(&value(LIST), None, "follow-and-answer");
    assert!(shown.run.is_none());
    assert!(shown.tickets.iter().all(|t| t.in_run));
    let ids: Vec<_> = shown.tickets.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids[..2], ["added-later", "start-an-epic-run"]);
    // A rejected ticket is outside any run.
    assert!(!ids.contains(&"given-up"));
    assert_eq!(ids.len(), 5);
}

#[test]
fn a_runs_words_about_a_ticket_are_cleaned_and_cut() {
    let mut run = value(RUN);
    run["run"]["tickets"][0]["error"] = json!(format!("no\u{1b}\nway{}", "x".repeat(400)));
    let shown = page(&value(LIST), Some(&run), "follow-and-answer");
    let error = shown.tickets[0].error.as_deref().unwrap();
    assert!(error.starts_with("no way"));
    assert_eq!(error.chars().count(), 300);
    assert!(shown.tickets[1].error.is_none());
}

#[test]
fn a_list_without_the_epic_gives_no_page() {
    assert!(detail(&value(LIST), None, "p1", "nothing", false).is_none());
}

#[test]
fn the_runs_number_of_tickets_at_a_time_else_two() {
    let parallel = |number: Value| {
        let mut run = value(RUN);
        run["run"]["parallel"] = number;
        page(&value(LIST), Some(&run), "follow-and-answer").parallel
    };
    assert_eq!([parallel(json!(1)), parallel(json!(8))], [1, 8]);
    for bad in [json!(0), json!(9), json!("3"), json!(2.5), Value::Null] {
        assert_eq!(parallel(bad.clone()), 2, "{bad}");
    }
    assert_eq!(page(&value(LIST), None, "follow-and-answer").parallel, 2);
}

// ---------- what is offered (FR-3) ----------

type Offered = (Vec<CohorteEpicAction>, Option<CohorteEpicHold>);

fn offered(list: &str, run: Option<Value>, talks: bool) -> Offered {
    let mut list = value(list);
    if talks {
        list["talks"] = json!([]);
    }
    let shown = page(&list, run.as_ref(), "billing");
    (shown.actions, shown.hold)
}

fn run_with(text: &str, patch: impl Fn(&mut Value)) -> Option<Value> {
    let mut run = value(text);
    patch(&mut run["run"]);
    Some(run)
}

#[test]
fn a_live_run_is_held_only_when_cohorte_says_whether_it_is_paused() {
    let live = Some(value(RUNNING_NO_CONTROL));
    assert_eq!(
        offered(LIST_EPIC, live, true),
        (vec![], Some(Hold::NoControl))
    );
    for running in [DETACHED, WAITING] {
        for talks in [false, true] {
            assert_eq!(
                offered(LIST_EPIC, Some(value(running)), talks),
                (vec![Pause, Stop], None)
            );
        }
    }
    let paused = || run_with(DETACHED, |r| r["paused"] = json!(true));
    assert_eq!(
        offered(LIST_EPIC, paused(), true),
        (vec![Resume, Stop], None)
    );
    assert_eq!(
        offered(LIST_EPIC, paused(), false),
        (vec![Stop], Some(Hold::ResumeNeeds112))
    );
}

#[test]
fn a_run_that_is_not_live() {
    let cancelled = || Some(value(CANCELLED));
    assert_eq!(offered(LIST_EPIC, cancelled(), true), (vec![Resume], None));
    assert_eq!(
        offered(LIST_EPIC, cancelled(), false),
        (vec![Start], Some(Hold::ResumeNeeds112))
    );
    // Gone by itself, nothing to lift.
    assert_eq!(
        offered(LIST_EPIC, Some(value(PAUSE_NOTHING)), true),
        (vec![Start], None)
    );
    assert_eq!(offered(LIST_EPIC, None, true), (vec![Start], None));
}

#[test]
fn nothing_left_or_nothing_validated_offers_nothing() {
    let mut list = value(LIST_EPIC);
    for ticket in list["tickets"].as_array_mut().unwrap() {
        if ticket["parent"] == "billing" {
            ticket["status"] = json!("done");
        }
    }
    let over = list.to_string();
    for run in [None, Some(value(CANCELLED))] {
        assert_eq!(offered(&over, run, true), (vec![], Some(Hold::NothingLeft)));
    }
    for (i, ticket) in list["tickets"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        if ticket["parent"] == "billing" {
            ticket["status"] = json!(if i == 0 { "validate" } else { "discussion" });
        }
    }
    let waiting = list.to_string();
    let shown = page(&list, None, "billing");
    assert_eq!((shown.left, shown.not_validated), (3, 3));
    assert_eq!(
        offered(&waiting, None, true),
        (vec![], Some(Hold::NotValidated))
    );
}

#[test]
fn a_run_gone_at_checkpoint_2_is_taken_up_again_from_1_12() {
    let at = |list_cause: &str, run_cause: &str, talks: bool| -> Offered {
        let mut list = value(LIST_112);
        list["tickets"][0]["feature"]["checkpoint"]["cause"] = json!(list_cause);
        let mut run = value(RUN_112);
        run["run"]["tickets"][1]["checkpoint"]["cause"] = json!(run_cause);
        if !talks {
            list.as_object_mut().unwrap().remove("talks");
        }
        let shown = page(&list, Some(&run), "follow-and-answer");
        (shown.actions, shown.hold)
    };
    for cause in ["paused", "cancelled", "interrupted"] {
        let both = (vec![Start, Resume], None);
        assert_eq!(at(cause, cause, true), both, "{cause}");
        assert_eq!(at("failed", cause, true), both, "{cause} in the run");
        assert_eq!(at(cause, "failed", true), both, "{cause} in the list");
    }
    assert_eq!(at("failed", "failed", true), (vec![Start], None));
    assert_eq!(at("interrupted", "interrupted", false), (vec![Start], None));
}

#[test]
fn a_cause_counts_only_at_checkpoint_2() {
    let mut list = value(LIST_112);
    let mut run = value(RUN_112);
    for checkpoint in [
        &mut list["tickets"][0]["feature"]["checkpoint"],
        &mut run["run"]["tickets"][1]["checkpoint"],
    ] {
        checkpoint["kind"] = json!("cp3");
    }
    list["tickets"][0]["feature"]["phase"] = json!("cp3");
    run["run"]["tickets"][1]["phase"] = json!("cp3");
    assert_eq!(
        page(&list, Some(&run), "follow-and-answer").actions,
        [Start]
    );
}

// ---------- what the run used (FR-11) ----------

fn totals(patch: impl Fn(&mut Value)) -> Value {
    let run = run_with(RUN, patch).unwrap();
    let shown = page(&value(LIST), Some(&run), "follow-and-answer");
    serde_json::to_value(shown.run.unwrap().totals).unwrap()
}

#[test]
fn a_figure_cohorte_does_not_publish_is_absent() {
    let rounds = json!({"reviewRounds": 8});
    assert_eq!(
        totals(|r| {
            r.as_object_mut().unwrap().remove("autonomy");
        }),
        rounds
    );
    assert_eq!(totals(|r| r["autonomy"] = json!({"tickets": 3})), rounds);
    assert_eq!(totals(|r| r["autonomy"] = json!(7)), rounds);
    for (name, shown) in [
        ("decisions", "decisions"),
        ("permissions", "permissions"),
        ("costUsd", "costUsd"),
        ("durationMs", "durationMs"),
        ("waitingOnHumanMs", "waitedMs"),
    ] {
        for bad in [None, Some(json!("3")), Some(json!(-1)), Some(Value::Null)] {
            let got = totals(|r| {
                let totals = r["autonomy"]["totals"].as_object_mut().unwrap();
                match &bad {
                    Some(bad) => totals.insert(name.into(), bad.clone()),
                    None => totals.remove(name),
                };
            });
            assert!(got.get(shown).is_none(), "{name} {bad:?}");
            assert_eq!(got.as_object().unwrap().len(), 5, "{name} {bad:?}");
        }
        let zero = totals(|r| r["autonomy"]["totals"][name] = json!(0));
        assert_eq!(zero[shown].as_f64(), Some(0.0), "{name}");
    }
}

#[test]
fn review_rounds_are_summed_over_the_tickets_that_have_them() {
    let some = totals(|r| {
        r["tickets"][0].as_object_mut().unwrap().remove("autonomy");
        r["tickets"][1]["autonomy"]["rounds"]["review"] = json!("2");
        r["tickets"][2]["autonomy"]["rounds"]["review"] = json!(3);
    });
    assert_eq!(some["reviewRounds"], 3);
    let none = totals(|r| {
        for ticket in r["tickets"].as_array_mut().unwrap() {
            ticket.as_object_mut().unwrap().remove("autonomy");
        }
    });
    assert!(none.get("reviewRounds").is_none());
}

// ---------- the run's answer (FR-2.2) ----------

#[test]
fn the_status_is_read_by_its_content() {
    let read = |out: &str, named: bool| run_of(out.as_bytes(), "billing", named);
    assert!(read(DETACHED, false).unwrap().is_some());
    assert!(read(UNKNOWN_RUN, false).unwrap().is_none());
    for (out, named) in [
        (UNKNOWN_RUN, true),
        (RUN, false),
        ("", false),
        ("not json", false),
        (
            r#"{"schema":"cohorte.run/2","run":{"epic":{"id":"billing"}}}"#,
            false,
        ),
        (LIST_EPIC, false),
    ] {
        let error = read(out, named).unwrap_err();
        assert_eq!(error.code, ErrorCode::CohorteReadFailed, "{out} {named}");
    }
}

// ---------- the commands (FR-5) and their answers (FR-6) ----------

#[test]
fn each_action_has_one_argv_and_never_a_note() {
    let tail = ["--json", "--no-interactive", "--project", "/w/app"];
    for (action, head) in [
        (Start, &["run", "e-1", "--parallel", "3", "--detach"][..]),
        (Pause, &["run", "e-1", "--pause"][..]),
        (Resume, &["run", "e-1", "--resume"][..]),
        (Stop, &["run", "e-1", "--cancel"][..]),
    ] {
        let argv = args(action, "e-1", 3, "/w/app");
        assert_eq!(argv, [head, &tail[..]].concat(), "{action:?}");
        let wsl = command::wsl_args(Kind::Action, "Ubuntu", None, &argv);
        assert_eq!(wsl[wsl.len() - argv.len() - 1], "cohorte");
        assert!(wsl.ends_with(&argv));
        assert!(!wsl.iter().any(|a| a.starts_with("--note")));
    }
}

fn outcome(action: CohorteEpicAction, out: &str) -> Result<(), (ErrorCode, String)> {
    answer(action, out.as_bytes()).map_err(|e| (e.code, e.message))
}

#[test]
fn the_answers_that_accept() {
    assert_eq!(outcome(Start, DETACHED), Ok(()));
    // Running without a `detached` of its own.
    assert_eq!(outcome(Start, WAITING), Ok(()));
    let detached = r#"{"schema":"cohorte.run/1","detached":{},"run":{"running":false}}"#;
    assert_eq!(outcome(Start, detached), Ok(()));
    for action in [Pause, Resume, Stop] {
        assert_eq!(outcome(action, PAUSE_NOTHING), Ok(()), "{action:?}");
    }
}

#[test]
fn a_start_that_ended_at_once_and_what_is_not_confirmed() {
    let (code, message) = outcome(Start, CANCELLED).unwrap_err();
    assert_eq!(code, ErrorCode::CohorteActionFailed);
    assert_eq!(
        message,
        "Cohorte stopped right after it started. The epic shows what it reports."
    );
    for action in [Start, Pause, Resume, Stop] {
        for out in [
            "",
            "error: nope",
            LIST_EPIC,
            r#"{"schema":"cohorte.run/2"}"#,
            r#"{"schema":"cohorte.error/1","error":{}}"#,
        ] {
            assert_eq!(
                outcome(action, out),
                Err((
                    ErrorCode::CohorteActionFailed,
                    "Cohorte did not confirm. The epic shows what it reports.".into()
                )),
                "{action:?} {out}"
            );
        }
    }
}

#[test]
fn a_refusal_carries_cohortes_words_unchanged() {
    let refusal = r#"{"schema":"cohorte.error/1","error":{"message":"the ticket is not ready"}}"#;
    for action in [Start, Pause, Resume, Stop] {
        assert_eq!(
            outcome(action, refusal),
            Err((ErrorCode::CohorteRefused, "the ticket is not ready".into()))
        );
    }
}

#[test]
fn the_words_of_the_contract() {
    let read = |word: &str| serde_json::from_value::<CohorteEpicAction>(word.into()).ok();
    assert_eq!(
        ["start", "pause", "resume", "stop", "take"].map(read),
        [Some(Start), Some(Pause), Some(Resume), Some(Stop), None]
    );
    assert_eq!(
        serde_json::to_value([
            Hold::NothingLeft,
            Hold::NotValidated,
            Hold::ResumeNeeds112,
            Hold::NoControl
        ])
        .unwrap(),
        json!(["nothingLeft", "notValidated", "resumeNeeds112", "noControl"])
    );
}

// ---------- through the stand-in ----------

mod processes {
    use super::*;
    use crate::cohorte::testutil::*;
    use crate::cohorte::{act, GroupKey, Hub, Member};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const PRINT: &str = "cat answer.json";

    struct Rig {
        _feed: FakeCohorte,
        cli: FakeCohorte,
        hub: Arc<Hub>,
        acting: Acting,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            self.hub.stop_all();
        }
    }

    /// A hub that knows epic `billing` of project `a`, with or without a run in the feed, and a
    /// stand-in that lists `LIST_EPIC`, reports `status` and answers an action with `act`.
    fn rig(folder: Option<&str>, named: bool, status: &str, act: &str) -> Rig {
        let feed = FakeCohorte::new("epic-feed", SERVE);
        let mut hello = value(HELLO);
        if !named {
            hello["runs"] = json!([]);
        }
        feed.set_hello(&hello.to_string());
        let cli = FakeCohorte::new(
            "epic-cli",
            &format!(
                "case \"$*\" in\n\
                 \"ticket list\"*) echo \"$*\" >> reads\n\
                 printf %s \"${{COHORTE_RUN_ID-unset}}\" > read_run_id\n\
                 cat list.json ;;\n\
                 *--status*) echo \"$*\" >> reads\n\
                 cat status.json; if [ -f refused ]; then exit 1; fi; exit 0 ;;\n\
                 *) echo \"$*\" >> acted\n{act} ;;\n\
                 esac"
            ),
        );
        cli.write("list.json", LIST_EPIC);
        cli.write("status.json", status);
        cli.write("answer.json", DETACHED);
        let launch = feed.launch();
        let hub = Hub::new(
            Box::new(move |_| launch.clone()),
            Box::new(|_| {}),
            patient_timing(),
        );
        let member = Member::new("a", "a", "/sandbox/app");
        hub.apply(
            BTreeMap::from([(GroupKey::new(folder, None), vec![member])]),
            Vec::new(),
        );
        eventually(|| hub.locate_epic("a", "billing").is_some());
        Rig {
            _feed: feed,
            cli,
            hub,
            acting: Acting::default(),
        }
    }

    impl Rig {
        fn read(&self) -> Result<CohorteEpicDetail, (ErrorCode, String)> {
            read_epic(&self.hub, "a", "billing", &self.cli.commands())
                .map_err(|e| (e.code, e.message))
        }

        fn act(&self, action: CohorteEpicAction) -> Result<(), (ErrorCode, String)> {
            self.act_within(action, act::LIMITS)
        }

        fn act_within(
            &self,
            action: CohorteEpicAction,
            limits: act::Limits,
        ) -> Result<(), (ErrorCode, String)> {
            let commands = self.cli.commands();
            act_with(
                &self.hub,
                &self.acting,
                ("a", "billing"),
                action,
                &commands,
                limits,
            )
            .map_err(|e| (e.code, e.message))
        }

        fn lines(&self, name: &str) -> Vec<String> {
            self.cli.read(name).lines().map(String::from).collect()
        }
    }

    #[test]
    fn an_epic_is_read_with_two_commands_and_is_no_ticket() {
        let rig = rig(None, true, WAITING, PRINT);
        let shown = rig.read().unwrap();
        assert_eq!(shown.tickets.len(), 3);
        assert_eq!(shown.actions, [Pause, Stop]);
        assert_eq!(
            rig.lines("reads"),
            [
                "ticket list --json --project /sandbox/app",
                "run billing --status --json --project /sandbox/app",
            ]
        );
        assert_eq!(rig.cli.read("read_run_id"), "unset");
        assert!(rig.hub.locate("a", "billing").is_none());
        let snapshot = rig.hub.snapshot();
        assert_eq!(snapshot.epics.len(), 1);
        assert!(snapshot.tickets.iter().all(|t| t.id != "billing"));
    }

    #[test]
    fn an_error_answer_is_no_run_only_when_the_feed_names_none() {
        let unnamed = rig(None, false, UNKNOWN_RUN, PRINT);
        unnamed.cli.touch("refused");
        let shown = unnamed.read().unwrap();
        assert!(shown.run.is_none());
        assert_eq!(shown.actions, [Start]);
        let named = rig(None, true, UNKNOWN_RUN, PRINT);
        named.cli.touch("refused");
        assert_eq!(named.read().unwrap_err().0, ErrorCode::CohorteReadFailed);
    }

    #[test]
    fn a_bad_or_unknown_id_runs_nothing() {
        let rig = rig(None, true, WAITING, PRINT);
        let commands = rig.cli.commands();
        for (project, id) in [
            ("a", "--help"),
            ("a", "invoice-model"),
            ("a", "nothing"),
            ("b", "billing"),
        ] {
            let error = read_epic(&rig.hub, project, id, &commands).unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidInput, "{project} {id}");
            let error = act_with(
                &rig.hub,
                &rig.acting,
                (project, id),
                Stop,
                &commands,
                act::LIMITS,
            )
            .unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidInput, "{project} {id}");
        }
        assert_eq!(rig.cli.runs(), 0);
    }

    #[test]
    fn each_allowed_action_runs_its_command_after_a_fresh_read() {
        let paused = |running: bool| {
            run_with(DETACHED, |r| {
                r["paused"] = json!(true);
                r["running"] = json!(running);
            })
            .unwrap()
            .to_string()
        };
        let cases = [
            (Start, CANCELLED.to_string(), false, "--parallel 2 --detach"),
            (Pause, WAITING.to_string(), false, "--pause"),
            (Stop, WAITING.to_string(), false, "--cancel"),
            (Resume, paused(false), true, "--resume"),
        ];
        for (action, status, talks, flags) in cases {
            let rig = rig(None, true, &status, PRINT);
            if talks {
                let mut list = value(LIST_EPIC);
                list["talks"] = json!([]);
                rig.cli.write("list.json", &list.to_string());
            }
            assert_eq!(rig.act(action), Ok(()), "{action:?}");
            assert_eq!(
                rig.lines("acted"),
                [format!(
                    "run billing {flags} --json --no-interactive --project /sandbox/app"
                )]
            );
            assert_eq!(rig.cli.runs(), 3);
        }
    }

    #[test]
    fn an_action_the_fresh_read_does_not_offer_runs_nothing() {
        // Stopped, and a Cohorte that does not say it is 1.12: `--resume` is never sent.
        let rig = rig(None, true, CANCELLED, PRINT);
        for action in [Resume, Pause, Stop] {
            assert_eq!(
                rig.act(action),
                Err((
                    ErrorCode::CohorteActionFailed,
                    "The epic has moved on. Nothing was done.".into()
                )),
                "{action:?}"
            );
        }
        assert!(rig.lines("acted").is_empty());
    }

    #[test]
    fn a_read_that_fails_asks_nothing() {
        let rig = rig(None, true, "not json", PRINT);
        assert_eq!(
            rig.act(Pause),
            Err((
                ErrorCode::CohorteReadFailed,
                "Could not read this epic. Nothing was done.".into()
            ))
        );
        assert!(rig.lines("acted").is_empty());
    }

    #[test]
    fn an_action_with_no_answer_in_time_speaks_of_the_epic() {
        let rig = rig(None, true, WAITING, "sleep 2; cat answer.json");
        let mut limits = act::LIMITS;
        limits.answer = std::time::Duration::from_millis(200);
        assert_eq!(
            rig.act_within(Pause, limits),
            Err((
                ErrorCode::CohorteActionFailed,
                "Cohorte did not confirm. The epic shows what it reports.".into()
            ))
        );
    }

    #[test]
    fn a_second_action_on_a_busy_epic_runs_nothing() {
        let rig = rig(
            Some("/cfg"),
            true,
            WAITING,
            "while [ ! -f go ]; do sleep 0.02; done; cat answer.json",
        );
        std::thread::scope(|scope| {
            let first = scope.spawn(|| rig.act(Pause));
            eventually(|| rig.lines("acted").len() == 1);
            assert_eq!(
                rig.act(Stop),
                Err((
                    ErrorCode::CohorteActionFailed,
                    "Another action is running on this epic.".into()
                ))
            );
            rig.cli.touch("go");
            assert_eq!(first.join().unwrap(), Ok(()));
        });
        assert_eq!(rig.lines("acted").len(), 1);
        assert_eq!(rig.cli.read("config_dir"), "/cfg");
        assert_eq!(rig.cli.read("run_id"), "inherited");
    }

    #[test]
    fn the_process_a_start_leaves_behind_outlives_the_answer_and_every_stream() {
        let rig = rig(
            None,
            true,
            CANCELLED,
            "sleep 60 & record_child $!; cat answer.json",
        );
        assert_eq!(rig.act(Start), Ok(()));
        let left = rig.cli.recorded();
        assert_eq!(left.len(), 1);
        rig.hub.stop_all();
        std::thread::sleep(QUIET);
        assert!(left[0].alive(), "{left:?}");
        left[0].kill();
    }
}
