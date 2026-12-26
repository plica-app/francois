//! The `cohorte` domain (contract/cohorte-tickets.ts): a read-only list of the tickets Cohorte
//! handles, fed by `cohorte watch --json` alone, and one ticket read on demand. Nothing of
//! Cohorte's is opened or saved.
//!  * read     — the one short command for the chosen ticket.
//!  * detail   — its answer, as the contract's types.
//!  * flow     — the steps and where the ticket stands.
//!  * folder   — which projects use Cohorte, which folder, grouping (FR-1..FR-3).
//!  * stream   — one worker per group, its processes and retries (FR-3..FR-6).
//!  * document — the `hello` line (FR-4).
//!  * lane     — lanes, order, sanitizing (FR-7, FR-8, FR-11).
//!  * commands — the Tauri surface and the app wiring.

mod commands;
mod detail;
mod document;
mod flow;
mod folder;
mod lane;
mod read;
mod stream;
#[cfg(test)]
mod testutil;

pub use commands::*;
pub use detail::*;

use document::Document;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use stream::{Launch, Report, Timing, Worker};

// ---------- contract types (contract/cohorte-tickets.ts, mirrored) ----------

/// Declared in display order: FR-8 sorts on it.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum CohorteLane {
    NeedsYou,
    Running,
    ReadyToMerge,
    Backlog,
    Done,
    Unknown,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CohorteAsk {
    Validate,
    Checkpoint,
    Question,
    Lead,
    Failed,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteTicketRow {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub lane: CohorteLane,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<CohorteAsk>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// 1, 2 or 3; only on a checkpoint ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_since: Option<u64>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CohorteProjectRead {
    Loading,
    Ready,
    Unavailable,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteProjectState {
    pub project_id: String,
    pub read: CohorteProjectRead,
    /// Goes up each time this project's state has been read again.
    pub revision: u64,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CohorteSnapshot {
    pub projects: Vec<CohorteProjectState>,
    pub tickets: Vec<CohorteTicketRow>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type")]
pub enum CohorteEvent {
    #[serde(rename = "cohorte.snapshot")]
    Snapshot { snapshot: CohorteSnapshot },
}

// ---------- groups ----------

/// FR-3: what one stream serves.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey {
    /// `CLAUDE_CONFIG_DIR`; `None` = the built-in account's.
    folder: Option<String>,
    distro: Option<String>,
}

impl GroupKey {
    #[cfg(test)]
    fn new(folder: Option<&str>, distro: Option<&str>) -> Self {
        GroupKey {
            folder: folder.map(String::from),
            distro: distro.map(String::from),
        }
    }
}

/// A Cohorte project inside a group.
#[derive(Clone, Debug, PartialEq)]
struct Member {
    project_id: String,
    name: String,
    /// The root in comparable form, in the dialect Cohorte reports it in.
    root: Vec<String>,
    /// The root as the project has it, for `--project`.
    written: String,
    /// Not inside WSL: its roots can be resolved on this host.
    local: bool,
}

impl Member {
    fn new(project_id: &str, name: &str, root: &str) -> Self {
        let linux = crate::wsl::wsl_unc_to_linux(root).map(|(_, path)| path);
        let local = linux.is_none();
        Member {
            project_id: project_id.into(),
            name: name.into(),
            root: comparable_root(linux.as_deref().unwrap_or(root), local),
            written: root.into(),
            local,
        }
    }
}

/// A local root has its symlinks resolved, as Cohorte reports it; one that cannot be resolved,
/// or one inside a distro, is compared as written.
fn comparable_root(root: &str, local: bool) -> Vec<String> {
    let resolved = local.then(|| std::fs::canonicalize(root).ok()).flatten();
    match resolved {
        Some(path) => crate::project::root_components(&path.to_string_lossy()),
        None => crate::project::root_components(root),
    }
}

// ---------- the state ----------

type Sink = Box<dyn Fn(&CohorteSnapshot) + Send + Sync>;
type Launcher = Box<dyn Fn(&GroupKey) -> Launch + Send + Sync>;

enum Read {
    Loading,
    Ready(Document),
    Unavailable,
}

struct Group {
    /// Tells a replaced worker's late report from the current one's.
    id: u64,
    members: Vec<Member>,
    read: Read,
    /// 0 until a first read; then unique across groups, so a replaced group moves it too.
    revision: u64,
    unsupported: bool,
    worker: Option<Worker>,
}

/// What reading one ticket needs from the last known state.
struct Located {
    key: GroupKey,
    /// As the project has it.
    root: String,
    /// Set once the ticket was taken.
    feature_id: Option<String>,
}

#[derive(Default)]
struct Groups {
    by_key: BTreeMap<GroupKey, Group>,
    next_id: u64,
    revisions: u64,
    closed: bool,
}

/// Every group's last state, and the workers keeping it up to date.
struct Hub {
    groups: Mutex<Groups>,
    /// Held by `apply` and `stop_all` until the workers they retire are gone, so exit cannot
    /// overtake a regrouping and orphan its processes. No worker ever takes it.
    changing: Mutex<()>,
    /// The last snapshot sent; held across compute and emit so an older one never lands last.
    sent: Mutex<CohorteSnapshot>,
    launcher: Launcher,
    sink: Sink,
    timing: Timing,
}

impl Hub {
    fn new(launcher: Launcher, sink: Sink, timing: Timing) -> Arc<Hub> {
        Arc::new(Hub {
            groups: Mutex::new(Groups::default()),
            changing: Mutex::new(()),
            sent: Mutex::new(CohorteSnapshot::default()),
            launcher,
            sink,
            timing,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Groups> {
        self.groups.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// FR-6: make the running groups match `plan`.
    fn apply(self: &Arc<Self>, plan: BTreeMap<GroupKey, Vec<Member>>) {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut retired = Vec::new();
        {
            let mut groups = self.lock();
            if groups.closed {
                return;
            }
            groups.by_key.retain(|key, group| {
                let kept = plan.contains_key(key);
                if !kept {
                    retired.extend(group.worker.take());
                }
                kept
            });
            for (key, members) in plan {
                let changed = match groups.by_key.get_mut(&key) {
                    Some(group) if group.members == members => false,
                    // FR-5: an unsupported group is retried when it changes; the others keep
                    // their stream, which serves every root of the folder.
                    Some(group) if !group.unsupported => {
                        group.members = members.clone();
                        false
                    }
                    _ => true,
                };
                if changed {
                    groups.next_id += 1;
                    let id = groups.next_id;
                    let worker = self.worker(&key, id);
                    let group = Group {
                        id,
                        members,
                        read: Read::Loading,
                        revision: 0,
                        unsupported: false,
                        worker: Some(worker),
                    };
                    if let Some(old) = groups.by_key.insert(key, group) {
                        retired.extend(old.worker);
                    }
                }
            }
        }
        // Outside the lock: a retiring worker may be waiting on it to report.
        retired.into_iter().for_each(Worker::stop);
        self.publish();
    }

    fn worker(self: &Arc<Self>, key: &GroupKey, id: u64) -> Worker {
        let hub = Arc::downgrade(self);
        let key_of = key.clone();
        Worker::start((self.launcher)(key), self.timing, move |report| {
            if let Some(hub) = hub.upgrade() {
                hub.record(&key_of, id, report);
            }
        })
    }

    fn record(&self, key: &GroupKey, id: u64, report: Report) {
        {
            let mut guard = self.lock();
            let groups = &mut *guard;
            let Some(group) = groups.by_key.get_mut(key).filter(|g| g.id == id) else {
                return;
            };
            if matches!(report, Report::Ready(_)) {
                groups.revisions += 1;
                group.revision = groups.revisions;
            }
            group.unsupported = matches!(report, Report::Unsupported);
            group.read = match report {
                Report::Ready(document) => Read::Ready(document),
                Report::Unavailable | Report::Unsupported => Read::Unavailable,
            };
        }
        self.publish();
    }

    fn publish(&self) {
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = self.snapshot();
        if *sent != snapshot {
            (self.sink)(&snapshot);
            *sent = snapshot;
        }
    }

    fn snapshot(&self) -> CohorteSnapshot {
        let groups = self.lock();
        let mut projects = Vec::new();
        let mut rows = Vec::new();
        for group in groups.by_key.values() {
            let read = match &group.read {
                Read::Loading => CohorteProjectRead::Loading,
                Read::Ready(document) => {
                    rows.extend(lane::rows(document, &group.members));
                    CohorteProjectRead::Ready
                }
                Read::Unavailable => CohorteProjectRead::Unavailable,
            };
            projects.extend(group.members.iter().map(|m| CohorteProjectState {
                project_id: m.project_id.clone(),
                read,
                revision: group.revision,
            }));
        }
        projects.sort_by(|a, b| a.project_id.cmp(&b.project_id));
        CohorteSnapshot {
            projects,
            tickets: lane::ordered(rows),
        }
    }

    /// The ticket in the last known state of a `ready` project; an epic is not one.
    fn locate(&self, project_id: &str, id: &str) -> Option<Located> {
        let groups = self.lock();
        groups.by_key.iter().find_map(|(key, group)| {
            let Read::Ready(document) = &group.read else {
                return None;
            };
            let entry = lane::entries(document, &group.members)
                .1
                .into_iter()
                .filter(|e| e.ticket.and_then(|t| t.kind.as_deref()) != Some("epic"))
                .find(|e| e.member.project_id == project_id && e.id == id)?;
            Some(Located {
                key: key.clone(),
                root: entry.member.written.clone(),
                feature_id: entry.feature.map(|f| f.id.clone()),
            })
        })
    }

    /// FR-6: every stream and its children stop; no group starts afterwards.
    fn stop_all(&self) {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let workers: Vec<Worker> = {
            let mut groups = self.lock();
            groups.closed = true;
            groups
                .by_key
                .values_mut()
                .filter_map(|g| g.worker.take())
                .collect()
        };
        workers.into_iter().for_each(Worker::stop);
    }
}

#[cfg(test)]
mod tests {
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
        hub.apply(plan(&[
            ("/ok", &[("a", "/w/a")]),
            ("/broken", &[("b", "/w/b")]),
        ]));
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
        hub.apply(plan(&[("/ok", &[("a", "/w/a")])]));
        eventually(|| hub.snapshot().tickets.len() == 1);
        hub.apply(plan(&[("/ok", &[("other", "/w/other")])]));
        assert!(hub.snapshot().tickets.is_empty());
        assert_eq!(
            reads(&hub.snapshot()),
            [("other", CohorteProjectRead::Ready)]
        );
        assert_eq!(fakes.healthy.runs(), 1);
        let processes = fakes.healthy.processes();
        assert!(processes.iter().all(Proc::alive), "{processes:?}");
        hub.apply(BTreeMap::new());
        for process in processes {
            process.wait_until_dead();
        }
        assert_eq!(hub.snapshot(), CohorteSnapshot::default());
        assert_eq!(rx.try_iter().last(), Some(CohorteSnapshot::default()));
    }

    #[test]
    fn quitting_leaves_no_process_of_the_stand_in() {
        let fakes = fakes("quit");
        let (hub, _rx) = hub(&fakes);
        hub.apply(plan(&[("/ok", &[("a", "/w/a")])]));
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
        let waiting = |id: &str, at: &str| serde_json::json!({"project": {"root": root}, "ref": id, "at": at});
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
            ],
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
        hub.apply(plan(&[(&folder, &[("a", &root)])]));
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
        hub.apply(plan(&[("/ok", &[("a", "/w/a")])]));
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
        hub.record(&key, id, Report::Unavailable);
        assert_eq!(
            hub.snapshot().projects[0].revision,
            sent.projects[0].revision
        );
        hub.stop_all();
    }

    #[test]
    fn a_ticket_is_located_only_in_a_ready_project() {
        let fakes = fakes("locate");
        let (hub, _rx) = hub(&fakes);
        assert!(hub.locate("a", "a-1").is_none());
        hub.apply(plan(&[
            ("/ok", &[("a", "/w/a")]),
            ("/broken", &[("b", "/w/b")]),
        ]));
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
    fn nothing_starts_after_stop_all() {
        let fakes = fakes("closed");
        let (hub, _rx) = hub(&fakes);
        hub.stop_all();
        hub.apply(plan(&[("/ok", &[("a", "/w/a")])]));
        std::thread::sleep(QUIET);
        assert_eq!(fakes.healthy.runs(), 0);
        assert!(hub.snapshot().projects.is_empty());
    }

    #[test]
    fn the_event_serializes_to_the_contract_shape() {
        let event = CohorteEvent::Snapshot {
            snapshot: CohorteSnapshot {
                projects: vec![CohorteProjectState {
                    project_id: "p1".into(),
                    read: CohorteProjectRead::Loading,
                    revision: 3,
                }],
                tickets: Vec::new(),
            },
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            serde_json::json!({
                "type": "cohorte.snapshot",
                "snapshot": {
                    "projects": [{"projectId": "p1", "read": "loading", "revision": 3}],
                    "tickets": []
                }
            })
        );
    }
}
