//! Sync with the tracker (specs/sync-the-tickets-with-jira-from-the-cohorte-view.md): the tracker
//! reads, the queue, the run and its answer, against stand-in `cohorte` processes.

use super::act::{Acting, Limits};
use super::command::{wsl_args, Kind};
use super::elsewhere::Candidate;
use super::sync::{self, Tools};
use super::testutil::*;
use super::*;
use std::time::Duration;

const PULL_OK: &str = r#"{"schema":"cohorte.ticket-list/1","provider":"jira","tickets":[]}"#;
const JIRA: &str = r#"{"schema":"cohorte.ticket-list/1","provider":"jira"}"#;
const NOT_STARTED: &str = "Cohorte did not start. Nothing was read.";
const UNCONFIRMED: &str = "Cohorte did not confirm the sync. The list shows what it reports.";
const STILL_RUNNING: &str = "The last sync of this project is still running. Nothing was started.";

/// A read prints `list.json`, as it was when the read began; while `hold_list` exists it records
/// itself and waits for `release_list`. A pull records its argv and runs `pull`.
fn cli(tag: &str, pull: &str) -> FakeCohorte {
    let cli = FakeCohorte::new(
        tag,
        &format!(
            "case \"$*\" in\n\
             \"ticket list\"*) out=$(cat list.json); echo \"$*\" >> listed\n\
             if [ -f hold_list ]; then rm hold_list; record $$\n\
             while [ ! -f release_list ]; do sleep 0.02; done; fi\n\
             printf '%s\\n' \"$out\" ;;\n\
             *) echo \"$*\" >> pulled\n{pull} ;;\n\
             esac"
        ),
    );
    cli.write("list.json", JIRA);
    cli.write("answer.json", PULL_OK);
    cli
}

const PRINT: &str = "cat answer.json";

/// Held until `go` exists.
const HELD: &str = "while [ ! -f go ]; do sleep 0.02; done; cat answer.json";

struct Rig {
    _feed: FakeCohorte,
    cli: FakeCohorte,
    hub: Arc<Hub>,
    acting: Acting,
    dir: TempDir,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.cli.touch("go");
        self.hub.stop_all();
    }
}

fn members(list: &[(&str, &str)]) -> BTreeMap<GroupKey, Vec<Member>> {
    let members = list
        .iter()
        .map(|(id, name)| Member::new(id, name, &format!("/w/{id}")))
        .collect();
    BTreeMap::from([(GroupKey::new(Some("/cfg"), None), members)])
}

fn hub_on(
    feed: &FakeCohorte,
    cli: &FakeCohorte,
    acting: &Acting,
    limits: Limits,
    dir: &TempDir,
) -> Arc<Hub> {
    let launch = feed.launch();
    let hub = Hub::new(
        Box::new(move |_| launch.clone()),
        Box::new(|_| {}),
        patient_timing(),
    );
    hub.enable_sync(
        Tools {
            commands: Arc::new(cli.commands()),
            limits,
            acting: acting.clone(),
        },
        Some(dir.path("cohorte-syncs.json").into()),
    );
    hub
}

fn rig_with(tag: &str, pull: &str, limits: Limits, projects: &[(&str, &str)]) -> Rig {
    let feed = FakeCohorte::new(&format!("{tag}-feed"), SERVE);
    feed.set_hello(&hello("/w/a", &["a-1"]));
    let cli = cli(&format!("{tag}-cli"), pull);
    let acting = Acting::default();
    let dir = TempDir::new(tag);
    let hub = hub_on(&feed, &cli, &acting, limits, &dir);
    hub.apply(members(projects), Vec::new());
    eventually(|| {
        hub.snapshot()
            .projects
            .iter()
            .all(|p| p.read == CohorteProjectRead::Ready)
    });
    Rig {
        _feed: feed,
        cli,
        hub,
        acting,
        dir,
    }
}

fn limits() -> Limits {
    Limits::new(WAIT, 8 * 1024 * 1024)
}

fn rig(tag: &str, pull: &str) -> Rig {
    rig_with(tag, pull, limits(), &[("a", "a")])
}

fn two(tag: &str, pull: &str) -> Rig {
    // By name, case aside: `b` comes first.
    rig_with(tag, pull, limits(), &[("a", "Beta"), ("b", "alpha")])
}

impl Rig {
    fn check(&self) {
        // Past the gap between two checks.
        self.hub.lock().checked_at = None;
        self.hub.check_at(Instant::now());
    }

    fn project(&self, id: &str) -> CohorteProjectState {
        self.hub
            .snapshot()
            .projects
            .into_iter()
            .find(|p| p.project_id == id)
            .expect("the project")
    }

    fn state(&self, id: &str) -> Option<CohorteSync> {
        self.project(id).sync
    }

    /// Checked, and every project offered.
    fn offered(self, ids: &[&str]) -> Self {
        self.check();
        eventually(|| ids.iter().all(|id| self.state(id).is_some()));
        self
    }

    fn sync(&self, project_id: Option<&str>) -> Result<(), ErrorCode> {
        self.hub.sync(project_id).map_err(|e| e.code)
    }

    fn settled(&self, id: &str) -> CohorteSync {
        eventually(|| {
            self.state(id)
                .is_some_and(|s| s.state == CohorteSyncState::Idle)
        });
        self.state(id).unwrap()
    }

    fn error(&self, id: &str) -> Option<String> {
        self.settled(id).error
    }

    fn lines(&self, name: &str) -> Vec<String> {
        self.cli.read(name).lines().map(String::from).collect()
    }

    fn pulled(&self) -> Vec<String> {
        self.lines("pulled")
    }
}

use crate::ipc::ErrorCode;

#[test]
fn the_two_fields_serialize_to_the_contract_shape() {
    let state = |tracker, sync| CohorteProjectState {
        project_id: "a".into(),
        read: CohorteProjectRead::Ready,
        revision: 1,
        problem: None,
        source: 1,
        talks: None,
        tracker,
        sync,
        grouped: None,
    };
    let json = serde_json::to_value(state(None, None)).unwrap();
    assert!(json.get("tracker").is_none() && json.get("sync").is_none());
    let sync = |state, at, error: Option<&str>| CohorteSync {
        state,
        at,
        error: error.map(String::from),
    };
    for (given, expected) in [
        (
            sync(CohorteSyncState::Idle, None, None),
            serde_json::json!({"state": "idle"}),
        ),
        (
            sync(CohorteSyncState::Waiting, Some(7), None),
            serde_json::json!({"state": "waiting", "at": 7}),
        ),
        (
            sync(CohorteSyncState::Running, None, None),
            serde_json::json!({"state": "running"}),
        ),
        (
            sync(CohorteSyncState::Idle, None, Some("no")),
            serde_json::json!({"state": "idle", "error": "no"}),
        ),
    ] {
        let json = serde_json::to_value(state(Some(CohorteTracker::Jira), Some(given))).unwrap();
        assert_eq!(json["tracker"], "jira");
        assert_eq!(json["sync"], expected);
    }
}

// ---------- the tracker (FR-1) ----------

#[test]
fn nothing_is_read_before_a_check_then_jira_is_offered() {
    let rig = rig("unchecked", PRINT);
    std::thread::sleep(QUIET);
    assert!(rig.lines("listed").is_empty());
    assert_eq!(rig.project("a").tracker, None);
    assert_eq!(rig.sync(None), Err(ErrorCode::InvalidInput));

    let rig = rig.offered(&["a"]);
    assert_eq!(rig.lines("listed"), ["ticket list --json --project /w/a"]);
    assert_eq!(rig.project("a").tracker, Some(CohorteTracker::Jira));
    assert_eq!(rig.cli.read("run_id"), "unset");
    assert_eq!(rig.cli.read("config_dir"), "/cfg");
    let state = rig.state("a").unwrap();
    assert_eq!(
        (state.state, state.at, state.error),
        (CohorteSyncState::Idle, None, None)
    );
}

#[test]
fn another_word_or_none_is_no_tracker_and_a_failed_read_keeps_what_was_known() {
    for (i, answer) in [
        r#"{"schema":"cohorte.ticket-list/1","provider":"markdown"}"#,
        r#"{"schema":"cohorte.ticket-list/1","provider":"linear"}"#,
        r#"{"schema":"cohorte.ticket-list/1"}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let rig = rig("words", PRINT).offered(&["a"]);
        rig.cli.write("list.json", answer);
        rig.check();
        eventually(|| rig.state("a").is_none());
        assert_eq!(rig.project("a").tracker, None, "{i}");
    }

    let rig = rig("kept", PRINT).offered(&["a"]);
    for bad in ["nope", r#"{"schema":"cohorte.error/1","error":{}}"#] {
        rig.cli.write("list.json", bad);
        let before = rig.lines("listed").len();
        rig.check();
        eventually(|| rig.lines("listed").len() > before);
        std::thread::sleep(QUIET);
        assert!(rig.state("a").is_some(), "{bad}");
    }
}

#[test]
fn a_new_source_is_read_and_the_old_answer_does_not_stand_for_it() {
    let rig = rig("source", PRINT).offered(&["a"]);
    rig.cli.write("list.json", "nope");
    // Another folder: another source, whose read fails.
    rig.hub.apply(
        BTreeMap::from([(
            GroupKey::new(Some("/other"), None),
            vec![Member::new("a", "a", "/w/a")],
        )]),
        Vec::new(),
    );
    eventually(|| rig.lines("listed").len() == 2);
    eventually(|| rig.project("a").read == CohorteProjectRead::Ready);
    std::thread::sleep(QUIET);
    assert_eq!(rig.state("a"), None);
    // Once per source: a later read of the feed starts no other.
    assert_eq!(rig.lines("listed").len(), 2);
}

#[test]
fn a_project_whose_tickets_are_elsewhere_or_unread_is_not_offered() {
    let own = FakeCohorte::new("elsewhere-own", SERVE);
    own.set_hello(&hello("/w/elsewhere", &["x"]));
    let work = FakeCohorte::new("elsewhere-work", SERVE);
    work.set_hello(&hello("/w/a", &["a-1"]));
    let cli = cli("elsewhere-cli", PRINT);
    let (own, work) = (own.launch(), work.launch());
    let hub = Hub::new(
        Box::new(move |key| match key.folder.as_deref() {
            Some("/work") => work.clone(),
            _ => own.clone(),
        }),
        Box::new(|_| {}),
        patient_timing(),
    );
    hub.enable_sync(
        Tools {
            commands: Arc::new(cli.commands()),
            limits: limits(),
            acting: Acting::default(),
        },
        None,
    );
    let account = Candidate::new("work", Some("/work".into()), None);
    hub.apply(members(&[("a", "a")]), vec![account]);
    eventually(|| hub.snapshot().tickets.is_empty() && hub.snapshot().projects[0].revision > 0);
    hub.check_at(Instant::now());
    eventually(|| hub.snapshot().projects[0].problem.is_some());
    eventually(|| cli.read("listed").lines().count() == 1);
    std::thread::sleep(QUIET);
    let project = hub.snapshot().projects[0].clone();
    assert!(matches!(
        project.problem,
        Some(CohorteProblem::OtherAccount { .. })
    ));
    assert_eq!((project.tracker, project.sync), (None, None));
    assert_eq!(
        hub.sync(Some("a")).map_err(|e| e.code),
        Err(ErrorCode::InvalidInput)
    );
    hub.stop_all();

    let rig = self::rig("unavailable", PRINT).offered(&["a"]);
    let (key, id) = {
        let groups = rig.hub.lock();
        let (key, group) = groups.by_key.iter().next().unwrap();
        (key.clone(), group.id)
    };
    rig.hub
        .record(&key, id, Report::Failed(CohorteProblem::Unreadable));
    assert_eq!((rig.project("a").tracker, rig.state("a")), (None, None));
    assert_eq!(rig.sync(None), Err(ErrorCode::InvalidInput));
}

#[test]
fn an_answer_for_a_source_replaced_meanwhile_is_dropped() {
    let rig = rig("dropped", PRINT);
    rig.cli.touch("hold_list");
    rig.check();
    eventually(|| !rig.cli.read("pids").is_empty());
    // The held read will say Jira; the new source's own read fails.
    rig.cli.write("list.json", "nope");
    rig.hub.apply(
        BTreeMap::from([(
            GroupKey::new(Some("/other"), None),
            vec![Member::new("a", "a", "/w/a")],
        )]),
        Vec::new(),
    );
    eventually(|| rig.project("a").read == CohorteProjectRead::Ready);
    rig.cli.touch("release_list");
    eventually(|| rig.lines("listed").len() == 2);
    eventually(|| !rig.hub.lock().syncing.reading_trackers());
    assert_eq!((rig.project("a").tracker, rig.state("a")), (None, None));
    assert!(!rig.hub.lock().syncing.knows("a"));
}

/// `a`'s tickets are kept by the account at `/work`; its own folder has none, nor any for `b`.
struct Elsewhere {
    _feeds: [FakeCohorte; 2],
    _cli: FakeCohorte,
    hub: Arc<Hub>,
    /// Every project a snapshot ever offered a sync.
    offered: Arc<Mutex<BTreeSet<String>>>,
}

impl Drop for Elsewhere {
    fn drop(&mut self) {
        self.hub.stop_all();
    }
}

fn work() -> Candidate {
    Candidate::new("work", Some("/work".into()), None)
}

fn elsewhere(tag: &str) -> Elsewhere {
    let own = FakeCohorte::new(&format!("{tag}-own"), SERVE);
    own.set_hello(&hello("/w/elsewhere", &["x"]));
    let theirs = FakeCohorte::new(&format!("{tag}-work"), SERVE);
    let mut line: serde_json::Value =
        serde_json::from_str(&hello("/w/a", &["a-1"])).expect("a hello");
    let b: serde_json::Value = serde_json::from_str(&hello("/w/b", &["b-1"])).expect("a hello");
    line["tickets"]
        .as_array_mut()
        .unwrap()
        .push(b["tickets"][0].clone());
    theirs.set_hello(&line.to_string());
    let cli = cli(&format!("{tag}-cli"), PRINT);
    let offered = Arc::new(Mutex::new(BTreeSet::new()));
    let (own_launch, work_launch, seen) = (own.launch(), theirs.launch(), offered.clone());
    let hub = Hub::new(
        Box::new(move |key| match key.folder.as_deref() {
            Some("/work") => work_launch.clone(),
            _ => own_launch.clone(),
        }),
        Box::new(move |snapshot| {
            seen.lock().unwrap().extend(
                snapshot
                    .projects
                    .iter()
                    .filter(|p| p.tracker.is_some() || p.sync.is_some())
                    .map(|p| p.project_id.clone()),
            );
        }),
        patient_timing(),
    );
    hub.enable_sync(
        Tools {
            commands: Arc::new(cli.commands()),
            limits: limits(),
            acting: Acting::default(),
        },
        None,
    );
    hub.apply(members(&[("a", "a")]), vec![work()]);
    eventually(|| hub.snapshot().projects[0].revision > 0);
    hub.check_at(Instant::now());
    let rig = Elsewhere {
        _feeds: [own, theirs],
        _cli: cli,
        hub,
        offered,
    };
    rig.all_elsewhere(1);
    rig
}

impl Elsewhere {
    /// Every project is found in the other account, and none was ever offered.
    fn all_elsewhere(&self, count: usize) {
        eventually(|| {
            let projects = self.hub.snapshot().projects;
            projects.len() == count && projects.iter().all(|p| p.problem.is_some())
        });
        std::thread::sleep(QUIET);
        assert_eq!(*self.offered.lock().unwrap(), BTreeSet::new());
        assert_eq!(
            self.hub.sync(None).map_err(|e| e.code),
            Err(ErrorCode::InvalidInput)
        );
    }
}

#[test]
fn a_changed_account_list_never_offers_a_project_kept_elsewhere() {
    let rig = elsewhere("accounts");
    let added = Candidate::new("new", Some("/new".into()), None);
    rig.hub.apply(members(&[("a", "a")]), vec![work(), added]);
    assert!(rig.hub.sync(None).is_err());
    rig.all_elsewhere(1);
}

#[test]
fn a_renamed_project_kept_elsewhere_is_looked_at_before_it_is_offered() {
    let rig = elsewhere("renamed");
    rig.hub.apply(members(&[("a", "renamed")]), vec![work()]);
    assert!(rig.hub.sync(None).is_err());
    rig.all_elsewhere(1);
}

#[test]
fn a_project_added_to_a_group_is_looked_at_before_it_is_offered() {
    let rig = elsewhere("added");
    rig.hub
        .apply(members(&[("a", "a"), ("b", "b")]), vec![work()]);
    assert!(rig.hub.sync(None).is_err());
    rig.all_elsewhere(2);
}

// ---------- the queue and the run (FR-2..FR-4) ----------

#[test]
fn every_project_is_read_in_name_order_one_at_a_time() {
    let pull = "mkdir lock || echo x >> overlap; sleep 0.2; rmdir lock; cat answer.json";
    let rig = two("order", pull).offered(&["a", "b"]);
    assert_eq!(rig.sync(None), Ok(()));
    assert_eq!(rig.sync(None), Ok(()));
    assert_eq!(rig.sync(Some("a")), Ok(()));
    let at_a = rig.settled("a").at;
    assert!(rig.settled("b").at.is_some() && at_a.is_some());
    assert_eq!(
        rig.pulled(),
        [
            "ticket pull --json --no-interactive --project /w/b",
            "ticket pull --json --no-interactive --project /w/a",
        ]
    );
    assert_eq!(rig.cli.read("overlap"), "");
}

#[test]
fn a_running_and_a_waiting_project_say_so_and_the_run_has_the_account() {
    let rig = two("states", HELD).offered(&["a", "b"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.pulled().len() == 1);
    assert_eq!(rig.state("b").unwrap().state, CohorteSyncState::Running);
    assert_eq!(rig.state("a").unwrap().state, CohorteSyncState::Waiting);
    assert_eq!(rig.cli.read("config_dir"), "/cfg");
    assert_eq!(rig.cli.read("run_id"), "inherited");
    assert_eq!(rig.sync(Some("b")), Ok(()));
    rig.cli.touch("go");
    rig.settled("a");
    assert_eq!(rig.pulled().len(), 2);
}

#[test]
fn a_distro_runs_the_pull_in_its_own_dialect() {
    let root = "\\\\wsl$\\Ubuntu\\home\\u\\app";
    let args = sync::pull_args(&read::project_argument(root, Some("Ubuntu")));
    let argv = wsl_args(Kind::Action, "Ubuntu", None, &args);
    assert_eq!(
        argv[argv.len() - 7..],
        [
            "cohorte",
            "ticket",
            "pull",
            "--json",
            "--no-interactive",
            "--project",
            "/home/u/app"
        ]
    );
}

#[test]
fn a_refusal_keeps_the_last_time_and_stops_no_other_project() {
    let pull = "case \"$*\" in *\"/w/b\"*) if [ -f refuse ]; then cat refusal.json; exit 1; fi ;; esac; cat answer.json";
    let rig = two("refusal", pull).offered(&["a", "b"]);
    rig.cli.write(
        "refusal.json",
        "{\"schema\":\"cohorte.error/1\",\"error\":{\"message\":\"No token.\\nRun cohorte login.\"}}",
    );
    assert_eq!(rig.sync(None), Ok(()));
    let first = rig.settled("b").at.unwrap();
    rig.settled("a");
    rig.cli.touch("refuse");
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.pulled().len() == 4);
    let b = rig.settled("b");
    assert_eq!(b.error.as_deref(), Some("No token.\nRun cohorte login."));
    assert_eq!(b.at, Some(first));
    assert_eq!(rig.error("a"), None);
}

#[test]
fn anything_else_is_not_confirmed_and_a_new_request_clears_it() {
    let rig = rig("garbled", HELD).offered(&["a"]);
    rig.cli.touch("go");
    rig.cli.write("answer.json", "error: nope");
    assert_eq!(rig.sync(None), Ok(()));
    assert_eq!(rig.error("a").as_deref(), Some(UNCONFIRMED));
    assert_eq!(rig.state("a").unwrap().at, None);
    std::fs::remove_file(rig.cli.path("go")).unwrap();
    assert_eq!(rig.sync(None), Ok(()));
    assert_eq!(rig.state("a").unwrap().error, None);
}

#[test]
fn an_answer_over_1_mib_is_read() {
    let pull = "printf '{\"schema\":\"cohorte.ticket-list/1\",\"pad\":\"'; head -c 2000000 /dev/zero | tr '\\0' x; printf '\"}'";
    let rig = rig("large", pull).offered(&["a"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.state("a").unwrap().at.is_some());
    assert_eq!(rig.error("a"), None);
}

#[test]
fn a_command_that_does_not_start_says_nothing_was_read() {
    let dir = TempDir::new("unstarted");
    let feed = FakeCohorte::new("unstarted-feed", SERVE);
    feed.set_hello(&hello("/w/a", &[]));
    let cli = cli("unstarted-cli", PRINT);
    let launch = feed.launch();
    let hub = Hub::new(
        Box::new(move |_| launch.clone()),
        Box::new(|_| {}),
        patient_timing(),
    );
    let working = cli.commands();
    hub.enable_sync(
        Tools {
            commands: Arc::new(move |kind, key, args| match kind {
                Kind::Read => working(kind, key, args),
                Kind::Action => crate::process_util::spawn("francois-no-such-cohorte-1a2b"),
            }),
            limits: limits(),
            acting: Acting::default(),
        },
        Some(dir.path("cohorte-syncs.json").into()),
    );
    hub.apply(members(&[("a", "a")]), Vec::new());
    hub.check_at(Instant::now());
    let state = || hub.snapshot().projects[0].sync.clone();
    eventually(|| state().is_some());
    hub.sync(None).unwrap();
    eventually(|| state().is_some_and(|s| s.error.is_some()));
    assert_eq!(state().unwrap().error.as_deref(), Some(NOT_STARTED));
    hub.stop_all();
}

#[test]
fn past_the_limit_nothing_is_killed_and_the_next_one_says_it_still_runs() {
    let short = Limits::new(Duration::from_millis(500), 1024);
    let pull = "sleep 60 & record_child $!; wait";
    let rig = rig_with("limit", pull, short, &[("a", "a")]).offered(&["a"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.state("a").unwrap().error.is_some());
    assert_eq!(rig.error("a").as_deref(), Some(UNCONFIRMED));
    eventually(|| !rig.cli.read("pids").is_empty());
    let running = rig.cli.recorded();
    assert!(running[0].alive(), "{running:?}");

    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.state("a").unwrap().error.as_deref() == Some(STILL_RUNNING));
    assert_eq!(rig.pulled().len(), 1);
    running[0].kill();
    eventually(|| rig.acting.claim("a", ":sync").is_some());
}

#[test]
fn a_project_that_lost_its_tracker_while_waiting_is_skipped() {
    let rig = two("skipped", HELD).offered(&["a", "b"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.pulled().len() == 1);
    rig.cli.write(
        "list.json",
        r#"{"schema":"cohorte.ticket-list/1","provider":"markdown"}"#,
    );
    rig.check();
    eventually(|| rig.state("a").is_none());
    rig.cli.touch("go");
    eventually(|| !rig.hub.lock().syncing.busy());
    assert_eq!(rig.pulled().len(), 1);
}

// ---------- the list follows (FR-5) ----------

#[test]
fn after_a_run_with_no_line_on_the_feed_the_revision_moves() {
    for (tag, pull) in [("moves-ok", PRINT), ("moves-ko", "echo nope; exit 1")] {
        let rig = rig(tag, pull).offered(&["a"]);
        let before = rig.project("a").revision;
        assert_eq!(rig.sync(None), Ok(()));
        eventually(|| rig.project("a").revision > before);
    }
}

// ---------- the file (spec §4) ----------

#[test]
fn the_time_survives_a_new_hub_but_not_another_folder_and_is_swept() {
    let rig = rig("survives", PRINT).offered(&["a"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| rig.state("a").unwrap().at.is_some());
    let at = rig.state("a").unwrap().at;

    let hub = hub_on(&rig._feed, &rig.cli, &rig.acting, limits(), &rig.dir);
    hub.apply(members(&[("a", "a")]), Vec::new());
    hub.check_at(Instant::now());
    let state = |hub: &Arc<Hub>| hub.snapshot().projects[0].sync.clone();
    eventually(|| state(&hub).is_some());
    assert_eq!(state(&hub).unwrap().at, at);

    // Another folder: those tickets are kept elsewhere.
    hub.apply(
        BTreeMap::from([(
            GroupKey::new(Some("/other"), None),
            vec![Member::new("a", "a", "/w/a")],
        )]),
        Vec::new(),
    );
    eventually(|| state(&hub).is_some());
    assert_eq!(state(&hub).unwrap().at, None);

    // The registries no longer hold it.
    let plan = Plan {
        registered: Some(Default::default()),
        ..Plan::default()
    };
    hub.apply_plan(plan, false);
    let saved = std::fs::read_to_string(rig.dir.path("cohorte-syncs.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved, serde_json::json!({"version": 1, "syncs": {}}));
    hub.stop_all();
}

// ---------- quitting (FR-6) ----------

#[test]
fn quitting_waits_for_the_tracker_read_in_flight_and_starts_no_other() {
    let rig = two("quit-read", PRINT);
    rig.cli.touch("hold_list");
    rig.check();
    eventually(|| !rig.cli.read("pids").is_empty());
    let reading = rig.cli.recorded();
    let hub = rig.hub.clone();
    let quitting = std::thread::spawn(move || hub.stop_all());
    std::thread::sleep(QUIET);
    assert!(!quitting.is_finished());
    rig.cli.touch("release_list");
    quitting.join().unwrap();
    assert!(!reading[0].alive(), "{reading:?}");
    std::thread::sleep(QUIET);
    assert_eq!(rig.lines("listed").len(), 1);
}

#[test]
fn quitting_drops_the_queue_and_leaves_the_running_sync_alive() {
    let pull = "sleep 60 & record_child $!; wait";
    let rig = two("quit-sync", pull).offered(&["a", "b"]);
    assert_eq!(rig.sync(None), Ok(()));
    eventually(|| !rig.cli.read("pids").is_empty());
    let running = rig.cli.recorded();
    rig.hub.stop_all();
    std::thread::sleep(QUIET);
    assert!(running[0].alive(), "{running:?}");
    assert!(rig.sync(None).is_err());
    running[0].kill();
    std::thread::sleep(QUIET);
    assert_eq!(rig.pulled().len(), 1);
    assert!(!std::path::Path::new(&rig.dir.path("cohorte-syncs.json")).exists());
}
