//! The Backlog under its epics (specs/see-the-backlog-under-its-epics-and-an-epic-in-t.md,
//! FR-2..FR-5): done, over, epic of, waits for, progress and the two orders. Pure; only a
//! `grouped` project is read through it. Nothing read here reaches an argv.

use super::document::Ticket;
use super::lane::{quoted, Entry};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const MAX_KEY: usize = 40;
const MAX_WAITS: usize = 50;

/// Cohorte's rule, for progress, *over* and *waits for* alike. An abandoned ticket is not done.
fn is_done(phase: Option<&str>, status: Option<&str>) -> bool {
    phase == Some("done") || matches!(status, Some("done" | "rejected"))
}

/// High, medium, low; anything else is medium.
fn priority_rank(priority: &Value) -> u8 {
    match priority.as_str() {
        Some("high") => 0,
        Some("low") => 2,
        _ => 1,
    }
}

/// The number at the end of a key; a ticket or an epic with none comes last.
pub(super) fn key_number(key: &Value) -> u64 {
    quoted(key.as_str(), MAX_KEY)
        .and_then(|key| {
            let digits = key.len() - key.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            key[key.len() - digits..].parse().ok()
        })
        .unwrap_or(u64::MAX)
}

/// The ids a `dependsOn` names; a wrong type names none.
fn dependencies(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// FR-4: where a ticket goes among the Backlog's, after its project's name and before its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TicketOrder {
    priority: u8,
    waits: bool,
    epic: u64,
    own: u64,
}

/// FR-5: the rejected tickets are left out. Each item is a ticket's phase and status.
pub(super) fn progress<'a>(
    tickets: impl Iterator<Item = (Option<&'a str>, Option<&'a str>)>,
) -> (u32, u32) {
    tickets
        .filter(|(_, status)| *status != Some("rejected"))
        .fold((0, 0), |(done, total), (phase, status)| {
            (done + u32::from(is_done(phase, status)), total + 1)
        })
}

/// One project's ticket, or epic, by id.
type Key<'a> = (&'a str, &'a str);

/// The tickets and epics of one document's members.
pub(super) struct Backlog<'a> {
    epics: HashMap<Key<'a>, &'a Ticket>,
    /// The listed tickets that are not done.
    open: HashSet<Key<'a>>,
    /// The tickets of each epic, epics left out.
    children: HashMap<Key<'a>, Vec<(Option<&'a str>, Option<&'a str>)>>,
}

fn is_epic(ticket: Option<&Ticket>) -> bool {
    ticket.is_some_and(|t| t.kind.as_deref() == Some("epic"))
}

fn phase_and_status<'a>(entry: &Entry<'a>) -> (Option<&'a str>, Option<&'a str>) {
    (
        entry.feature.and_then(|f| f.phase.as_deref()),
        entry.ticket.and_then(|t| t.status.as_deref()),
    )
}

impl<'a> Backlog<'a> {
    pub(super) fn new(entries: &[Entry<'a>]) -> Self {
        let key = |entry: &Entry<'a>| (entry.member.project_id.as_str(), entry.id);
        let epics: HashMap<_, _> = entries
            .iter()
            .filter(|e| is_epic(e.ticket))
            .filter_map(|e| Some((key(e), e.ticket?)))
            .collect();
        let mut open = HashSet::new();
        let mut children: HashMap<Key, Vec<_>> = HashMap::new();
        for entry in entries.iter().filter(|e| !is_epic(e.ticket)) {
            let (phase, status) = phase_and_status(entry);
            if !is_done(phase, status) {
                open.insert(key(entry));
            }
            let parent = entry.ticket.and_then(|t| t.parent.as_str());
            if let Some(parent) = parent {
                let epic = (entry.member.project_id.as_str(), parent);
                children.entry(epic).or_default().push((phase, status));
            }
        }
        Backlog {
            epics,
            open,
            children,
        }
    }

    /// FR-2: the `parent`, when it is a listed epic of the same project.
    pub(super) fn epic_of(&self, entry: &Entry<'a>) -> Option<&'a str> {
        let parent = entry.ticket?.parent.as_str()?;
        self.epics
            .contains_key(&(entry.member.project_id.as_str(), parent))
            .then_some(parent)
    }

    /// The tickets it depends on that are listed and not done, each once.
    pub(super) fn waits_for(&self, entry: &Entry<'a>) -> Vec<&'a str> {
        let project = entry.member.project_id.as_str();
        let Some(ticket) = entry.ticket else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        dependencies(&ticket.depends_on)
            .filter(|id| self.open.contains(&(project, id)) && seen.insert(*id))
            .take(MAX_WAITS)
            .collect()
    }

    pub(super) fn order(&self, entry: &Entry<'a>) -> TicketOrder {
        let project = entry.member.project_id.as_str();
        let epic = self
            .epic_of(entry)
            .and_then(|id| self.epics.get(&(project, id)));
        let ticket = entry.ticket;
        TicketOrder {
            priority: ticket.map_or(1, |t| priority_rank(&t.priority)),
            waits: !self.waits_for(entry).is_empty(),
            epic: epic.map_or(u64::MAX, |e| key_number(&e.key)),
            own: ticket.map_or(u64::MAX, |t| key_number(&t.key)),
        }
    }

    /// FR-5 of an epic.
    pub(super) fn progress_of(&self, epic: &Entry<'a>) -> (u32, u32) {
        progress(self.tickets_of(epic))
    }

    /// FR-3: all its tickets are done; with no ticket, its own status. The run does not count.
    pub(super) fn is_over(&self, epic: &Entry<'a>) -> bool {
        let mut tickets = self.tickets_of(epic).peekable();
        if tickets.peek().is_none() {
            let (_, status) = phase_and_status(epic);
            return matches!(status, Some("done" | "rejected"));
        }
        tickets.all(|(phase, status)| is_done(phase, status))
    }

    fn tickets_of(
        &self,
        epic: &Entry<'a>,
    ) -> impl Iterator<Item = (Option<&'a str>, Option<&'a str>)> + '_ {
        self.children
            .get(&(epic.member.project_id.as_str(), epic.id))
            .into_iter()
            .flatten()
            .copied()
    }
}

/// The same order for the tickets of one epic as `ticket list` gives them: its epic's number is
/// the same for all of them. `all` is the whole list.
pub(super) fn listed_order(all: &[Value], ticket: &Value) -> TicketOrder {
    let waits = dependencies(&ticket["dependsOn"]).any(|id| {
        all.iter().any(|t| {
            t["id"] == id
                && t["type"] != "epic"
                && !is_done(t["feature"]["phase"].as_str(), t["status"].as_str())
        })
    });
    TicketOrder {
        priority: priority_rank(&ticket["priority"]),
        waits,
        epic: 0,
        own: key_number(&ticket["key"]),
    }
}

#[cfg(test)]
#[path = "backlog_tests.rs"]
mod tests;
