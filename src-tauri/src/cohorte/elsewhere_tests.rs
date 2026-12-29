//! FR-4 and FR-5 against stand-in `cohorte` processes, one per config folder.

use super::super::testutil::*;
use super::super::{CohorteSnapshot, Hub};
use super::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// No `exec`: under Git Bash it would change the recorded shell's Windows id.
const SERVE_PIDS: &str = "record $$; cat hello; sleep 30";

/// The fakes by folder; `""` is the built-in account's.
struct World {
    fakes: BTreeMap<&'static str, FakeCohorte>,
    hub: Arc<Hub>,
}

fn world(tag: &str, folders: &[(&'static str, &str)]) -> World {
    let fakes: BTreeMap<_, _> = folders
        .iter()
        .map(|(folder, body)| (*folder, FakeCohorte::new(&format!("{tag}-look"), body)))
        .collect();
    let launches: BTreeMap<_, _> = fakes.iter().map(|(k, f)| (*k, f.launch())).collect();
    let hub = Hub::new(
        Box::new(move |key| launches[key.folder.as_deref().unwrap_or("")].clone()),
        Box::new(|_| {}),
        patient_timing(),
    );
    World { fakes, hub }
}

impl World {
    fn set(&self, folder: &str, line: &str) {
        self.fakes[folder].set_hello(line);
    }

    fn runs(&self, folder: &str) -> usize {
        self.fakes[folder].runs()
    }

    /// Runs `apply` over one member per `(folder, project, root)`.
    fn apply(&self, members: &[(&str, &str, &str)]) {
        self.hub.apply(plan_of(members), accounts());
    }

    /// The `apply` that follows a *check*.
    fn replan(&self, members: &[(&str, &str, &str)]) {
        let plan = super::super::Plan {
            groups: plan_of(members),
            accounts: accounts(),
            ..Default::default()
        };
        self.hub.apply_plan(plan, true);
    }

    fn wait_ready(&self, project: &str) {
        eventually(|| read_of(&self.hub.snapshot(), project).0 == CohorteProjectRead::Ready);
    }

    fn check(&self, after_secs: u64) {
        self.hub
            .check_at(Instant::now() + Duration::from_secs(after_secs));
    }

    fn wait_found(&self, project: &str, account: &str) {
        eventually(|| found(&self.hub.snapshot(), project).as_deref() == Some(account));
    }

    fn idle(&self) {
        eventually(|| !self.hub.lock().looks.running);
    }
}

fn plan_of(members: &[(&str, &str, &str)]) -> BTreeMap<GroupKey, Vec<Member>> {
    let mut plan: BTreeMap<GroupKey, Vec<Member>> = BTreeMap::new();
    for (folder, project, root) in members {
        let folder = (!folder.is_empty()).then_some(*folder);
        plan.entry(GroupKey::new(folder, None))
            .or_default()
            .push(Member::new(project, project, root));
    }
    plan
}

fn accounts() -> Vec<Candidate> {
    vec![
        Candidate::new("default", None, Some("/home/.claude")),
        Candidate::new("own", Some("/own".into()), None),
        Candidate::new("work", Some("/work".into()), None),
        Candidate::new("perso", Some("/perso".into()), None),
    ]
}

fn read_of(
    snapshot: &CohorteSnapshot,
    project: &str,
) -> (CohorteProjectRead, Option<CohorteProblem>) {
    snapshot
        .projects
        .iter()
        .find(|p| p.project_id == project)
        .map(|p| (p.read, p.problem.clone()))
        .expect("a project")
}

fn found(snapshot: &CohorteSnapshot, project: &str) -> Option<String> {
    match read_of(snapshot, project).1 {
        Some(CohorteProblem::OtherAccount { account_id, .. }) => Some(account_id),
        _ => None,
    }
}

fn nothing() -> String {
    hello("/w/elsewhere", &["x"])
}

fn empty_elsewhere(world: &World) {
    for folder in ["", "/own", "/work", "/perso"] {
        if world.fakes.contains_key(folder) {
            world.set(folder, &nothing());
        }
    }
}

const ALL: [(&str, &str); 4] = [
    ("", SERVE_PIDS),
    ("/own", SERVE_PIDS),
    ("/work", SERVE_PIDS),
    ("/perso", SERVE_PIDS),
];

#[test]
fn a_one_shot_read_names_the_first_account_that_holds_tickets() {
    let world = world("first", &ALL);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.set("/perso", &hello("/w/a", &["a-2"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.wait_found("a", "work");
    world.idle();
    assert_eq!(
        read_of(&world.hub.snapshot(), "a"),
        (
            CohorteProjectRead::Ready,
            Some(CohorteProblem::OtherAccount {
                account_id: "work".into(),
                folder: Some("/work".into())
            })
        )
    );
    // The own folder is not looked in twice, and the search stops at the first hit.
    assert_eq!(
        (world.runs(""), world.runs("/own"), world.runs("/work")),
        (1, 1, 1)
    );
    assert_eq!(world.runs("/perso"), 0);
    for process in world.fakes["/work"].recorded() {
        process.wait_until_dead();
    }
    assert!(world.hub.snapshot().tickets.is_empty());
    world.hub.stop_all();
}

#[test]
fn the_built_in_account_is_looked_in_and_written_as_its_folder() {
    let world = world("builtin", &ALL);
    empty_elsewhere(&world);
    world.set("", &hello("/w/a", &["a-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.wait_found("a", "default");
    assert_eq!(
        read_of(&world.hub.snapshot(), "a").1,
        Some(CohorteProblem::OtherAccount {
            account_id: "default".into(),
            folder: Some("/home/.claude".into())
        })
    );
    world.hub.stop_all();
}

#[test]
fn a_first_look_reads_loading_and_a_later_one_is_silent() {
    let world = world(
        "silent",
        &[
            ("", SERVE_PIDS),
            ("/own", SERVE_PIDS),
            (
                "/work",
                "while [ ! -f go ]; do sleep 0.02; done; cat hello; exec sleep 30",
            ),
            ("/perso", SERVE_PIDS),
        ],
    );
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    assert_eq!(
        read_of(&world.hub.snapshot(), "a"),
        (CohorteProjectRead::Loading, None)
    );
    world.fakes["/work"].touch("go");
    world.wait_found("a", "work");
    world.idle();
    std::fs::remove_file(world.fakes["/work"].path("go")).unwrap();
    world.check(10);
    assert_eq!(
        read_of(&world.hub.snapshot(), "a").0,
        CohorteProjectRead::Ready
    );
    assert_eq!(found(&world.hub.snapshot(), "a").as_deref(), Some("work"));
    world.fakes["/work"].touch("go");
    world.idle();
    world.hub.stop_all();
}

#[test]
fn a_folder_with_a_stream_is_answered_from_it() {
    let world = world("stream", &ALL);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.apply(&[("/own", "a", "/w/a"), ("/work", "b", "/w/b")]);
    world.wait_ready("a");
    world.wait_ready("b");
    world.check(0);
    world.wait_found("a", "work");
    world.idle();
    assert_eq!(world.runs("/work"), 1);
    world.hub.stop_all();
}

#[test]
fn a_look_that_finds_nothing_or_fails_leaves_the_project_with_no_tickets() {
    let world = world(
        "nothing",
        &[
            ("", "exit 1"),
            ("/own", SERVE_PIDS),
            ("/work", SERVE_PIDS),
            ("/perso", SERVE_PIDS),
        ],
    );
    empty_elsewhere(&world);
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.idle();
    eventually(|| world.runs("/perso") == 1);
    world.idle();
    assert_eq!(
        read_of(&world.hub.snapshot(), "a"),
        (CohorteProjectRead::Ready, None)
    );
    world.hub.stop_all();
}

#[test]
fn a_project_with_only_an_epic_is_not_looked_for() {
    let world = world("epic", &ALL);
    empty_elsewhere(&world);
    let epic = r#"{"schema":"cohorte.watch-event/1","type":"hello","tickets":[{"project":{"root":"/w/a"},"id":"e","type":"epic","status":"done"}]}"#;
    world.set("/own", epic);
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    assert_eq!(
        read_of(&world.hub.snapshot(), "a"),
        (CohorteProjectRead::Ready, None)
    );
    world.idle();
    assert_eq!((world.runs("/work"), world.runs("")), (0, 0));
    world.hub.stop_all();
}

#[test]
fn a_look_is_killed_when_the_app_stops() {
    let world = world(
        "stop",
        &[
            ("", "record $$; sleep 30"),
            ("/own", SERVE_PIDS),
            ("/work", SERVE_PIDS),
            ("/perso", SERVE_PIDS),
        ],
    );
    empty_elsewhere(&world);
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    eventually(|| {
        std::fs::read_to_string(world.fakes[""].path("pids")).is_ok_and(|p| !p.is_empty())
    });
    let processes = world.fakes[""].recorded();
    let started = Instant::now();
    world.hub.stop_all();
    // Well under the stand-in's 30 s and the read timeout, so only `stop_all` ended the look; a
    // loaded machine is slow to take a process tree down.
    assert!(started.elapsed() < Duration::from_secs(10));
    for process in processes {
        process.wait_until_dead();
    }
    assert_eq!(world.runs("/work"), 0);
}

#[test]
fn a_result_is_dropped_when_the_own_folder_gains_a_ticket_or_the_accounts_change() {
    let world = world("drop", &ALL);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.wait_found("a", "work");

    let line = hello("/w/a", &["mine"]);
    let super::super::document::Hello::Read(document) = super::super::document::parse_hello(&line)
    else {
        panic!("not a hello");
    };
    let (key, id) = {
        let groups = world.hub.lock();
        let (key, group) = groups.by_key.iter().next().unwrap();
        (key.clone(), group.id)
    };
    world.hub.record(&key, id, Report::Ready(document));
    assert_eq!(found(&world.hub.snapshot(), "a"), None);
    assert_eq!(world.hub.snapshot().tickets.len(), 1);

    world.idle();
    let line = nothing();
    let super::super::document::Hello::Read(document) = super::super::document::parse_hello(&line)
    else {
        panic!("not a hello");
    };
    world.hub.record(&key, id, Report::Ready(document));
    world.check(10);
    world.wait_found("a", "work");
    // Same registries: the result stays.
    world.apply(&[("/own", "a", "/w/a")]);
    assert_eq!(found(&world.hub.snapshot(), "a").as_deref(), Some("work"));
    let mut fewer = accounts();
    fewer.pop();
    world.hub.apply(
        [(
            GroupKey::new(Some("/own"), None),
            vec![Member::new("a", "a", "/w/a")],
        )]
        .into(),
        fewer,
    );
    assert_eq!(found(&world.hub.snapshot(), "a"), None);
    world.hub.stop_all();
}

#[test]
fn a_check_before_the_first_read_looks_once_it_is_read() {
    let world = world(
        "early",
        &[
            ("", SERVE_PIDS),
            (
                "/own",
                "while [ ! -f go ]; do sleep 0.02; done; cat hello; exec sleep 30",
            ),
            ("/work", SERVE_PIDS),
            ("/perso", SERVE_PIDS),
        ],
    );
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.check(0);
    world.fakes["/own"].touch("go");
    world.wait_found("a", "work");
    world.hub.stop_all();
}

#[test]
fn a_check_before_the_first_apply_looks_once_the_groups_are_read() {
    let world = world("unplanned", &ALL);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/a", &["a-1"]));
    world.check(0);
    // A plan computed before the project was there does not use up the check.
    world.apply(&[]);
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_found("a", "work");
    world.hub.stop_all();
}

/// `exec`: a read killed as the shell starts its `sleep` would leave it holding the pipes.
const ALL_EXEC: [(&str, &str); 4] = [
    ("", SERVE),
    ("/own", SERVE),
    ("/work", SERVE),
    ("/perso", SERVE),
];

#[test]
fn a_group_the_checks_replan_creates_is_looked_for() {
    let world = world("replan-group", &ALL_EXEC);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/b", &["b-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.idle();
    world.replan(&[("/own", "a", "/w/a"), ("/perso", "b", "/w/b")]);
    world.wait_found("b", "work");
    world.hub.stop_all();
}

#[test]
fn a_member_the_checks_replan_adds_to_a_ready_group_is_looked_for() {
    let world = world("replan-member", &ALL_EXEC);
    empty_elsewhere(&world);
    world.set("/work", &hello("/w/b", &["b-1"]));
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.check(0);
    world.idle();
    let before = world.runs("/work");
    world.replan(&[("/own", "a", "/w/a"), ("/own", "b", "/w/b")]);
    world.wait_found("b", "work");
    world.idle();
    // The member the check already covered is not looked for again.
    assert_eq!(world.runs("/work"), before + 1);
    world.hub.stop_all();
}

#[test]
fn a_replan_that_follows_no_check_looks_for_nothing() {
    let world = world("replan-none", &ALL_EXEC);
    empty_elsewhere(&world);
    world.apply(&[("/own", "a", "/w/a")]);
    world.wait_ready("a");
    world.apply(&[("/own", "a", "/w/a"), ("/own", "b", "/w/b")]);
    std::thread::sleep(QUIET);
    assert_eq!(world.runs("/work"), 0);
    world.hub.stop_all();
}

#[test]
fn check_retries_a_failed_group_once_per_five_seconds_and_keeps_its_problem() {
    let world = world("retry", &[("/own", "cat hello; exec sleep 30")]);
    world.set(
        "/own",
        r#"{"schema":"cohorte.watch-event/2","type":"hello"}"#,
    );
    world.apply(&[("/own", "a", "/w/a")]);
    let newer = Some(CohorteProblem::Newer {
        schema: "cohorte.watch-event/2".into(),
    });
    let unavailable = (CohorteProjectRead::Unavailable, newer);
    eventually(|| read_of(&world.hub.snapshot(), "a") == unavailable);
    let start = Instant::now();
    world.hub.check_at(start);
    eventually(|| world.runs("/own") == 2);
    eventually(|| read_of(&world.hub.snapshot(), "a") == unavailable);
    // Within 5 s of the last check: nothing.
    world.hub.check_at(start + Duration::from_secs(4));
    std::thread::sleep(QUIET);
    assert_eq!(world.runs("/own"), 2);
    world.set("/own", &hello("/w/a", &["a-1"]));
    world.hub.check_at(start + Duration::from_secs(5));
    world.wait_ready("a");
    assert_eq!(read_of(&world.hub.snapshot(), "a").1, None);
    assert_eq!(world.hub.snapshot().tickets.len(), 1);
    world.hub.stop_all();
}
