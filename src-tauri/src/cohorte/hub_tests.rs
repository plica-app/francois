//! The hub against stand-in `cohorte` processes: groups, snapshot, lifetimes.

use super::folder::{self, AccountFolder, ProjectInput};
use super::testutil::*;
use super::*;

struct Fakes {
    healthy: FakeCohorte,
    broken: FakeCohorte,
}

fn hub(fakes: &Fakes) -> (Arc<Hub>, std::sync::mpsc::Receiver<CohorteSnapshot>) {
    let (healthy, broken) = (fakes.healthy.launch(), fakes.broken.launch());
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = Mutex::new(tx);
    let hub = Hub::new(
        Box::new(move |key| match key.folder.as_deref() {
            Some("/broken") => broken.clone(),
            _ => healthy.clone(),
        }),
        Box::new(move |s| {
            let _ = tx.lock().unwrap().send(s.clone());
        }),
        fast_timing(),
    );
    (hub, rx)
}

fn fakes(tag: &str) -> Fakes {
    let healthy = FakeCohorte::new(&format!("{tag}-ok"), SERVE_WITH_CHILD);
    healthy.set_hello(&hello("/w/a", &["a-1"]));
    Fakes {
        healthy,
        broken: FakeCohorte::new(&format!("{tag}-ko"), "exit 1"),
    }
}

fn plan(groups: &[(&str, &[(&str, &str)])]) -> BTreeMap<GroupKey, Vec<Member>> {
    groups
        .iter()
        .map(|(folder, members)| {
            (
                GroupKey::new(Some(folder), None),
                members
                    .iter()
                    .map(|(id, root)| Member::new(id, id, root))
                    .collect(),
            )
        })
        .collect()
}

fn reads(snapshot: &CohorteSnapshot) -> Vec<(&str, CohorteProjectRead)> {
    snapshot
        .projects
        .iter()
        .map(|p| (p.project_id.as_str(), p.read))
        .collect()
}

#[test]
fn one_failing_group_leaves_the_healthy_one_in_place() {
    use CohorteProjectRead::{Ready, Unavailable};
    let fakes = fakes("beside");
    let (hub, _rx) = hub(&fakes);
    hub.apply(
        plan(&[("/ok", &[("a", "/w/a")]), ("/broken", &[("b", "/w/b")])]),
        Vec::new(),
    );
    eventually(|| reads(&hub.snapshot()) == [("a", Ready), ("b", Unavailable)]);
    let snapshot = hub.snapshot();
    assert_eq!(snapshot.tickets.len(), 1);
    assert_eq!(snapshot.tickets[0].project_id, "a");
    hub.stop_all();
}

#[test]
fn membership_changes_refilter_without_restarting_and_removal_kills() {
    let fakes = fakes("members");
    let (hub, rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    eventually(|| hub.snapshot().tickets.len() == 1);
    hub.apply(plan(&[("/ok", &[("other", "/w/other")])]), Vec::new());
    assert!(hub.snapshot().tickets.is_empty());
    assert_eq!(
        reads(&hub.snapshot()),
        [("other", CohorteProjectRead::Ready)]
    );
    assert_eq!(fakes.healthy.runs(), 1);
    let processes = fakes.healthy.processes();
    assert!(processes.iter().all(Proc::alive), "{processes:?}");
    hub.apply(BTreeMap::new(), Vec::new());
    for process in processes {
        process.wait_until_dead();
    }
    assert_eq!(hub.snapshot(), planned_and_empty());
    assert_eq!(rx.try_iter().last(), Some(planned_and_empty()));
}

fn planned_and_empty() -> CohorteSnapshot {
    CohorteSnapshot {
        planned: true,
        ..CohorteSnapshot::default()
    }
}

#[test]
fn planned_is_false_until_the_first_apply_and_an_empty_plan_is_sent() {
    let fakes = fakes("planned");
    let (hub, rx) = hub(&fakes);
    assert!(!hub.snapshot().planned);
    hub.check_at(Instant::now());
    assert!(!hub.snapshot().planned);
    assert_eq!(rx.try_iter().count(), 0);
    hub.apply(BTreeMap::new(), Vec::new());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [planned_and_empty()]);
    hub.apply(BTreeMap::new(), Vec::new());
    assert_eq!(rx.try_iter().count(), 0);
    assert!(hub.snapshot().planned);
    hub.stop_all();
}

#[test]
fn quitting_leaves_no_process_of_the_stand_in() {
    let fakes = fakes("quit");
    let (hub, _rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    eventually(|| hub.snapshot().tickets.len() == 1);
    // The stand-in's shell and the child it started.
    let processes = fakes.healthy.processes();
    assert_eq!(processes.len(), 2);
    assert!(processes.iter().all(Proc::alive), "{processes:?}");
    hub.stop_all();
    for process in processes {
        process.wait_until_dead();
    }
}

#[test]
fn a_hello_read_through_the_launcher_fills_the_lanes() {
    let project = TempDir::new("root");
    let root = std::fs::canonicalize(project.path("")).unwrap();
    // As Cohorte reports it: without Windows' verbatim prefix.
    let root = root
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let ticket = |id: &str, status: &str| serde_json::json!({"project": {"root": root}, "id": id, "status": status});
    let waiting =
        |id: &str, at: &str| serde_json::json!({"project": {"root": root}, "ref": id, "at": at});
    let line = serde_json::json!({
        "schema": "cohorte.watch-event/1",
        "type": "hello",
        "tickets": [
            ticket("done-1", "done"),
            ticket("back-1", "backlog"),
            ticket("late", "validate"),
            ticket("run-1", "building"),
            ticket("early", "checkpoint"),
            ticket("pr-1", "pr"),
            // In progress in the tracker, never taken: no record.
            ticket("idle-1", "building"),
        ],
        "features": [{"project": {"root": root}, "id": "run-1", "phase": "autopilot"}],
        "waiting": [
            waiting("late", "2026-12-26T10:05:00Z"),
            waiting("early", "2026-12-26T10:00:00Z"),
        ],
    });
    let fake = FakeCohorte::new("lanes", SERVE);
    fake.set_hello(&line.to_string());
    let folder = project.path("claude");
    let launcher_fake = [fake.launch_for(&GroupKey::new(Some(&folder), None))];
    let hub = Hub::new(
        Box::new(move |_| launcher_fake[0].clone()),
        Box::new(|_| {}),
        fast_timing(),
    );
    hub.apply(plan(&[(&folder, &[("a", &root)])]), Vec::new());
    eventually(|| !hub.snapshot().tickets.is_empty());

    use CohorteLane as L;
    let tickets = hub.snapshot().tickets;
    let got: Vec<_> = tickets.iter().map(|t| (t.id.as_str(), t.lane)).collect();
    assert_eq!(
        got,
        [
            ("early", L::NeedsYou),
            ("late", L::NeedsYou),
            ("run-1", L::Running),
            ("pr-1", L::ReadyToMerge),
            ("back-1", L::Backlog),
            ("idle-1", L::Backlog),
            ("done-1", L::Done),
        ]
    );
    assert_eq!(tickets.iter().filter(|t| t.lane == L::NeedsYou).count(), 2);
    assert_eq!(fake.read("args").trim(), "watch --all --json");
    assert_eq!(fake.read("config_dir"), folder);
    assert_eq!(fake.read("run_id"), "unset");
    hub.stop_all();
}

#[test]
fn a_new_read_that_changes_no_row_is_still_sent() {
    let fakes = fakes("revision");
    let (hub, rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    eventually(|| hub.snapshot().tickets.len() == 1);
    let before = hub.snapshot();
    assert!(before.projects[0].revision > 0);
    let (key, id) = {
        let groups = hub.lock();
        let (key, group) = groups.by_key.iter().next().unwrap();
        (key.clone(), group.id)
    };
    let _ = rx.try_iter().count();
    let line = hello("/w/a", &["a-1"]);
    let super::document::Hello::Read(document) = super::document::parse_hello(&line) else {
        panic!("not a hello");
    };
    hub.record(&key, id, Report::Ready(document));
    let sent = rx.try_iter().last().expect("a snapshot");
    assert_eq!(sent.tickets, before.tickets);
    assert!(sent.projects[0].revision > before.projects[0].revision);
    // A failed read is not a read.
    hub.record(&key, id, Report::Failed(CohorteProblem::Unreadable));
    assert_eq!(
        hub.snapshot().projects[0].revision,
        sent.projects[0].revision
    );
    hub.stop_all();
}

fn source_of(hub: &Hub, project_id: &str) -> u64 {
    let snapshot = hub.snapshot();
    let project = snapshot
        .projects
        .iter()
        .find(|p| p.project_id == project_id);
    project.expect("the project").source
}

#[test]
fn source_is_stable_across_reads_and_member_changes() {
    let fakes = fakes("source-stable");
    let (hub, _rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    let source = source_of(&hub, "a");
    eventually(|| hub.snapshot().tickets.len() == 1);
    assert_eq!(source_of(&hub, "a"), source);
    let (key, id) = {
        let groups = hub.lock();
        let (key, group) = groups.by_key.iter().next().unwrap();
        (key.clone(), group.id)
    };
    let line = hello("/w/a", &["a-1"]);
    let super::document::Hello::Read(document) = super::document::parse_hello(&line) else {
        panic!("not a hello");
    };
    hub.record(&key, id, Report::Ready(document));
    assert_eq!(source_of(&hub, "a"), source);
    hub.apply(
        plan(&[("/ok", &[("a", "/w/a"), ("b", "/w/b")])]),
        Vec::new(),
    );
    assert_eq!(source_of(&hub, "a"), source);
    assert_eq!(source_of(&hub, "b"), source);
    hub.stop_all();
}

#[test]
fn source_differs_once_a_project_is_read_from_another_stream() {
    let fakes = fakes("source-moves");
    let (hub, _rx) = hub(&fakes);
    let a = ("a", "/w/a");
    let b = ("b", "/w/b");
    hub.apply(plan(&[("/ok", &[a]), ("/other", &[b])]), Vec::new());
    let first = source_of(&hub, "a");
    // To a folder that already has a stream.
    hub.apply(plan(&[("/other", &[a, b])]), Vec::new());
    let joined = source_of(&hub, "a");
    assert_ne!(joined, first);
    // To a folder that has none yet.
    hub.apply(plan(&[("/new", &[a]), ("/other", &[b])]), Vec::new());
    let moved = source_of(&hub, "a");
    assert!(moved != first && moved != joined);
    // The group is removed, then made again.
    hub.apply(plan(&[("/other", &[b])]), Vec::new());
    hub.apply(plan(&[("/new", &[a]), ("/other", &[b])]), Vec::new());
    assert_ne!(source_of(&hub, "a"), moved);
    hub.stop_all();
}

#[test]
fn a_ticket_is_located_only_in_a_ready_project() {
    let fakes = fakes("locate");
    let (hub, _rx) = hub(&fakes);
    assert!(hub.locate("a", "a-1").is_none());
    hub.apply(
        plan(&[("/ok", &[("a", "/w/a")]), ("/broken", &[("b", "/w/b")])]),
        Vec::new(),
    );
    eventually(|| hub.locate("a", "a-1").is_some());
    let found = hub.locate("a", "a-1").unwrap();
    assert_eq!((found.root.as_str(), found.feature_id), ("/w/a", None));
    assert_eq!(found.key.folder.as_deref(), Some("/ok"));
    assert!(hub.locate("a", "a-2").is_none());
    assert!(hub.locate("b", "a-1").is_none());
    let refused = super::read::ticket(&hub, "a", "a-2").unwrap_err();
    assert_eq!(refused.code, crate::ipc::ErrorCode::InvalidInput);
    let option = super::read::ticket(&hub, "a", "--help").unwrap_err();
    assert_eq!(option.code, crate::ipc::ErrorCode::InvalidInput);
    hub.stop_all();
}

#[test]
fn a_failing_group_reports_its_problem_on_each_of_its_projects_and_alone() {
    let fakes = fakes("problem");
    let (hub, _rx) = hub(&fakes);
    hub.apply(
        plan(&[
            ("/ok", &[("a", "/w/a")]),
            ("/broken", &[("b", "/w/b"), ("c", "/w/c")]),
        ]),
        Vec::new(),
    );
    let stopped = Some(CohorteProblem::Stopped { detail: None });
    eventually(|| {
        let snapshot = hub.snapshot();
        let problems: Vec<_> = snapshot
            .projects
            .iter()
            .map(|p| p.problem.clone())
            .collect();
        problems == [None, stopped.clone(), stopped.clone()] && snapshot.tickets.len() == 1
    });
    hub.stop_all();
}

#[test]
fn a_located_ticket_carries_what_the_feed_says_of_its_driver() {
    let fakes = fakes("lost");
    fakes
        .healthy
        .set_hello(include_str!("fixtures/v1.9.0/hello-lost.synthetic.ndjson").trim());
    let (hub, _rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/app")])]), Vec::new());
    eventually(|| hub.locate("a", "f-gone").is_some());
    let lost = |id| hub.locate("a", id).unwrap().lost;
    assert!(lost("f-gone") && lost("f-wait-only"));
    assert!(!lost("f-alive") && !lost("f-done"));
    hub.stop_all();
}

#[test]
fn the_snapshot_carries_the_conversations_and_says_who_publishes_them() {
    let fakes = fakes("talks");
    fakes
        .healthy
        .set_hello(include_str!("fixtures/v1.12.0/hello-talks.synthetic.ndjson").trim());
    let (hub, _rx) = hub(&fakes);
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    eventually(|| !hub.snapshot().talks.is_empty());
    let snapshot = hub.snapshot();
    assert_eq!(snapshot.talks.len(), 8);
    assert_eq!(snapshot.talks[0].run_id, "2b71f397");
    assert_eq!(snapshot.projects[0].talks, Some(true));
    assert_eq!(
        hub.project_of("a").map(|(_, root)| root),
        Some("/w/a".into())
    );
    assert!(hub.project_of("zz").is_none());
    hub.stop_all();
}

#[test]
fn nothing_starts_after_stop_all() {
    let fakes = fakes("closed");
    let (hub, _rx) = hub(&fakes);
    hub.stop_all();
    hub.apply(plan(&[("/ok", &[("a", "/w/a")])]), Vec::new());
    std::thread::sleep(QUIET);
    assert_eq!(fakes.healthy.runs(), 0);
    assert!(hub.snapshot().projects.is_empty());
}

/// A project that uses Cohorte, with its own `cohorteDir`.
fn configured(tree: &TempDir, id: &str, cohorte_dir: &str) -> ProjectInput {
    tree.write(&format!("{id}/PIPELINE.md"), "");
    tree.write(&format!("{id}/.claude/pipeline.json"), "{}");
    ProjectInput {
        id: id.into(),
        name: id.into(),
        root: tree.path(id),
        cohorte_dir: Some(cohorte_dir.into()),
        account_id: None,
    }
}

/// The plan of one pass, as the app works it out.
fn planned(projects: Vec<ProjectInput>) -> Plan {
    let (projects, misplaced) = folder::separate(projects, None, &[]);
    Plan {
        groups: folder::plan(&projects, "default", &|_| AccountFolder::BuiltIn),
        misplaced,
        accounts: Vec::new(),
        registered: None,
    }
}

#[test]
fn a_wrong_folder_starts_nothing_keeps_the_others_and_recovers() {
    let fakes = fakes("wrong-folder");
    let (hub, _rx) = hub(&fakes);
    let tree = TempDir::new("wrong");
    tree.write("good/.claude.json", "{}");
    tree.write("empty/file", "");
    let projects = |bad: &str| {
        vec![
            configured(&tree, "a", &tree.path("good")),
            configured(&tree, "b", &tree.path(bad)),
        ]
    };
    hub.apply_plan(planned(projects("empty")), false);
    eventually(|| hub.snapshot().tickets.is_empty() && fakes.healthy.runs() == 1);
    let snapshot = hub.snapshot();
    let wrong = &snapshot.projects[1];
    assert_eq!(
        wrong,
        &CohorteProjectState {
            project_id: "b".into(),
            read: CohorteProjectRead::Unavailable,
            revision: 0,
            problem: Some(CohorteProblem::WrongFolder),
            source: 0,
            talks: None,
            tracker: None,
            sync: None,
            grouped: None,
        }
    );
    assert!(hub.project_of("b").is_none());
    // A check starts nothing for it either, and looks for nothing.
    hub.check_at(Instant::now());
    std::thread::sleep(QUIET);
    assert_eq!(fakes.healthy.runs(), 1);

    hub.apply_plan(planned(projects("good")), true);
    eventually(|| {
        reads(&hub.snapshot())
            == [
                ("a", CohorteProjectRead::Ready),
                ("b", CohorteProjectRead::Ready),
            ]
    });
    assert!(hub
        .snapshot()
        .projects
        .iter()
        .all(|p| p.problem.is_none() && p.source > 0));
    hub.stop_all();
}

#[test]
fn the_event_serializes_to_the_contract_shape() {
    let event = CohorteEvent::Snapshot {
        snapshot: CohorteSnapshot {
            planned: true,
            projects: vec![
                CohorteProjectState {
                    project_id: "p1".into(),
                    read: CohorteProjectRead::Loading,
                    revision: 3,
                    problem: None,
                    source: 1,
                    talks: None,
                    tracker: None,
                    sync: None,
                    grouped: None,
                },
                CohorteProjectState {
                    project_id: "p2".into(),
                    read: CohorteProjectRead::Unavailable,
                    revision: 0,
                    problem: Some(CohorteProblem::NoAnswer),
                    source: 2,
                    talks: Some(false),
                    tracker: None,
                    sync: None,
                    grouped: None,
                },
            ],
            tickets: Vec::new(),
            talks: Vec::new(),
            epics: Vec::new(),
        },
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        serde_json::json!({
            "type": "cohorte.snapshot",
            "snapshot": {
                "planned": true,
                "projects": [
                    {"projectId": "p1", "read": "loading", "revision": 3, "source": 1},
                    {"projectId": "p2", "read": "unavailable", "revision": 0,
                     "problem": {"kind": "noAnswer"}, "source": 2, "talks": false}
                ],
                "tickets": [],
                "talks": [],
                "epics": []
            }
        })
    );
}
