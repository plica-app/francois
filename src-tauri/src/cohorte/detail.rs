//! The contract's one-ticket types, and one `cohorte` answer read into them (FR-8, FR-9).

use super::act::{CohorteAction, CohortePending};
use super::answer::{self, CohorteAnswer};
use super::decide::{self, CohorteDecision, CohorteTerminal};
use super::flow::{self, Approval, Published, Run};
use super::lane::{classify, millis, sanitize, sanitize_lines, Facts};
use super::lead_ask::{lead_ask, prose as prose_cut, CohorteLeadAsk};
use super::question::CohorteStageRequest;
use super::{title, CohorteAsk, CohorteTextPart};
use serde::Serialize;
use serde_json::Value;

const MAX_WORD: usize = 40;
const MAX_FACT: usize = 200;
const MAX_NOTE: usize = 300;
const MAX_QUESTION: usize = 1_000;
const MAX_REASON: usize = 2_000;
const MAX_TEXT: usize = 4_000;
const MAX_NOTES: usize = 20_000;
const MAX_LIST: usize = 100;
const MAX_OPTIONS: usize = 20;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteLineId {
    Ticket,
    Plan,
    Checkpoint1,
    Build,
    Review,
    Checkpoint2,
    Verify,
    Ship,
    Merge,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteLineState {
    Done,
    Running,
    Waiting,
    Failed,
    Todo,
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteFlowLine {
    pub id: CohorteLineId,
    pub state: CohorteLineState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl CohorteFlowLine {
    pub(super) fn new(id: CohorteLineId, state: CohorteLineState) -> Self {
        CohorteFlowLine {
            id,
            state,
            model: None,
            verdict: None,
            round: None,
            started_at: None,
            ended_at: None,
            duration_ms: None,
            cost_usd: None,
            note: None,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteQuestion {
    pub question: String,
    pub options: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteTicketAsk {
    pub kind: CohorteAsk,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<CohorteLineId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    pub questions: Vec<CohorteQuestion>,
    /// What can be answered from here (FR-1 of approve-a-plan).
    pub answers: Vec<CohorteAnswer>,
    #[serde(rename = "terminalOnly", skip_serializing_if = "std::ops::Not::not")]
    pub terminal_only: bool,
    /// What a waiting lead asks; only on a `lead` ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead: Option<CohorteLeadAsk>,
    /// What a stage asks, in full; only on a `question` ask, from the second read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<CohorteStageRequest>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteCriterion {
    pub id: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteSurface {
    pub key: String,
    pub tasks: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohortePlan {
    pub summary: String,
    pub criteria: Vec<CohorteCriterion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    pub surfaces: Vec<CohorteSurface>,
    pub risks: Vec<String>,
    pub assumptions: Vec<String>,
    pub coherence: Vec<String>,
    pub questions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohortePullRequest {
    pub number: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteTicketDetail {
    pub id: String,
    pub project_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requester: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub need: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub criteria: Vec<String>,
    pub depends_on: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
    /// Markdown source, to be drawn as Markdown and never as HTML.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// `notes` was shortened to fit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub notes_cut: bool,
    /// What the user answered about this ticket.
    pub feedback: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<CohortePullRequest>,
    pub flow: Vec<CohorteFlowLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<CohorteLineId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<CohorteTicketAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<CohortePlan>,
    pub actions: Vec<CohorteAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<CohortePending>,
    pub decisions: Vec<CohorteDecision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<CohorteTerminal>,
}

/// The two answers FR-1 reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    Autopilot,
    Ticket,
}

impl Answer {
    fn schema(self) -> &'static str {
        match self {
            Answer::Autopilot => "cohorte.autopilot-status/",
            Answer::Ticket => "cohorte.ticket-show/",
        }
    }
}

/// `None`: unreadable, another schema or major, or nothing about a ticket in it.
pub(super) fn parse_answer(bytes: &[u8], answer: Answer) -> Option<Value> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let version = value
        .get("schema")?
        .as_str()?
        .strip_prefix(answer.schema())?;
    let has = |name| value.get(name).is_some_and(Value::is_object);
    (version.split('.').next() == Some("1") && (has("ticket") || has("feature"))).then_some(value)
}

// ---------- reading ----------

/// A one-line text; empty reads as absent.
fn word(value: &Value, max: usize) -> Option<String> {
    let text = sanitize(value.as_str()?, max);
    (!text.is_empty()).then_some(text)
}

/// A title without its marks; blank reads as absent.
fn title_of(value: &Value) -> Option<title::Line> {
    Some(title::line(value.as_str()?, MAX_FACT)).filter(|t| !t.plain.is_empty())
}

/// A one-line note without its marks; blank reads as absent.
fn note(value: &Value) -> Option<String> {
    Some(title::line(value.as_str()?, MAX_NOTE).plain).filter(|t| !t.is_empty())
}

/// The same, line breaks kept.
pub(super) fn prose(value: &Value, max: usize) -> Option<String> {
    let text = sanitize_lines(value.as_str()?, max);
    (!text.is_empty()).then_some(text)
}

/// A block of Markdown. A tab is indentation there; the sanitizer would leave one space of it.
pub(super) fn block(value: &Value, max: usize) -> Option<String> {
    let spaced = Value::from(value.as_str()?.replace('\t', "    "));
    prose(&spaced, max)
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    items(value).filter_map(read).take(MAX_LIST).collect()
}

/// Entries given as text, or as an object with a `text`.
fn texts(value: &Value, read: fn(&Value, usize) -> Option<String>) -> Vec<String> {
    list(value, |v| {
        read(v, MAX_TEXT).or_else(|| read(&v["text"], MAX_TEXT))
    })
}

pub(super) fn at(value: &Value) -> Option<u64> {
    value.as_str().and_then(millis)
}

/// Cohorte dates a ticket by the day: noon UTC shows that day in nearly every zone.
pub(super) fn day_or_instant(value: &Value) -> Option<u64> {
    at(value).or_else(|| at(&Value::from(format!("{}T12:00:00Z", value.as_str()?))))
}

pub(super) fn cost(value: &Value) -> Option<f64> {
    value.as_f64().filter(|c| c.is_finite() && *c >= 0.0)
}

fn small(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|n| u32::try_from(n).ok())
}

fn run(value: &Value) -> Option<Run> {
    Some(Run {
        stage: word(&value["stage"], MAX_WORD)?,
        status: word(&value["status"], MAX_WORD),
        model: word(&value["model"], MAX_WORD),
        verdict: word(&value["verdict"], MAX_WORD),
        round: small(&value["round"]),
        started_at: at(&value["startedAt"]),
        ended_at: at(&value["endedAt"]),
        cost: cost(&value["costUsd"]),
        note: note(&value["note"]),
    })
}

/// The last decision on checkpoint 1, when it approved.
fn approval(decisions: &Value) -> Option<Approval> {
    let last = items(decisions)
        .filter(|d| d["stage"].as_str() == Some("cp1"))
        .last()?;
    (last["chosen"].as_str() == Some("approve")).then(|| Approval {
        at: at(&last["at"]),
        rationale: note(&last["rationale"]),
    })
}

fn question(value: &Value) -> Option<CohorteQuestion> {
    Some(CohorteQuestion {
        question: prose(&value["question"], MAX_QUESTION)?,
        options: items(&value["options"])
            .filter_map(|o| word(o, MAX_NOTE).or_else(|| word(&o["label"], MAX_NOTE)))
            .take(MAX_OPTIONS)
            .collect(),
    })
}

fn questions(waiting: &Value) -> Vec<CohorteQuestion> {
    items(waiting)
        .filter(|w| w["kind"].as_str() == Some("question"))
        .flat_map(|w| {
            let listed: Vec<_> = items(&w["questions"]).filter_map(question).collect();
            if !listed.is_empty() {
                return listed;
            }
            // An entry that only says what it asks.
            prose(&w["what"], MAX_QUESTION)
                .map(|question| CohorteQuestion {
                    question,
                    options: Vec::new(),
                })
                .into_iter()
                .collect()
        })
        .take(MAX_LIST)
        .collect()
}

fn plan(value: &Value) -> Option<CohortePlan> {
    value.is_object().then(|| CohortePlan {
        summary: block(&value["summary"], MAX_TEXT).unwrap_or_default(),
        criteria: list(&value["criteria"], |c| {
            Some(CohorteCriterion {
                id: word(&c["id"], MAX_WORD).unwrap_or_default(),
                text: block(&c["text"], MAX_TEXT)?,
            })
        }),
        contract: block(&value["contract"], MAX_TEXT),
        surfaces: list(&value["surfaces"], |s| {
            Some(CohorteSurface {
                key: word(&s["key"], MAX_FACT)?,
                tasks: texts(&s["tasks"], block),
            })
        }),
        risks: texts(&value["risks"], block),
        assumptions: texts(&value["assumptions"], block),
        coherence: texts(&value["coherence"], block),
        questions: texts(&value["questions"], block),
        size: word(&value["size"], MAX_WORD),
    })
}

fn pull_request(value: &Value) -> Option<CohortePullRequest> {
    Some(CohortePullRequest {
        number: value["number"].as_u64()?,
        state: word(&value["state"], MAX_WORD),
        checks: word(&value["checks"], MAX_WORD),
    })
}

/// The pull request written on the ticket, as `#N` or `N`: its number is all that is known.
fn written_pull_request(value: &Value) -> Option<CohortePullRequest> {
    let number = value.as_u64().or_else(|| {
        let text = value.as_str()?;
        let digits = text.strip_prefix('#').unwrap_or(text);
        // `parse` alone would also read "+349".
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| digits.parse().ok())
            .flatten()
    })?;
    Some(CohortePullRequest {
        number,
        state: None,
        checks: None,
    })
}

/// FR-1 of take-pause-or-stop: what this answer allows now, and what was asked of Cohorte and is
/// not applied yet. `held`: an epic, or a ticket that asks something.
fn offered(value: &Value, held: bool) -> (Vec<CohorteAction>, Option<CohortePending>) {
    use CohorteAction::{Pause, Resume, Stop, Take};
    let nothing = (Vec::new(), None);
    let feature = &value["feature"];
    if held {
        return nothing;
    }
    if !feature.is_object() {
        return match value["ticket"]["status"].as_str() {
            Some("backlog") => (vec![Take], None),
            _ => nothing,
        };
    }
    if feature["phase"].as_str() != Some("autopilot") {
        return nothing;
    }
    // No key at all: a Cohorte that has no such action.
    match value.get("control") {
        Some(Value::Null) => (vec![Pause, Stop], None),
        Some(control) => match control["action"].as_str() {
            Some("pause") => (vec![Resume, Stop], Some(CohortePending::Pause)),
            Some("cancel") => (Vec::new(), Some(CohortePending::Stop)),
            _ => nothing,
        },
        None => nothing,
    }
}

/// The answer's own `lost` wait: its words and date.
fn lost_wait(waiting: &Value) -> (Option<String>, Option<u64>) {
    let Some(wait) = items(waiting).find(|w| w["kind"].as_str() == Some("lost")) else {
        return (None, None);
    };
    let reason = prose(&wait["detail"], MAX_REASON).or_else(|| prose(&wait["what"], MAX_REASON));
    (reason, at(&wait["at"]))
}

/// One answer of [`parse_answer`] as the contract's detail. `lost`: what the last known feed state
/// said of this ticket (`autopilot --status` may not repeat it).
pub(super) fn read_detail(
    value: &Value,
    project_id: &str,
    id: &str,
    lost: bool,
) -> CohorteTicketDetail {
    let (ticket, feature) = (&value["ticket"], &value["feature"]);
    let (checkpoint, rest) = (&feature["checkpoint"], &value["rest"]);
    let phase = feature["phase"].as_str();
    let status = ticket["status"].as_str();
    let pr = &feature["pr"];

    let published = Published {
        phase,
        status,
        has_feature: feature.is_object(),
        has_plan: feature["plan"].is_object(),
        has_pr: pr.is_object(),
        merged: pr["state"].as_str() == Some("MERGED"),
        approval: approval(&feature["decisions"]),
        runs: items(&feature["stages"]).filter_map(run).collect(),
        rounds: small(&feature["rounds"]),
    };

    let mut waits: Vec<&str> = items(&value["waiting"])
        .map(|w| w["kind"].as_str().unwrap_or_default())
        .collect();
    if rest["waiting"].as_str() == Some("lead") {
        waits.push("lead");
    }
    let facts = Facts {
        kind: ticket["type"].as_str(),
        phase,
        status,
        record: feature.is_object(),
        checkpoint: !checkpoint.is_null(),
        waits,
        driver: !feature["driver"].is_null(),
        lost,
    };

    let current = flow::current(&published);
    let ask = classify(&facts).and_then(|(_, ask)| ask).map(|kind| {
        // Nobody drives a lost ticket: it wins over a checkpoint and a question.
        if kind == CohorteAsk::Lost {
            let (reason, since) = lost_wait(&value["waiting"]);
            return CohorteTicketAsk {
                kind,
                line: current,
                checkpoint: None,
                reason,
                since,
                questions: Vec::new(),
                answers: Vec::new(),
                terminal_only: false,
                lead: None,
                request: None,
            };
        }
        // What the agent asks to run, in Cohorte's words.
        if kind == CohorteAsk::Permission {
            let wait = items(&value["waiting"]).find(|w| w["kind"].as_str() == Some("permission"));
            return CohorteTicketAsk {
                kind,
                line: current,
                checkpoint: None,
                reason: wait.and_then(|w| prose(&w["what"], MAX_REASON)),
                since: wait.and_then(|w| at(&w["at"])),
                questions: Vec::new(),
                answers: Vec::new(),
                terminal_only: false,
                lead: None,
                request: None,
            };
        }
        let number = match checkpoint["kind"].as_str().or(phase) {
            Some("cp1") => Some(1),
            Some("cp2") => Some(2),
            Some("cp3") => Some(3),
            _ => None,
        };
        let (answers, terminal_only) = answer::offered(value, kind, number);
        CohorteTicketAsk {
            kind,
            line: current,
            checkpoint: number,
            answers,
            terminal_only,
            lead: (kind == CohorteAsk::Lead)
                .then(|| lead_ask(value))
                .flatten(),
            reason: [&checkpoint["reason"], &rest["reason"], &feature["error"]]
                .into_iter()
                .find_map(|text| prose(text, MAX_REASON)),
            since: at(&checkpoint["openedAt"]),
            questions: questions(&value["waiting"]),
            request: None,
        }
    });
    let flow = flow::flow(&published, Some(flow::state_in_hand(&facts)));
    let (actions, pending) = offered(value, facts.kind == Some("epic") || ask.is_some());

    let mut notes_cut = false;
    // A tab is indentation in Markdown; the sanitizer would leave one space of it.
    let notes = ticket["notes"]
        .as_str()
        .map(|text| Value::String(text.replace('\t', "    ")))
        .and_then(|text| prose_cut(&text, MAX_NOTES, &mut notes_cut));
    let id = sanitize(id, MAX_FACT);
    let fact = |name: &str| word(&ticket[name], MAX_FACT);
    let (title, title_parts) = title_of(&ticket["title"])
        .or_else(|| title_of(&feature["title"]))
        .map_or_else(|| (id.clone(), None), |t| (t.plain, t.parts));
    CohorteTicketDetail {
        project_id: project_id.into(),
        title,
        title_parts,
        id,
        state: sanitize(phase.or(status).unwrap_or_default(), MAX_WORD),
        kind: fact("type"),
        priority: fact("priority"),
        // "?" is Cohorte's word for not sized.
        size: fact("size").filter(|s| s != "?"),
        key: fact("key"),
        requester: fact("requester"),
        need: block(&ticket["need"], MAX_TEXT),
        value: block(&ticket["value"], MAX_TEXT),
        criteria: list(&ticket["criteria"], |c| block(c, MAX_TEXT)),
        depends_on: list(&ticket["dependsOn"], |d| word(d, MAX_FACT)),
        created_at: day_or_instant(&ticket["created"]),
        updated_at: day_or_instant(&ticket["updated"]),
        notes,
        notes_cut,
        feedback: texts(&ticket["feedback"], prose),
        branch: word(&feature["branch"], MAX_FACT),
        worktree: word(&feature["worktree"], MAX_TEXT),
        cost_usd: cost(&feature["costUsd"]),
        rounds: published.rounds,
        // To show only: the flow and the decisions read Cohorte's own record.
        pr: pull_request(pr).or_else(|| written_pull_request(&ticket["pr"])),
        flow,
        current,
        ask,
        plan: plan(&feature["plan"]),
        actions,
        pending,
        decisions: decide::decisions(&decide::situation(value, lost)),
        terminal: None,
    }
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
