//! FR-4: whose account keeps the tickets of a project that has none in its own folder. A look reads
//! each other Claude account's folder, from its stream's last state or one short `watch`, on one
//! thread at a time.

use super::document::Document;
use super::problem::CohorteProblem;
use super::stream::{Report, Source, Worker};
use super::{lane, talk, CohorteProjectRead, GroupKey, Hub, Member, Read};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::JoinHandle;

/// A Claude account, as a place to look.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Candidate {
    account_id: String,
    /// Its `CLAUDE_CONFIG_DIR`; `None` = the built-in account.
    folder: Option<String>,
    /// What *Read them with* writes in `cohorteDir` for a project on this host.
    written: Option<String>,
}

impl Candidate {
    /// `builtin_dir`: the built-in account's folder on this host.
    pub(super) fn new(account_id: &str, folder: Option<String>, builtin_dir: Option<&str>) -> Self {
        Candidate {
            account_id: account_id.into(),
            written: folder.clone().or_else(|| builtin_dir.map(String::from)),
            folder,
        }
    }

    /// A distro's built-in folder cannot be named from the host.
    fn problem(&self, distro: Option<&str>) -> CohorteProblem {
        CohorteProblem::OtherAccount {
            account_id: self.account_id.clone(),
            folder: match distro {
                Some(_) => self.folder.clone(),
                None => self.written.clone(),
            },
        }
    }
}

struct Look {
    /// Tells a result from a look queued before this one.
    token: u64,
    key: GroupKey,
    member: Member,
    /// Queued or being read.
    pending: bool,
    /// A first look ended: later ones are silent.
    looked: bool,
    found: Option<Candidate>,
}

#[derive(Default)]
pub(super) struct Looks {
    accounts: Vec<Candidate>,
    by_project: BTreeMap<String, Look>,
    tokens: u64,
    running: bool,
    thread: Option<JoinHandle<()>>,
}

/// The one-shot reads in flight: what ends them when the app stops.
#[derive(Default)]
pub(super) struct Reads {
    next: u64,
    cancels: BTreeMap<u64, Sender<Option<Report>>>,
}

impl Reads {
    fn add(&mut self, cancel: Sender<Option<Report>>) -> u64 {
        self.next += 1;
        self.cancels.insert(self.next, cancel);
        self.next
    }

    pub(super) fn cancel_all(&mut self) {
        for cancel in std::mem::take(&mut self.cancels).into_values() {
            let _ = cancel.send(None);
        }
    }
}

impl Looks {
    /// How a member of a `ready` group reads.
    pub(super) fn state(
        &self,
        member: &Member,
        distro: Option<&str>,
    ) -> (CohorteProjectRead, Option<CohorteProblem>) {
        match self.by_project.get(&member.project_id) {
            Some(look) if look.pending && !look.looked => (CohorteProjectRead::Loading, None),
            look => (
                CohorteProjectRead::Ready,
                look.and_then(|l| l.found.as_ref())
                    .map(|found| found.problem(distro)),
            ),
        }
    }

    /// Queues a look for each member with no entry at all in its own folder.
    pub(super) fn want(&mut self, key: &GroupKey, members: &[Member], document: &Document) {
        for member in members.iter().filter(|m| !has_tickets(document, m)) {
            let look = self
                .by_project
                .entry(member.project_id.clone())
                .or_insert_with(|| Look {
                    token: 0,
                    key: key.clone(),
                    member: member.clone(),
                    pending: false,
                    looked: false,
                    found: None,
                });
            if !look.pending {
                self.tokens += 1;
                look.token = self.tokens;
                look.pending = true;
            }
        }
    }

    /// `want`, for the members no look has covered yet.
    pub(super) fn want_new(&mut self, key: &GroupKey, members: &[Member], document: &Document) {
        let new: Vec<Member> = members
            .iter()
            .filter(|m| !self.by_project.contains_key(&m.project_id))
            .cloned()
            .collect();
        self.want(key, &new, document);
    }

    /// The project's own folder now has something: the other account no longer matters.
    pub(super) fn drop_with_tickets(&mut self, members: &[Member], document: &Document) {
        for member in members {
            // Only a project with a result needs `has_tickets`, which resolves every root.
            if self.by_project.contains_key(&member.project_id) && has_tickets(document, member) {
                self.by_project.remove(&member.project_id);
            }
        }
    }

    /// The registries changed: what no longer matches them is dropped.
    pub(super) fn reconcile(
        &mut self,
        accounts: Vec<Candidate>,
        still_there: impl Fn(&GroupKey, &Member) -> bool,
    ) {
        if self.accounts != accounts {
            self.by_project.clear();
            self.accounts = accounts;
        }
        self.by_project
            .retain(|_, look| still_there(&look.key, &look.member));
    }

    /// Gives back the thread to join.
    pub(super) fn stop(&mut self) -> Option<JoinHandle<()>> {
        self.thread.take()
    }

    fn still_wanted(&self, project_id: &str, token: u64) -> bool {
        self.by_project
            .get(project_id)
            .is_some_and(|look| look.token == token)
    }
}

/// A ticket, a feature or a conversation under the member's root; epics and finished tickets count.
pub(super) fn has_tickets(document: &Document, member: &Member) -> bool {
    !lane::entries(document, std::slice::from_ref(member))
        .1
        .is_empty()
        || talk::has_talks(document, member)
}

fn same_folder(a: Option<&str>, b: Option<&str>) -> bool {
    a.map(Path::new) == b.map(Path::new)
}

struct Job {
    token: u64,
    key: GroupKey,
    member: Member,
}

impl Hub {
    /// Starts the look thread when something is queued and none runs.
    pub(super) fn start_looking(self: &Arc<Self>, looks: &mut Looks) {
        if looks.running || !looks.by_project.values().any(|l| l.pending) {
            return;
        }
        looks.running = true;
        let hub = self.clone();
        looks.thread = Some(std::thread::spawn(move || hub.look()));
    }

    fn look(self: Arc<Self>) {
        loop {
            let jobs: Vec<Job> = {
                let mut groups = self.lock();
                let jobs: Vec<Job> = groups
                    .looks
                    .by_project
                    .values()
                    .filter(|l| l.pending)
                    .map(|l| Job {
                        token: l.token,
                        key: l.key.clone(),
                        member: l.member.clone(),
                    })
                    .collect();
                if groups.closed || jobs.is_empty() {
                    groups.looks.running = false;
                    return;
                }
                jobs
            };
            // Projects sharing a candidate folder share its one read.
            let mut read = BTreeMap::new();
            for job in jobs {
                let id = &job.member.project_id;
                if !self.lock().looks.still_wanted(id, job.token) {
                    continue;
                }
                let found = self.find(&job, &mut read);
                {
                    let mut groups = self.lock();
                    if groups.closed {
                        groups.looks.running = false;
                        return;
                    }
                    if let Some(look) = groups
                        .looks
                        .by_project
                        .get_mut(id)
                        .filter(|l| l.token == job.token)
                    {
                        look.pending = false;
                        look.looked = true;
                        look.found = found;
                    }
                }
                // A first look ending makes the project `ready`.
                self.want_trackers();
                self.publish();
            }
        }
    }

    /// The first account, in registry order, whose folder has tickets for the member.
    fn find(
        &self,
        job: &Job,
        read: &mut BTreeMap<GroupKey, Option<Document>>,
    ) -> Option<Candidate> {
        let accounts = self.lock().looks.accounts.clone();
        accounts.into_iter().find(|account| {
            if same_folder(account.folder.as_deref(), job.key.folder.as_deref()) {
                return false;
            }
            let key = GroupKey {
                folder: account.folder.clone(),
                distro: job.key.distro.clone(),
            };
            read.entry(key.clone())
                .or_insert_with(|| self.document_of(&key))
                .as_ref()
                .is_some_and(|document| has_tickets(document, &job.member))
        })
    }

    /// What a folder says now: its stream's last state, else one short read.
    pub(super) fn document_of(&self, key: &GroupKey) -> Option<Document> {
        {
            let groups = self.lock();
            if groups.closed {
                return None;
            }
            match groups.by_key.get(key).map(|g| &g.read) {
                Some(Read::Ready(document)) => return Some(document.clone()),
                Some(Read::Failed(_)) => return None,
                // Nothing read yet: there is no last state to answer from.
                Some(Read::Loading) | None => {}
            }
        }
        self.read_once(key)
    }

    /// One `watch`: its first answer, then it is killed. `None` when it fails or the app stops.
    fn read_once(&self, key: &GroupKey) -> Option<Document> {
        let source = Source {
            distro: key.distro.clone(),
            ..Source::from((self.launcher)(key))
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let read = {
            let mut groups = self.lock();
            if groups.closed {
                return None;
            }
            groups.reads.add(tx.clone())
        };
        let worker = Worker::start(source, self.timing, move |report| {
            let _ = tx.send(Some(report));
        });
        let answer = rx.recv().ok().flatten();
        worker.stop();
        self.lock().reads.cancels.remove(&read);
        match answer? {
            Report::Ready(document) => Some(document),
            Report::Failed(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_to_write_for_a_local_the_built_in_and_a_wsl_account() {
        let folder = |candidate: &Candidate, distro| {
            let CohorteProblem::OtherAccount { folder, .. } = candidate.problem(distro) else {
                panic!("not another account");
            };
            folder
        };
        let work = Candidate::new("work", Some("/cfg/work".into()), Some("/home/u/.claude"));
        let built_in = Candidate::new("default", None, Some("/home/u/.claude"));
        assert_eq!(folder(&work, None), Some("/cfg/work".into()));
        assert_eq!(folder(&work, Some("Ubuntu")), Some("/cfg/work".into()));
        assert_eq!(folder(&built_in, None), Some("/home/u/.claude".into()));
        assert_eq!(folder(&built_in, Some("Ubuntu")), None);
    }

    #[test]
    fn a_project_with_only_a_conversation_has_something_in_its_folder() {
        let line = r#"{"schema":"cohorte.watch-event/1","type":"hello",
            "talks":[{"project":{"root":"/w/a"},"runId":"r-1","state":"writing"}]}"#;
        let super::super::document::Hello::Read(document) =
            super::super::document::parse_hello(line)
        else {
            panic!("not a hello");
        };
        assert!(has_tickets(&document, &Member::new("a", "a", "/w/a")));
        assert!(!has_tickets(&document, &Member::new("b", "b", "/w/b")));
    }

    #[test]
    fn two_spellings_of_one_folder_are_the_same_folder() {
        assert!(same_folder(Some("/a/b"), Some("/a/b/")));
        assert!(same_folder(None, None));
        assert!(!same_folder(Some("/a"), None));
    }
}

#[cfg(test)]
#[path = "elsewhere_tests.rs"]
mod process_tests;
