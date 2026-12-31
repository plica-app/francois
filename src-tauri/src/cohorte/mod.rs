//! The `cohorte` domain (contract/cohorte-tickets.ts): the list of the tickets Cohorte handles,
//! fed by `cohorte watch --json` alone, one ticket read on demand, what the user asks of it, and
//! the terminal where the user types a decision. Nothing of Cohorte's is opened or saved.
//!  * act      — the one runner of what moves a ticket; take, pause, resume, stop.
//!  * activity — the runs of a ticket and the review's findings, from the detailed read.
//!  * log      — its log, followed while it is on screen: one process at a time.
//!  * answer   — reply, approve, correct, continue, in the user's words.
//!  * lead_ask — what a waiting lead asks.
//!  * question — what a stage asks, from the second read.
//!  * answer_question — answering it, by choices or words.
//!  * talk     — the conversations with the product owner.
//!  * ask      — start, reply to and drop one.
//!  * decide   — what can be decided, its command, and the one terminal per ticket.
//!  * confirm  — a decision taken with a button: its run, and the one yes.
//!  * prompt   — the confirmations Francois recognises.
//!  * read     — the one short command for the chosen ticket.
//!  * detail   — its answer, as the contract's types.
//!  * flow     — the steps and where the ticket stands.
//!  * epic     — epics: their rows, one epic read on demand, what is asked of its run.
//!  * folder   — which projects use Cohorte, which folder, grouping (FR-1..FR-3).
//!  * command  — the argv and environment of every `cohorte` run (FR-2, FR-3).
//!  * stream   — one worker per group, its processes and retries (FR-3..FR-6).
//!  * document — the `hello` line (FR-4).
//!  * lane     — lanes, order, sanitizing (FR-7, FR-8, FR-11).
//!  * backlog  — the Backlog under its epics: who waits, progress, its order.
//!  * problem  — why a project's tickets are not shown.
//!  * elsewhere — the other account that keeps a project's tickets.
//!  * offer    — the folders of this computer to offer for a project.
//!  * sync     — which projects have a tracker, and the queue that reads it again.
//!  * synced   — when each was last synced, the one file of this domain.
//!  * changes  — what a ticket changed: the files, and the diff of one.
//!  * decide_detail — what there is to decide, and the red checks, from the detailed read.
//!  * repair   — lets Cohorte repair the red checks of a pull request.
//!  * commands — the Tauri surface and the app wiring.

mod act;
mod activity;
mod answer;
mod answer_question;
mod ask;
mod backlog;
mod changes;
mod command;
mod commands;
mod confirm;
#[cfg(test)]
mod confirm_tests;
mod decide;
mod decide_detail;
mod detail;
mod document;
mod elsewhere;
mod epic;
mod flow;
mod folder;
#[cfg(test)]
mod formatted_tests;
mod lane;
mod lead_ask;
mod log;
mod offer;
mod problem;
mod prompt;
mod question;
mod read;
mod repair;
mod stream;
mod sync;
#[cfg(test)]
mod sync_tests;
mod synced;
mod talk;
#[cfg(test)]
mod testutil;
mod title;

pub use answer::CohorteAnswer;
pub use answer_question::CohorteQuestionAnswer;
pub use changes::{CohorteFileDiff, CohorteTicketMore};
pub use commands::*;
pub use confirm::CohorteDecisionStep;
pub use decide::{CohorteDecision, CohorteTerminal};
pub use detail::*;
pub use epic::{CohorteEpicAction, CohorteEpicDetail, CohorteEpicRow};
pub use lead_ask::{CohorteLeadAsk, CohorteLeadOption, CohorteLeadQuestion};
pub use problem::CohorteProblem;
pub use question::{CohorteStageOption, CohorteStageQuestion, CohorteStageRequest};
pub use talk::CohorteTalk;
pub use title::CohorteTextPart;

use document::Document;
use elsewhere::{Candidate, Looks, Reads};
pub use offer::{CohorteFolder, CohorteFolders};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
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
    /// Never on a permission: `detail` is then exactly what is asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_parts: Option<Vec<CohorteTextPart>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_since: Option<u64>,
    /// The id of its epic; only in a grouped project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epic: Option<String>,
    /// The listed tickets it depends on that are not done; only in a grouped project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waits_for: Vec<String>,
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
    /// `tracker` and `sync`: both or neither.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracker: Option<CohorteTracker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync: Option<CohorteSync>,
    /// Only on a `ready` project, and only `true`: its Cohorte says each ticket's epic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grouped: Option<bool>,
}

/// A remote tracker Francois knows how to name.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteTracker {
    Jira,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteSyncState {
    Idle,
    /// Asked; another project is being read first.
    Waiting,
    Running,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteSync {
    pub state: CohorteSyncState,
    /// Epoch ms: end of the last successful sync started from Francois.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// Why the last one failed; only when idle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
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
    #[serde(rename = "cohorte.log")]
    Log {
        #[serde(rename = "followId")]
        follow_id: String,
        log: self::log::CohorteLog,
    },
    /// The follow did not start, ended though nobody asked, or could not be read.
    #[serde(rename = "cohorte.logFailed")]
    LogFailed {
        #[serde(rename = "followId")]
        follow_id: String,
    },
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

/// What one planning pass works out.
#[derive(Default)]
struct Plan {
    groups: BTreeMap<GroupKey, Vec<Member>>,
    /// Projects whose own `cohorteDir` cannot be right: in no group, nothing is run for them.
    misplaced: Vec<String>,
    /// The places FR-4 may look.
    accounts: Vec<Candidate>,
    /// Every registered project id, to drop the sync times of the others. `None`: keep all.
    registered: Option<BTreeSet<String>>,
}

#[derive(Default)]
struct Groups {
    by_key: BTreeMap<GroupKey, Group>,
    misplaced: Vec<String>,
    /// The one-shot reads in flight, of a look or of an offer.
    reads: Reads,
    next_id: u64,
    revisions: u64,
    closed: bool,
    planned: bool,
    checked_at: Option<Instant>,
    /// A *check* came while there was no group to carry it.
    check_waiting: bool,
    looks: Looks,
    syncing: sync::Syncing,
}

/// Every group's last state, and the workers keeping it up to date.
struct Hub {
    groups: Mutex<Groups>,
    /// Held by `apply` and `stop_all` until the workers they retire are gone, so exit cannot
    /// overtake a regrouping and orphan its processes. No worker ever takes it.
    changing: Mutex<()>,
    /// Held for a whole lookup of folders to offer: one at a time, and `stop_all` waits for it.
    offering: Mutex<()>,
    /// Held for each tracker read, so that `stop_all` waits for the one in flight.
    tracking: Mutex<()>,
    /// The last snapshot sent; held across compute and emit so an older one never lands last.
    sent: Mutex<CohorteSnapshot>,
    launcher: Launcher,
    sink: Sink,
    timing: Timing,
    /// The terminal open on each ticket.
    terminals: decide::Terminals,
    /// The decisions that wait for the user's yes.
    confirms: confirm::Confirms,
    /// Set by `enable_sync`.
    tools: OnceLock<sync::Tools>,
}

impl Hub {
    fn new(launcher: Launcher, sink: Sink, timing: Timing) -> Arc<Hub> {
        Arc::new(Hub {
            groups: Mutex::new(Groups::default()),
            changing: Mutex::new(()),
            offering: Mutex::new(()),
            tracking: Mutex::new(()),
            sent: Mutex::new(CohorteSnapshot::default()),
            launcher,
            sink,
            timing,
            terminals: decide::Terminals::default(),
            confirms: confirm::Confirms::default(),
            tools: OnceLock::new(),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Groups> {
        self.groups.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    fn apply(self: &Arc<Self>, plan: BTreeMap<GroupKey, Vec<Member>>, accounts: Vec<Candidate>) {
        let plan = Plan {
            groups: plan,
            accounts,
            ..Plan::default()
        };
        self.apply_plan(plan, false);
    }

    /// FR-6: make the running groups match `plan`.
    /// `after_check`: the plan was worked out after a *check*, which also covers what it brings.
    fn apply_plan(self: &Arc<Self>, plan: Plan, after_check: bool) {
        let Plan {
            groups: plan,
            misplaced,
            accounts,
            registered,
        } = plan;
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut retired = Vec::new();
        {
            let mut groups = self.lock();
            if groups.closed {
                return;
            }
            groups.planned = true;
            groups.misplaced = misplaced;
            if let Some(registered) = registered {
                groups.syncing.synced.retain(&registered);
            }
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
            // Once checked, any plan can bring a project no look has covered (an account
            // list or a name changed, one added): it is not offered before its look.
            if after_check || groups.syncing.was_checked() {
                let Groups { by_key, looks, .. } = &mut *groups;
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
        self.want_trackers();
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
        self.want_trackers();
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
            groups.syncing.checked();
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
        self.want_trackers();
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
                let sync = (read == CohorteProjectRead::Ready && problem.is_none())
                    .then(|| groups.syncing.shown(&m.project_id, group.id, key))
                    .flatten();
                CohorteProjectState {
                    project_id: m.project_id.clone(),
                    read,
                    revision: group.revision,
                    problem,
                    source: group.id,
                    talks: document
                        .filter(|_| read == CohorteProjectRead::Ready)
                        .map(|d| d.talks.is_some()),
                    tracker: sync.as_ref().map(|_| CohorteTracker::Jira),
                    sync,
                    grouped: document
                        .filter(|d| read == CohorteProjectRead::Ready && d.grouped)
                        .map(|_| true),
                }
            }));
        }
        projects.extend(groups.misplaced.iter().map(|id| CohorteProjectState {
            project_id: id.clone(),
            read: CohorteProjectRead::Unavailable,
            revision: 0,
            problem: Some(CohorteProblem::WrongFolder),
            // Group ids start at 1: read from no stream.
            source: 0,
            talks: None,
            tracker: None,
            sync: None,
            grouped: None,
        }));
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

    /// The epic in the last known state of a `ready` project, and what the feed says of it.
    fn locate_epic(&self, project_id: &str, id: &str) -> Option<(Located, epic::Seen)> {
        let groups = self.lock();
        groups.by_key.iter().find_map(|(key, group)| {
            let Read::Ready(document) = &group.read else {
                return None;
            };
            let (member, seen) = epic::named(document, &group.members, project_id, id)?;
            let found = Located {
                key: key.clone(),
                root: member.written.clone(),
                feature_id: None,
                lost: false,
            };
            Some((found, seen))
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
        // A confirmation left open is hung up unanswered.
        self.confirms.close_all();
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let (workers, looker): (Vec<Worker>, _) = {
            let mut groups = self.lock();
            groups.closed = true;
            groups.reads.cancel_all();
            // A sync in progress is not waited for: it goes on without Francois.
            groups.syncing.stop();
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
        // The lookup in flight has killed its read by the time it lets go.
        drop(self.offering.lock().unwrap_or_else(PoisonError::into_inner));
        // The tracker read in flight ends within the read limits; none starts after `closed`.
        drop(self.tracking.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

#[cfg(test)]
mod hub_tests;
