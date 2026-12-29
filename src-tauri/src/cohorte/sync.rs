//! Sync with the tracker (specs/sync-the-tickets-with-jira-from-the-cohorte-view.md): which
//! projects have one (FR-1), the one queue (FR-2), the run and its answer (FR-3, FR-4), and what
//! each project shows of it.

use super::act::{self, Acting, Limits, Sentences};
use super::command::Kind;
use super::read;
use super::synced::Synced;
use super::{CohorteProjectRead, CohorteSync, CohorteSyncState, GroupKey, Hub};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

/// Cohorte allows itself 15 minutes for the read, then up to 5 for each epic it sends back.
pub(super) const LIMITS: Limits = Limits::new(Duration::from_secs(30 * 60), 8 * 1024 * 1024);

/// Not a valid ticket id, so it never meets one.
const CLAIM: &str = ":sync";

const SAID: Sentences = Sentences {
    not_started: "Cohorte did not start. Nothing was read.",
    unconfirmed: "Cohorte did not confirm the sync. The list shows what it reports.",
};
const STILL_RUNNING: &str = "The last sync of this project is still running. Nothing was started.";

/// How one `cohorte` run of a group is built.
pub(super) type SharedCommands =
    Arc<dyn Fn(Kind, &GroupKey, &[String]) -> CommandBuilder + Send + Sync>;

/// What reading trackers and syncing run with. A hub without them does neither.
#[derive(Clone)]
pub(super) struct Tools {
    pub(super) commands: SharedCommands,
    pub(super) limits: Limits,
    pub(super) acting: Acting,
}

/// The part of the hub's state this file owns.
#[derive(Default)]
pub(super) struct Syncing {
    /// A first *check* happened in this run: trackers may be read.
    checked: bool,
    /// Per project, the source already asked about since the last *check*.
    asked: HashMap<String, u64>,
    /// Per project, what its last good read said, and for which source: whether it is Jira.
    known: HashMap<String, (u64, bool)>,
    to_read: VecDeque<String>,
    reading: bool,
    queue: VecDeque<String>,
    running: Option<String>,
    pulling: bool,
    errors: HashMap<String, String>,
    pub(super) synced: Synced,
}

impl Syncing {
    pub(super) fn checked(&mut self) {
        self.checked = true;
        self.asked.clear();
    }

    /// Whether a first *check* happened: from then on a new project is looked at before it
    /// can be offered.
    pub(super) fn was_checked(&self) -> bool {
        self.checked
    }

    /// Quitting: what waited is dropped.
    pub(super) fn stop(&mut self) {
        self.queue.clear();
        self.to_read.clear();
    }

    fn is_jira(&self, project_id: &str, source: u64) -> bool {
        self.known.get(project_id) == Some(&(source, true))
    }

    /// What an offered project shows; `None` when it has no tracker.
    pub(super) fn shown(
        &self,
        project_id: &str,
        source: u64,
        key: &GroupKey,
    ) -> Option<CohorteSync> {
        if !self.is_jira(project_id, source) {
            return None;
        }
        let state = if self.running.as_deref() == Some(project_id) {
            CohorteSyncState::Running
        } else if self.queue.iter().any(|id| id == project_id) {
            CohorteSyncState::Waiting
        } else {
            CohorteSyncState::Idle
        };
        let idle = state == CohorteSyncState::Idle;
        Some(CohorteSync {
            state,
            at: self.synced.at(project_id, key),
            error: self.errors.get(project_id).filter(|_| idle).cloned(),
        })
    }

    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        self.pulling
    }

    #[cfg(test)]
    pub(super) fn reading_trackers(&self) -> bool {
        self.reading
    }

    #[cfg(test)]
    pub(super) fn knows(&self, project_id: &str) -> bool {
        self.known.contains_key(project_id)
    }
}

/// A project of a `ready` group, as it reads now.
struct Ready {
    project_id: String,
    name: String,
    key: GroupKey,
    source: u64,
    /// As `--project` takes it.
    root: String,
    /// Its tickets are kept by another account.
    elsewhere: bool,
}

impl super::Groups {
    fn ready(&self) -> Vec<Ready> {
        let mut ready = Vec::new();
        for (key, group) in &self.by_key {
            if !matches!(group.read, super::Read::Ready(_)) {
                continue;
            }
            for member in &group.members {
                let (read, problem) = self.looks.state(member, key.distro.as_deref());
                if read == CohorteProjectRead::Ready {
                    ready.push(Ready {
                        project_id: member.project_id.clone(),
                        name: member.name.clone(),
                        key: key.clone(),
                        source: group.id,
                        root: read::project_argument(&member.written, key.distro.as_deref()),
                        elsewhere: problem.is_some(),
                    });
                }
            }
        }
        ready
    }

    fn ready_one(&self, project_id: &str) -> Option<Ready> {
        self.ready()
            .into_iter()
            .find(|r| r.project_id == project_id)
    }

    fn offered(&self) -> Vec<Ready> {
        let mut ready = self.ready();
        ready.retain(|r| !r.elsewhere && self.syncing.is_jira(&r.project_id, r.source));
        ready
    }
}

fn argv(verb: &str, flags: &[&str], root: &str) -> Vec<String> {
    ["ticket", verb]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["--project", root])
        .map(String::from)
        .collect()
}

/// FR-3.
pub(super) fn pull_args(root: &str) -> Vec<String> {
    argv("pull", &["--json", "--no-interactive"], root)
}

/// FR-1: whether this read says Jira; `None` when it failed.
fn says_jira(tools: &Tools, key: &GroupKey, root: &str) -> Option<bool> {
    let args = argv("list", &["--json"], root);
    let out = read::succeeded((tools.commands)(Kind::Read, key, &args)).ok()?;
    let value: Value = serde_json::from_slice(&out).ok()?;
    act::is_schema(&value, "cohorte.ticket-list/")
        .then(|| value["provider"].as_str() == Some("jira"))
}

/// FR-4: by the content, not the exit code.
fn answer(out: &[u8]) -> Result<(), String> {
    let unconfirmed = || SAID.unconfirmed.to_string();
    let value: Value = serde_json::from_slice(out).map_err(|_| unconfirmed())?;
    if let Some(refused) = act::refusal(&value, SAID.unconfirmed) {
        return Err(refused.message);
    }
    act::is_schema(&value, "cohorte.ticket-list/")
        .then_some(())
        .ok_or_else(unconfirmed)
}

impl Hub {
    pub(super) fn enable_sync(&self, tools: Tools, store: Option<PathBuf>) {
        self.lock().syncing.synced = Synced::load(store);
        let _ = self.tools.set(tools);
    }

    /// FR-1: queues a read for each `ready` project whose source was not asked yet.
    pub(super) fn want_trackers(self: &Arc<Self>) {
        if self.tools.get().is_none() {
            return;
        }
        let mut groups = self.lock();
        if groups.closed || !groups.syncing.checked {
            return;
        }
        let ready = groups.ready();
        let syncing = &mut groups.syncing;
        for project in ready {
            if syncing.asked.get(&project.project_id) == Some(&project.source) {
                continue;
            }
            syncing
                .asked
                .insert(project.project_id.clone(), project.source);
            if !syncing.to_read.contains(&project.project_id) {
                syncing.to_read.push_back(project.project_id);
            }
        }
        if !syncing.reading && !syncing.to_read.is_empty() {
            syncing.reading = true;
            let hub = self.clone();
            std::thread::spawn(move || hub.read_trackers());
        }
    }

    /// One project at a time.
    fn read_trackers(self: Arc<Self>) {
        let Some(tools) = self.tools.get() else {
            return;
        };
        loop {
            let project = {
                let mut groups = self.lock();
                let next = (!groups.closed)
                    .then(|| groups.syncing.to_read.pop_front())
                    .flatten();
                let Some(id) = next else {
                    groups.syncing.reading = false;
                    return;
                };
                match groups.ready_one(&id) {
                    Some(project) => project,
                    // Asked again once it is ready.
                    None => {
                        groups.syncing.asked.remove(&id);
                        continue;
                    }
                }
            };
            let answer = {
                let _tracking = self.tracking.lock().unwrap_or_else(PoisonError::into_inner);
                // `stop_all` takes it once closed: no read starts afterwards.
                if self.lock().closed {
                    continue;
                }
                says_jira(tools, &project.key, &project.root)
            };
            let Some(jira) = answer else {
                continue;
            };
            {
                let mut groups = self.lock();
                let current = groups.by_key.get(&project.key).is_some_and(|group| {
                    group.id == project.source
                        && group
                            .members
                            .iter()
                            .any(|m| m.project_id == project.project_id)
                });
                if !current {
                    continue;
                }
                groups
                    .syncing
                    .known
                    .insert(project.project_id, (project.source, jira));
            }
            self.publish();
        }
    }

    /// `francois:cohorte:sync`. Returns at once.
    pub(super) fn sync(self: &Arc<Self>, project_id: Option<&str>) -> Result<(), AppError> {
        {
            let mut groups = self.lock();
            let mut asked = groups.offered();
            asked.retain(|r| project_id.is_none_or(|id| r.project_id == id));
            if groups.closed || asked.is_empty() {
                return Err(AppError::new(ErrorCode::InvalidInput, "no project to sync"));
            }
            asked.sort_by_cached_key(|r| (r.name.to_lowercase(), r.project_id.clone()));
            let syncing = &mut groups.syncing;
            for project in asked {
                let id = project.project_id;
                if syncing.running.as_ref() == Some(&id) || syncing.queue.contains(&id) {
                    continue;
                }
                syncing.errors.remove(&id);
                syncing.queue.push_back(id);
            }
            if !syncing.pulling && !syncing.queue.is_empty() {
                syncing.pulling = true;
                let hub = self.clone();
                std::thread::spawn(move || hub.pull_all());
            }
        }
        self.publish();
        Ok(())
    }

    /// FR-2: one sync at a time, whatever the last one's result.
    fn pull_all(self: Arc<Self>) {
        let Some(tools) = self.tools.get() else {
            return;
        };
        loop {
            let project = {
                let mut groups = self.lock();
                let next = (!groups.closed)
                    .then(|| groups.syncing.queue.pop_front())
                    .flatten();
                let Some(id) = next else {
                    groups.syncing.pulling = false;
                    return;
                };
                // A project no longer offered is skipped in silence.
                let Some(project) = groups.offered().into_iter().find(|r| r.project_id == id)
                else {
                    continue;
                };
                groups.syncing.running = Some(id);
                project
            };
            self.publish();
            let Some(result) = self.pull(tools, &project) else {
                return;
            };
            {
                let mut groups = self.lock();
                // Its time is not recorded once Francois is quitting.
                if groups.closed {
                    return;
                }
                let syncing = &mut groups.syncing;
                syncing.running = None;
                match result {
                    Ok(()) => syncing.synced.record(
                        &project.project_id,
                        &project.key,
                        crate::ids::now_ms(),
                    ),
                    Err(why) => {
                        syncing.errors.insert(project.project_id.clone(), why);
                    }
                }
            }
            self.publish();
        }
    }

    /// FR-3: one run. `None`: Francois is quitting and nothing was started.
    fn pull(self: &Arc<Self>, tools: &Tools, project: &Ready) -> Option<Result<(), String>> {
        let Some(claim) = tools.acting.claim(&project.project_id, CLAIM) else {
            return Some(Err(STILL_RUNNING.to_string()));
        };
        let command = (tools.commands)(Kind::Action, &project.key, &pull_args(&project.root));
        let (hub, key) = (Arc::downgrade(self), project.key.clone());
        let started = {
            // `stop_all` holds it while closing: nothing starts after.
            let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
            if self.lock().closed {
                return None;
            }
            // FR-5: the feed announces only a new title or status.
            act::start(command, tools.limits, claim, SAID, move || {
                if let Some(hub) = hub.upgrade() {
                    hub.reread(&key);
                }
            })
        };
        let out = started.and_then(act::Started::wait);
        Some(out.map_err(|e| e.message).and_then(|out| answer(&out)))
    }

    /// The group reads its state again at once.
    fn reread(&self, key: &GroupKey) {
        let groups = self.lock();
        if let Some(worker) = groups.by_key.get(key).and_then(|g| g.worker.as_ref()) {
            worker.reread();
        }
    }
}
