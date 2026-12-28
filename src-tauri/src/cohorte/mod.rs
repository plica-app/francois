//! The `cohorte` domain (contract/cohorte-tickets.ts): the list of the tickets Cohorte handles,
//! fed by `cohorte watch --json` alone, one ticket read on demand, what the user asks of it, and
//! the terminal where the user types a decision. Nothing of Cohorte's is opened or saved.
//!  * act      — the one runner of what moves a ticket; take, pause, resume, stop.
//!  * answer   — reply, approve, correct, continue, in the user's words.
//!  * lead_ask — what a waiting lead asks.
//!  * talk     — the conversations with the product owner.
//!  * ask      — start, reply to and drop one.
//!  * decide   — what can be decided, its command, and the one terminal per ticket.
//!  * read     — the one short command for the chosen ticket.
//!  * detail   — its answer, as the contract's types.
//!  * flow     — the steps and where the ticket stands.
//!  * epic     — epics: their rows, one epic read on demand, what is asked of its run.
//!  * folder   — which projects use Cohorte, which folder, grouping (FR-1..FR-3).
//!  * command  — the argv and environment of every `cohorte` run (FR-2, FR-3).
//!  * stream   — one worker per group, its processes and retries (FR-3..FR-6).
//!  * document — the `hello` line (FR-4).
//!  * lane     — lanes, order, sanitizing (FR-7, FR-8, FR-11).
//!  * problem  — why a project's tickets are not shown.
//!  * elsewhere — the other account that keeps a project's tickets.
//!  * commands — the Tauri surface and the app wiring.

mod act;
mod answer;
mod ask;
mod command;
mod commands;
mod decide;
mod detail;
mod document;
mod elsewhere;
mod epic;
mod flow;
mod folder;
mod lane;
mod lead_ask;
mod problem;
mod read;
mod stream;
mod talk;
#[cfg(test)]
mod testutil;

pub use answer::CohorteAnswer;
pub use commands::*;
pub use decide::{CohorteDecision, CohorteTerminal};
pub use detail::*;
pub use epic::{CohorteEpicAction, CohorteEpicDetail, CohorteEpicRow};
pub use lead_ask::{CohorteLeadAsk, CohorteLeadOption, CohorteLeadQuestion};
pub use problem::CohorteProblem;
pub use talk::CohorteTalk;

use document::Document;
use elsewhere::{Candidate, Looks};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use stream::{Launch, Report, Source, Timing, Worker};

/// FR-5: a second *check* sooner than this does nothing.
const CHECK_GAP: Duration = Duration::from_secs(5);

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
    /// An agent asks to run something.
    Permission,
    Lead,
    Failed,
    Lost,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<CohorteProblem>,
    /// Which stream the project is read from: its group's id. Only its change has a meaning.
    pub source: u64,
    /// Only on a `ready` project: `false` when this Cohorte publishes no conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talks: Option<bool>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CohorteSnapshot {
    /// False until a first plan was applied: `projects` says nothing before.
    pub planned: bool,
    pub projects: Vec<CohorteProjectState>,
    pub tickets: Vec<CohorteTicketRow>,
    /// Newest first.
    pub talks: Vec<CohorteTalk>,
    pub epics: Vec<CohorteEpicRow>,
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
    Failed(CohorteProblem),
}

struct Group {
    /// Tells a replaced worker's late report from the current one's. Never reused, so it is
    /// also the `source` its projects report.
    id: u64,
    members: Vec<Member>,
    read: Read,
    /// 0 until a first read; then unique across groups, so a replaced group moves it too.
    revision: u64,
    /// A *check* came before there was a state to look from.
    look_due: bool,
    worker: Option<Worker>,
}

/// What reading one ticket needs from the last known state.
struct Located {
    key: GroupKey,
    /// As the project has it.
    root: String,
    /// Set once the ticket was taken.
    feature_id: Option<String>,
    /// The feed says the process driving it is gone.
    lost: bool,
}

#[derive(Default)]
struct Groups {
    by_key: BTreeMap<GroupKey, Group>,
    next_id: u64,
    revisions: u64,
    closed: bool,
    planned: bool,
    checked_at: Option<Instant>,
    /// A *check* came while there was no group to carry it.
    check_waiting: bool,
    looks: Looks,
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
    /// The terminal open on each ticket.
    terminals: decide::Terminals,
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
            terminals: decide::Terminals::default(),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Groups> {
        self.groups.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    fn apply(self: &Arc<Self>, plan: BTreeMap<GroupKey, Vec<Member>>, accounts: Vec<Candidate>) {
        self.apply_plan(plan, accounts, false);
    }

    /// FR-6: make the running groups match `plan`; `accounts` are the places FR-4 may look.
    /// `after_check`: the plan was worked out after a *check*, which also covers what it brings.
    fn apply_plan(
        self: &Arc<Self>,
        plan: BTreeMap<GroupKey, Vec<Member>>,
        accounts: Vec<Candidate>,
        after_check: bool,
    ) {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut retired = Vec::new();
        {
            let mut groups = self.lock();
            if groups.closed {
                return;
            }
            groups.planned = true;
            groups.by_key.retain(|key, group| {
                let kept = plan.contains_key(key);
                if !kept {
                    retired.extend(group.worker.take());
                }
                kept
            });
            let look_due = !plan.is_empty() && std::mem::take(&mut groups.check_waiting);
            for (key, members) in plan {
                let changed = match groups.by_key.get_mut(&key) {
                    Some(group) if group.members == members => false,
                    // A group on a later schema is retried when it changes; the others keep
                    // their stream, which serves every root of the folder.
                    Some(group)
                        if !matches!(group.read, Read::Failed(CohorteProblem::Newer { .. })) =>
                    {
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
                        look_due,
                        worker: Some(worker),
                    };
                    if let Some(old) = groups.by_key.insert(key, group) {
                        retired.extend(old.worker);
                    }
                }
            }
            let Groups { by_key, looks, .. } = &mut *groups;
            looks.reconcile(accounts, |key, member| {
                by_key
                    .get(key)
                    .is_some_and(|group| group.members.contains(member))
            });
            if after_check {
                for (key, group) in by_key {
                    match &group.read {
                        Read::Ready(document) => looks.want_new(key, &group.members, document),
                        Read::Loading | Read::Failed(_) => group.look_due = true,
                    }
                }
                self.start_looking(looks);
            }
        }
        // Outside the lock: a retiring worker may be waiting on it to report.
        retired.into_iter().for_each(Worker::stop);
        self.publish();
    }

    fn worker(self: &Arc<Self>, key: &GroupKey, id: u64) -> Worker {
        let hub = Arc::downgrade(self);
        let key_of = key.clone();
        let source = Source {
            distro: key.distro.clone(),
            ..Source::from((self.launcher)(key))
        };
        Worker::start(source, self.timing, move |report| {
            if let Some(hub) = hub.upgrade() {
                hub.record(&key_of, id, report);
            }
        })
    }

    fn record(self: &Arc<Self>, key: &GroupKey, id: u64, report: Report) {
        {
            let mut guard = self.lock();
            let groups = &mut *guard;
            let Some(group) = groups.by_key.get_mut(key).filter(|g| g.id == id) else {
                return;
            };
            group.read = match report {
                Report::Ready(document) => {
                    groups.revisions += 1;
                    group.revision = groups.revisions;
                    groups.looks.drop_with_tickets(&group.members, &document);
                    if std::mem::take(&mut group.look_due) {
                        groups.looks.want(key, &group.members, &document);
                        self.start_looking(&mut groups.looks);
                    }
                    Read::Ready(document)
                }
                Report::Failed(problem) => Read::Failed(problem),
            };
        }
        self.publish();
    }

    /// FR-4, FR-5: the screen opened, or *Look again*. Returns at once; `false` when it did
    /// nothing.
    fn check_at(self: &Arc<Self>, now: Instant) -> bool {
        {
            let mut guard = self.lock();
            let groups = &mut *guard;
            let recent = groups
                .checked_at
                .is_some_and(|at| now.saturating_duration_since(at) < CHECK_GAP);
            if groups.closed || recent {
                return false;
            }
            groups.checked_at = Some(now);
            groups.check_waiting = groups.by_key.is_empty();
            for (key, group) in &mut groups.by_key {
                match &group.read {
                    Read::Ready(document) => groups.looks.want(key, &group.members, document),
                    Read::Loading => group.look_due = true,
                    Read::Failed(_) => {
                        group.look_due = true;
                        if let Some(worker) = &group.worker {
                            worker.retry();
                        }
                    }
                }
            }
            self.start_looking(&mut groups.looks);
        }
        self.publish();
        true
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
        let mut talks = Vec::new();
        let mut epics = Vec::new();
        for (key, group) in &groups.by_key {
            let document = match &group.read {
                Read::Ready(document) => Some(document),
                Read::Loading | Read::Failed(_) => None,
            };
            if let Some(document) = document {
                rows.extend(lane::rows(document, &group.members));
                talks.extend(talk::talks(document, &group.members));
                epics.extend(epic::rows(document, &group.members));
            }
            projects.extend(group.members.iter().map(|m| {
                let (read, problem) = match &group.read {
                    Read::Loading => (CohorteProjectRead::Loading, None),
                    Read::Ready(_) => groups.looks.state(m, key.distro.as_deref()),
                    Read::Failed(problem) => {
                        (CohorteProjectRead::Unavailable, Some(problem.clone()))
                    }
                };
                CohorteProjectState {
                    project_id: m.project_id.clone(),
                    read,
                    revision: group.revision,
                    problem,
                    source: group.id,
                    talks: document
                        .filter(|_| read == CohorteProjectRead::Ready)
                        .map(|d| d.talks.is_some()),
                }
            }));
        }
        projects.sort_by(|a, b| a.project_id.cmp(&b.project_id));
        // Stable: each document keeps Cohorte's order among the ones it dates alike.
        talks.sort_by_key(|talk| std::cmp::Reverse(talk.at));
        CohorteSnapshot {
            planned: groups.planned,
            projects,
            tickets: lane::ordered(rows),
            talks,
            epics: epic::ordered(epics),
        }
    }

    /// The epic in the last known state of a `ready` project, and whether the feed names a run
    /// of it.
    fn locate_epic(&self, project_id: &str, id: &str) -> Option<(Located, bool)> {
        let groups = self.lock();
        groups.by_key.iter().find_map(|(key, group)| {
            let Read::Ready(document) = &group.read else {
                return None;
            };
            let (member, has_run) = epic::named(document, &group.members, project_id, id)?;
            let found = Located {
                key: key.clone(),
                root: member.written.clone(),
                feature_id: None,
                lost: false,
            };
            Some((found, has_run))
        })
    }

    /// The ticket in the last known state of a `ready` project; an epic is not one.
    fn locate(&self, project_id: &str, id: &str) -> Option<Located> {
        let groups = self.lock();
        groups.by_key.iter().find_map(|(key, group)| {
            let Read::Ready(document) = &group.read else {
                return None;
            };
            let (roots, entries) = lane::entries(document, &group.members);
            let entry = entries
                .into_iter()
                .filter(|e| e.ticket.and_then(|t| t.kind.as_deref()) != Some("epic"))
                .find(|e| e.member.project_id == project_id && e.id == id)?;
            Some(Located {
                key: key.clone(),
                root: entry.member.written.clone(),
                feature_id: entry.feature.map(|f| f.id.clone()),
                lost: lane::is_lost(document, &roots, &entry),
            })
        })
    }

    /// FR-6: every stream, look and child stops; none starts afterwards.
    fn stop_all(&self) {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let (workers, looker): (Vec<Worker>, _) = {
            let mut groups = self.lock();
            groups.closed = true;
            let looker = groups.looks.stop();
            let workers = groups
                .by_key
                .values_mut()
                .filter_map(|g| g.worker.take())
                .collect();
            (workers, looker)
        };
        if let Some(looker) = looker {
            let _ = looker.join();
        }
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
                    },
                    CohorteProjectState {
                        project_id: "p2".into(),
                        read: CohorteProjectRead::Unavailable,
                        revision: 0,
                        problem: Some(CohorteProblem::NoAnswer),
                        source: 2,
                        talks: Some(false),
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
}
