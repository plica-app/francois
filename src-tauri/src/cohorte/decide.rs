//! What only a person decides, at a terminal: which decisions a ticket takes now, the command each
//! one types into, and the one terminal per ticket. Nothing here decides anything.

use super::{CohorteAnswer, CohorteTicketAsk, CohorteTicketDetail, GroupKey};
use crate::ipc::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CohorteDecision {
    Validate,
    Reject,
    Ship,
    Correct,
    Merge,
    Defer,
    Reframe,
    Abandon,
    TakeOver,
    Answer,
    /// A plan, approved with no words. Never listed by [`decisions`].
    Approve,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteTerminal {
    pub shell_id: String,
    pub decision: CohorteDecision,
    /// For display only.
    pub command: String,
    /// It only follows a run that goes on without it.
    pub follows: bool,
}

// ---------- what can be decided (FR-1) ----------

/// What one answer says that the decisions depend on.
pub(super) struct Situation<'a> {
    /// The process driving an unfinished feature is gone.
    lost: bool,
    has_feature: bool,
    phase: Option<&'a str>,
    status: Option<&'a str>,
    /// A live process drives the feature.
    driver: bool,
    /// A detached run of Cohorte's is going on.
    pub(super) drive_running: bool,
    cause: Option<&'a str>,
    /// A stage's question or an agent's permission request waits.
    asked: bool,
    answer_at_terminal: bool,
}

/// One answer as a [`Situation`]. `lost`: what the last known feed state said.
pub(super) fn situation(value: &Value, lost: bool) -> Situation<'_> {
    let (feature, checkpoint) = (&value["feature"], &value["feature"]["checkpoint"]);
    let phase = feature["phase"].as_str();
    let waits = |kind: &[&str]| {
        value["waiting"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|w| w["kind"].as_str().is_some_and(|k| kind.contains(&k)))
    };
    let at_terminal = |v: &Value| v["answerAt"].as_str() == Some("terminal");
    Situation {
        lost: (lost || waits(&["lost"]))
            && phase.is_some_and(|p| !matches!(p, "done" | "abandoned")),
        has_feature: feature.is_object(),
        phase,
        status: value["ticket"]["status"].as_str(),
        driver: !feature["driver"].is_null(),
        drive_running: value["drive"]["running"].as_bool() == Some(true),
        cause: checkpoint["cause"].as_str(),
        asked: waits(&["question", "permission"]),
        answer_at_terminal: at_terminal(&value["rest"]) || at_terminal(checkpoint),
    }
}

/// FR-1: in display order, the main one first.
pub(super) fn decisions(at: &Situation) -> Vec<CohorteDecision> {
    use CohorteDecision as D;
    if at.lost {
        return vec![D::TakeOver];
    }
    if at.driver && !at.drive_running {
        return Vec::new();
    }
    let mut found = match (at.phase, at.status) {
        (Some("cp1"), _) => vec![D::Abandon],
        (Some("cp2"), _) if matches!(at.cause, Some("not-converging" | "out-of-reach")) => {
            vec![D::Reframe, D::Defer, D::Abandon]
        }
        (Some("cp2"), _) => vec![D::Reframe, D::Abandon],
        (Some("cp3"), _) => vec![D::Ship, D::Correct, D::Abandon],
        (Some("pr"), _) => vec![D::Merge],
        (_, Some("validate")) if !at.has_feature => vec![D::Validate, D::Reject],
        _ => Vec::new(),
    };
    // `cohorte autopilot` needs a feature to run.
    if at.has_feature && (at.asked || at.answer_at_terminal) {
        found.insert(0, D::Answer);
    }
    found
}

/// What a fresh read allows now: the listed decisions, and `approve` when the ask takes it.
pub(super) fn allowed(detail: &CohorteTicketDetail) -> Vec<CohorteDecision> {
    let mut allowed = detail.decisions.clone();
    let approves = |ask: &CohorteTicketAsk| ask.answers.contains(&CohorteAnswer::Approve);
    if detail.ask.as_ref().is_some_and(approves) {
        allowed.push(CohorteDecision::Approve);
    }
    allowed
}

// ---------- the command (FR-2) ----------

/// The arguments of `cohorte` for a decision, and whether it only follows. `None`: the decision
/// is about a feature and there is none.
pub(super) fn command_of(
    decision: CohorteDecision,
    ticket: &str,
    feature: Option<&str>,
    drive_running: bool,
) -> Option<(Vec<String>, bool)> {
    use CohorteDecision as D;
    let args: Vec<&str> = match decision {
        D::Validate => vec!["ticket", "move", ticket, "backlog"],
        D::Reject => vec!["ticket", "move", ticket, "rejected"],
        D::Ship | D::Approve => vec!["checkpoint", feature?, "approve", "--detach"],
        D::Correct => vec!["checkpoint", feature?, "correct", "--detach"],
        D::Merge => vec!["merge", feature?, "--detach"],
        D::Defer => vec!["checkpoint", feature?, "defer", "--detach"],
        D::Reframe => vec!["checkpoint", feature?, "reframe", "--detach"],
        D::Abandon => vec!["checkpoint", feature?, "abandon"],
        D::TakeOver => vec!["take-over", feature?],
        D::Answer if drive_running => vec!["autopilot", feature?, "--follow"],
        D::Answer => vec!["autopilot", feature?],
    };
    let follows = decision == D::Answer && drive_running;
    Some((args.into_iter().map(String::from).collect(), follows))
}

// ---------- one terminal per ticket (FR-3) ----------

/// Where a ticket's command runs, as its last read said.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub(super) key: GroupKey,
    /// As the project has it.
    pub(super) root: String,
    pub(super) feature: Option<String>,
    pub(super) drive_running: bool,
}

/// A ticket read for a decision.
pub(super) struct Offer {
    pub(super) found: Found,
    pub(super) decisions: Vec<CohorteDecision>,
}

/// The terminals, as this domain needs them.
pub(super) trait Shells {
    /// `None`: closed. `Some(false)`: ended, not closed.
    fn alive(&self, shell_id: &str) -> Option<bool>;
    fn open(
        &self,
        project_id: &str,
        ticket: &str,
        found: &Found,
        args: &[String],
    ) -> Result<String, AppError>;
    fn close(&self, shell_id: &str);
}

type Ticket = (String, String);

#[derive(Default)]
pub(super) struct Terminals {
    open: Mutex<HashMap<Ticket, CohorteTerminal>>,
    /// Held over a ticket's whole opening, so that two calls open one terminal.
    opening: Mutex<HashMap<Ticket, Arc<Mutex<()>>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Terminals {
    /// The ticket's terminal, running or ended but not closed.
    pub(super) fn current(
        &self,
        shells: &dyn Shells,
        project_id: &str,
        ticket: &str,
    ) -> Option<CohorteTerminal> {
        let found = lock(&self.open)
            .get(&(project_id.into(), ticket.into()))
            .cloned();
        found.filter(|t| shells.alive(&t.shell_id).is_some())
    }

    /// `francois:cohorte:decide`. A live terminal is returned whatever is asked; otherwise the
    /// ticket is read and the decision must be one it takes now.
    pub(super) fn decide(
        &self,
        shells: &dyn Shells,
        project_id: &str,
        ticket: &str,
        decision: CohorteDecision,
        read: impl FnOnce() -> Result<Offer, AppError>,
    ) -> Result<CohorteTerminal, AppError> {
        let key: Ticket = (project_id.into(), ticket.into());
        let opening = lock(&self.opening).entry(key.clone()).or_default().clone();
        let _opening = lock(&opening);

        let old = self.current(shells, project_id, ticket);
        if let Some(live) = old
            .as_ref()
            .filter(|t| shells.alive(&t.shell_id) == Some(true))
        {
            return Ok(live.clone());
        }

        let refused =
            || AppError::new(ErrorCode::InvalidInput, "This decision is not possible now");
        let offer = read()?;
        if !offer.decisions.contains(&decision) {
            return Err(refused());
        }
        let found = &offer.found;
        let (args, follows) = command_of(
            decision,
            ticket,
            found.feature.as_deref(),
            found.drive_running,
        )
        .ok_or_else(refused)?;
        let terminal = CohorteTerminal {
            shell_id: shells.open(project_id, ticket, found, &args)?,
            decision,
            command: format!("cohorte {}", args.join(" ")),
            follows,
        };
        lock(&self.open).insert(key, terminal.clone());
        if let Some(ended) = old {
            shells.close(&ended.shell_id);
        }
        Ok(terminal)
    }
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
