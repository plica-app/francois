//! The runs a ticket made and what its review found
//! (specs/follow-a-ticket-live-in-an-activity-tab.md): `feature.stages`, `detail.findings` and
//! `detail.deferred` of `ticket show --detail`, read into the contract's shapes. Every text comes
//! from an agent and is sanitized (SEC-1). Pure.

use super::detail::{at, cost};
use super::lane::{sanitize, sanitize_lines};
use super::lead_ask::{fit, items};
use super::{title, CohorteTextPart};
use serde::Serialize;
use serde_json::Value;

const MAX_RUNS: usize = 200;
const MAX_FINDINGS: usize = 100;
const MAX_ID: usize = 200;
const MAX_WORD: usize = 40;
const MAX_NOTE: usize = 300;
const MAX_PLACE: usize = 1_000;
const MAX_PROBLEM: usize = 4_000;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteRunState {
    Running,
    Done,
    Failed,
    Stopped,
    /// A word this build does not know, or none.
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteRun {
    pub id: String,
    pub stage: String,
    pub state: CohorteRunState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_parts: Option<Vec<CohorteTextPart>>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteFinding {
    pub severity: String,
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub problem: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteActivity {
    pub runs: Vec<CohorteRun>,
    pub findings: Vec<CohorteFinding>,
    pub left_aside: Vec<CohorteFinding>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// One line without its escapes; empty reads as absent. Shared with the log, so that a run's id
/// is the same in both.
pub(super) fn one_line(value: &Value, max: usize, cut: &mut bool) -> Option<String> {
    let text = crate::ansi::strip(value.as_str()?);
    let text = sanitize(&text, usize::MAX);
    fit(text.trim().to_string(), max, cut)
}

/// The same, line breaks kept.
pub(super) fn lines(value: &Value, max: usize, cut: &mut bool) -> Option<String> {
    let text = crate::ansi::strip(value.as_str()?);
    fit(sanitize_lines(&text, usize::MAX), max, cut)
}

pub(super) fn run_id(value: &Value, cut: &mut bool) -> Option<String> {
    one_line(value, MAX_ID, cut)
}

pub(super) fn stage_word(value: &Value, cut: &mut bool) -> Option<String> {
    one_line(value, MAX_WORD, cut)
}

/// A run's note without its escapes and its marks, and its parts; blank reads as absent.
fn note(value: &Value, cut: &mut bool) -> (Option<String>, Option<Vec<CohorteTextPart>>) {
    let Some(text) = value.as_str() else {
        return (None, None);
    };
    let note = title::line(&crate::ansi::strip(text), MAX_NOTE);
    *cut |= note.cut;
    (Some(note.plain).filter(|n| !n.is_empty()), note.parts)
}

/// `None`: no id or no stage to show it under.
fn run(value: &Value, cut: &mut bool) -> Option<CohorteRun> {
    let (note, note_parts) = note(&value["note"], cut);
    Some(CohorteRun {
        id: run_id(&value["runId"], cut)?,
        stage: stage_word(&value["stage"], cut)?,
        state: match value["status"].as_str() {
            Some("running") => CohorteRunState::Running,
            Some("done") => CohorteRunState::Done,
            Some("failed") => CohorteRunState::Failed,
            Some("stopped") => CohorteRunState::Stopped,
            _ => CohorteRunState::Unknown,
        },
        model: one_line(&value["model"], MAX_WORD, cut),
        verdict: one_line(&value["verdict"], MAX_WORD, cut),
        started_at: at(&value["startedAt"]),
        ended_at: at(&value["endedAt"]),
        cost_usd: cost(&value["costUsd"]),
        note,
        note_parts,
    })
}

fn findings(value: &Value, cut: &mut bool) -> Vec<CohorteFinding> {
    let mut findings: Vec<_> = items(value)
        .filter_map(|value| {
            Some(CohorteFinding {
                severity: one_line(&value["severity"], MAX_WORD, cut)?,
                problem: lines(&value["problem"], MAX_PROBLEM, cut)?,
                place: one_line(&value["where"], MAX_PLACE, cut),
            })
        })
        .collect();
    *cut |= findings.len() > MAX_FINDINGS;
    findings.truncate(MAX_FINDINGS);
    findings
}

/// `None`: Cohorte has not taken the ticket, or does not publish its detail.
pub(super) fn activity(answer: &Value) -> Option<CohorteActivity> {
    let (feature, detail) = (&answer["feature"], &answer["detail"]);
    if !feature.is_object() || !detail.is_object() {
        return None;
    }
    let mut cut = false;
    // The merges of the default branch are no work of the ticket.
    let mut runs: Vec<_> = items(&feature["stages"])
        .filter(|stage| stage["stage"].as_str() != Some("sync"))
        .filter_map(|stage| run(stage, &mut cut))
        .collect();
    if runs.len() > MAX_RUNS {
        cut = true;
        runs.drain(..runs.len() - MAX_RUNS);
    }
    Some(CohorteActivity {
        runs,
        findings: findings(&detail["findings"], &mut cut),
        left_aside: findings(&detail["deferred"], &mut cut),
        cut,
    })
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
