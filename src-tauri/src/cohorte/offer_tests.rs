//! FR-4 of specs/say-which-folder-the-cohorte-folder-field-wants.md: the places looked in, and
//! what stand-in `cohorte` processes answer from them.

use super::super::testutil::*;
use super::super::{GroupKey, Hub, Member, Plan};
use super::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A home with the project and `.claude*` folders that are Claude folders.
struct World {
    tree: TempDir,
    fakes: HashMap<Option<String>, FakeCohorte>,
}

impl World {
    fn new() -> World {
        let tree = TempDir::new("offer");
        tree.write("home/dev/app/PIPELINE.md", "");
        tree.write("home/dev/app/.claude/pipeline.json", "{}");
        World {
            tree,
            fakes: HashMap::new(),
        }
    }

    fn path(&self, relative: &str) -> String {
        crate::project::normalize_root(&self.tree.path(relative))
    }

    fn root(&self) -> String {
        self.path("home/dev/app")
    }

    fn claude_folder(&self, relative: &str) -> String {
        self.tree.write(&format!("{relative}/.claude.json"), "{}");
        self.path(relative)
    }

    /// The root as Cohorte reports it.
    fn reported(&self) -> String {
        let root = std::fs::canonicalize(self.root()).unwrap();
        root.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string()
    }

    /// What `cohorte` answers when run with this folder; `None`: the built-in account's.
    fn answers(&mut self, folder: Option<String>, body: &str, ids: &[&str]) {
        let fake = FakeCohorte::new("offer", body);
        let root = if ids.is_empty() {
            "/w/elsewhere".to_string()
        } else {
            self.reported()
        };
        fake.set_hello(&hello(&root, ids));
        self.fakes.insert(folder, fake);
    }

    fn runs(&self, folder: Option<&str>) -> usize {
        self.fakes[&folder.map(String::from)].runs()
    }

    fn hub(&self) -> Arc<Hub> {
        let launches: HashMap<_, _> = self
            .fakes
            .iter()
            .map(|(folder, fake)| (folder.clone(), fake.launch()))
            .collect();
        let silent = FakeCohorte::new("offer-silent", "exit 1");
        let fallback = silent.launch();
        Hub::new(
            Box::new(move |key| launches.get(&key.folder).unwrap_or(&fallback).clone()),
            Box::new(|_| {}),
            patient_timing(),
        )
    }

    fn sources(&self) -> Sources {
        Sources {
            project_id: "a".into(),
            root: self.root(),
            other_roots: Vec::new(),
            other_dirs: Vec::new(),
            home: Some(self.path("home").into()),
            distro_home: None,
            accounts: vec![None],
            cohorte_dir: None,
        }
    }

    /// The registry already has `folder` as the project's `cohorteDir`.
    fn selected(&self, folder: &str) -> Sources {
        Sources {
            cohorte_dir: Some(folder.into()),
            ..self.sources()
        }
    }

    /// The project read from `folder`.
    fn read_from(&self, hub: &Arc<Hub>, folder: &str) {
        let groups = BTreeMap::from([(
            GroupKey::new(Some(folder), None),
            vec![Member::new("a", "a", &self.root())],
        )]);
        hub.apply(groups, Vec::new());
        eventually(|| {
            let projects = hub.snapshot().projects;
            projects
                .iter()
                .all(|p| p.read != super::super::CohorteProjectRead::Loading)
        });
    }

    fn misplaced(&self, hub: &Arc<Hub>) {
        let plan = Plan {
            misplaced: vec!["a".into()],
            ..Plan::default()
        };
        hub.apply_plan(plan, false);
    }
}

fn folder(path: &str, tickets: usize) -> CohorteFolder {
    CohorteFolder {
        path: path.into(),
        tickets,
    }
}

#[test]
fn the_places_are_accounts_then_homes_then_other_projects_once_each() {
    let world = World::new();
    let built_in = world.claude_folder("home/.claude");
    let account = world.claude_folder("accounts/work");
    let b = world.claude_folder("home/.claude-b");
    let a = world.claude_folder("home/.claude-a");
    let distro = world.claude_folder("distro/.claude-wsl");
    let other = world.claude_folder("elsewhere/cfg");
    // Looked at by no rule: not `.claude*`, or not a Claude folder.
    world.claude_folder("home/Documents");
    world.tree.write("home/.claude-empty/file", "");
    let sources = Sources {
        accounts: vec![None, Some(account.clone()), Some(world.path("gone"))],
        distro_home: Some(world.path("distro").into()),
        other_dirs: vec![a.clone(), other.clone(), world.root()],
        ..world.sources()
    };
    assert_eq!(
        places(&sources, None),
        [
            built_in.clone(),
            account.clone(),
            a.clone(),
            b,
            distro,
            other
        ]
    );
    // The folder read now is skipped.
    assert_eq!(places(&sources, Some(&built_in))[0], account);
}

#[test]
fn at_most_eight_places_are_looked_at() {
    let world = World::new();
    for n in 0..12 {
        world.claude_folder(&format!("home/.claude-{n:02}"));
    }
    let got = places(&world.sources(), None);
    assert_eq!(got.len(), 8);
    assert_eq!(got[7], world.path("home/.claude-07"));
}

#[test]
fn each_folder_that_holds_something_is_offered_with_its_count() {
    let mut world = World::new();
    let own = world.claude_folder("own");
    let good = world.claude_folder("home/.claude-good");
    let failing = world.claude_folder("home/.claude-failing");
    let talking = world.claude_folder("home/.claude-talk");
    let none = world.claude_folder("home/.claude-none");
    world.answers(Some(own.clone()), SERVE, &[]);
    world.answers(Some(good.clone()), SERVE, &["a-1", "a-2"]);
    world.answers(Some(failing.clone()), "exit 1", &[]);
    world.answers(Some(talking.clone()), SERVE, &[]);
    let talk = serde_json::json!({"schema": "cohorte.watch-event/1", "type": "hello",
        "talks": [{"project": {"root": world.reported()}, "runId": "r-1", "state": "writing"}]});
    world.fakes[&Some(talking.clone())].set_hello(&talk.to_string());
    world.answers(Some(none.clone()), SERVE, &[]);
    let hub = world.hub();
    world.read_from(&hub, &own);
    assert_eq!(
        hub.offer(&world.sources()),
        [folder(&good, 2), folder(&talking, 0)]
    );
    assert_eq!(world.runs(Some(&none)), 1);
    assert_eq!(world.runs(Some(&own)), 1, "the stream answers for itself");
    hub.stop_all();
}

#[test]
fn a_project_whose_own_folder_holds_something_is_offered_nothing() {
    let mut world = World::new();
    let own = world.claude_folder("own");
    let good = world.claude_folder("home/.claude-good");
    world.answers(Some(own.clone()), SERVE, &["mine"]);
    world.answers(Some(good.clone()), SERVE, &["a-1"]);
    let hub = world.hub();
    world.read_from(&hub, &own);
    assert!(hub.offer(&world.sources()).is_empty());
    assert_eq!(world.runs(Some(&good)), 0);
    hub.stop_all();
}

#[test]
fn a_folder_just_selected_is_read_before_the_hub_plans_it() {
    let mut world = World::new();
    let old = world.claude_folder("own");
    let good = world.claude_folder("home/.claude-good");
    world.answers(Some(old.clone()), SERVE, &[]);
    world.answers(Some(good.clone()), SERVE, &["a-1"]);
    let hub = world.hub();
    world.read_from(&hub, &old);
    assert!(hub.offer(&world.selected(&good)).is_empty());
    world.misplaced(&hub);
    assert!(hub.offer(&world.selected(&good)).is_empty());
    hub.stop_all();
}

#[test]
fn an_empty_folder_just_selected_is_not_offered_and_the_others_are() {
    let mut world = World::new();
    let old = world.claude_folder("own");
    let empty = world.claude_folder("home/.claude-empty");
    let good = world.claude_folder("home/.claude-good");
    world.answers(Some(old.clone()), SERVE, &["mine"]);
    world.answers(Some(empty.clone()), SERVE, &[]);
    world.answers(Some(good.clone()), SERVE, &["a-1"]);
    let hub = world.hub();
    world.read_from(&hub, &old);
    assert_eq!(hub.offer(&world.selected(&empty)), [folder(&good, 1)]);
    assert_eq!(world.runs(Some(&empty)), 1);
    hub.stop_all();
}

#[test]
fn a_misplaced_project_is_looked_for_and_the_built_in_folder_is_read_without_a_variable() {
    let mut world = World::new();
    let built_in = world.claude_folder("home/.claude");
    world.answers(None, SERVE, &["a-1"]);
    let hub = world.hub();
    world.misplaced(&hub);
    assert_eq!(hub.offer(&world.sources()), [folder(&built_in, 1)]);
    assert_eq!(world.fakes[&None].read("config_dir"), "unset");
    hub.stop_all();
}

#[test]
fn nothing_is_looked_at_for_a_project_without_cohorte() {
    let mut world = World::new();
    world.claude_folder("home/.claude");
    world.answers(None, SERVE, &["a-1"]);
    let hub = world.hub();
    world.misplaced(&hub);
    std::fs::remove_file(world.tree.path("home/dev/app/PIPELINE.md")).unwrap();
    assert!(hub.offer(&world.sources()).is_empty());
    assert_eq!(world.runs(None), 0);
    hub.stop_all();
}

#[test]
fn the_read_of_an_offer_is_killed_when_the_app_stops() {
    let mut world = World::new();
    world.claude_folder("home/.claude");
    let next = world.claude_folder("home/.claude-next");
    world.answers(None, "record $$; sleep 30", &[]);
    world.answers(Some(next.clone()), SERVE, &["a-1"]);
    let hub = world.hub();
    world.misplaced(&hub);
    let sources = world.sources();
    let offering = hub.clone();
    let lookup = std::thread::spawn(move || offering.offer(&sources));
    eventually(|| !world.fakes[&None].read("pids").is_empty());
    let processes = world.fakes[&None].recorded();
    let started = Instant::now();
    hub.stop_all();
    assert!(started.elapsed() < Duration::from_secs(10));
    for process in processes {
        process.wait_until_dead();
    }
    assert!(lookup.join().unwrap().is_empty());
    assert_eq!(world.runs(Some(&next)), 0);
}

#[test]
fn the_answer_serializes_to_the_contract_shape() {
    let answer = CohorteFolders {
        folders: vec![folder("/cfg", 12)],
    };
    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        serde_json::json!({"folders": [{"path": "/cfg", "tickets": 12}]})
    );
}
