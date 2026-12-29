//! The contract's one-ticket types, and one `cohorte` answer read into them (FR-8, FR-9).

use super::act::{CohorteAction, CohortePending};
use super::answer::{self, CohorteAnswer};
use super::decide::{self, CohorteDecision, CohorteTerminal};
use super::flow::{self, Approval, Published, Run};
use super::lane::{classify, millis, sanitize, sanitize_lines, Facts};
use super::lead_ask::{lead_ask, CohorteLeadAsk};
use super::{title, CohorteAsk};
use serde::Serialize;
use serde_json::Value;

const MAX_WORD: usize = 40;
const MAX_FACT: usize = 200;
const MAX_NOTE: usize = 300;
const MAX_QUESTION: usize = 1_000;
const MAX_REASON: usize = 2_000;
const MAX_TEXT: usize = 4_000;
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
fn title_of(value: &Value) -> Option<String> {
    Some(title::plain(value.as_str()?)).filter(|t| !t.is_empty())
}

/// The same, line breaks kept.
fn prose(value: &Value, max: usize) -> Option<String> {
    let text = sanitize_lines(value.as_str()?, max);
    (!text.is_empty()).then_some(text)
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    items(value).filter_map(read).take(MAX_LIST).collect()
}

/// Entries given as text, or as an object with a `text`.
fn texts(value: &Value) -> Vec<String> {
    list(value, |v| {
        prose(v, MAX_TEXT).or_else(|| prose(&v["text"], MAX_TEXT))
    })
}

fn at(value: &Value) -> Option<u64> {
    value.as_str().and_then(millis)
}

/// Cohorte dates a ticket by the day: noon UTC shows that day in nearly every zone.
fn day_or_instant(value: &Value) -> Option<u64> {
    at(value).or_else(|| at(&Value::from(format!("{}T12:00:00Z", value.as_str()?))))
}

fn cost(value: &Value) -> Option<f64> {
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
        note: word(&value["note"], MAX_NOTE),
    })
}

/// The last decision on checkpoint 1, when it approved.
fn approval(decisions: &Value) -> Option<Approval> {
    let last = items(decisions)
        .filter(|d| d["stage"].as_str() == Some("cp1"))
        .last()?;
    (last["chosen"].as_str() == Some("approve")).then(|| Approval {
        at: at(&last["at"]),
        rationale: word(&last["rationale"], MAX_NOTE),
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
        summary: prose(&value["summary"], MAX_TEXT).unwrap_or_default(),
        criteria: list(&value["criteria"], |c| {
            Some(CohorteCriterion {
                id: word(&c["id"], MAX_WORD).unwrap_or_default(),
                text: prose(&c["text"], MAX_TEXT)?,
            })
        }),
        contract: prose(&value["contract"], MAX_TEXT),
        surfaces: list(&value["surfaces"], |s| {
            Some(CohorteSurface {
                key: word(&s["key"], MAX_FACT)?,
                tasks: texts(&s["tasks"]),
            })
        }),
        risks: texts(&value["risks"]),
        assumptions: texts(&value["assumptions"]),
        coherence: texts(&value["coherence"]),
        questions: texts(&value["questions"]),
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
        }
    });
    let flow = flow::flow(&published, Some(flow::state_in_hand(&facts)));
    let (actions, pending) = offered(value, facts.kind == Some("epic") || ask.is_some());

    let id = sanitize(id, MAX_FACT);
    let fact = |name: &str| word(&ticket[name], MAX_FACT);
    CohorteTicketDetail {
        project_id: project_id.into(),
        title: title_of(&ticket["title"])
            .or_else(|| title_of(&feature["title"]))
            .unwrap_or_else(|| id.clone()),
        id,
        state: sanitize(phase.or(status).unwrap_or_default(), MAX_WORD),
        kind: fact("type"),
        priority: fact("priority"),
        // "?" is Cohorte's word for not sized.
        size: fact("size").filter(|s| s != "?"),
        key: fact("key"),
        requester: fact("requester"),
        need: prose(&ticket["need"], MAX_TEXT),
        value: prose(&ticket["value"], MAX_TEXT),
        criteria: list(&ticket["criteria"], |c| prose(c, MAX_TEXT)),
        depends_on: list(&ticket["dependsOn"], |d| word(d, MAX_FACT)),
        created_at: day_or_instant(&ticket["created"]),
        updated_at: day_or_instant(&ticket["updated"]),
        branch: word(&feature["branch"], MAX_FACT),
        worktree: word(&feature["worktree"], MAX_TEXT),
        cost_usd: cost(&feature["costUsd"]),
        rounds: published.rounds,
        pr: pull_request(pr),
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
mod tests {
    use super::*;
    use crate::cohorte::CohorteAsk;
    use serde_json::{json, Value};
    use CohorteLineId as Id;
    use CohorteLineState as State;

    const CP1: &str = include_str!("fixtures/v1.0.1/status-cp1.json");
    const CP2: &str = include_str!("fixtures/v1.0.1/status-cp2-answer-at-terminal.json");
    const FRAMING: &str = include_str!("fixtures/v1.0.1/status-framing.json");
    const QUESTION: &str = include_str!("fixtures/v1.0.1/status-question.synthetic.json");
    const MERGED: &str = include_str!("fixtures/v1.0.1/status-pr-merged.synthetic.json");
    const SHOW: &str = include_str!("fixtures/v1.0.1/ticket-show.synthetic.json");

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn detail(text: &str) -> CohorteTicketDetail {
        read_detail(&value(text), "p1", "asked", false)
    }

    fn line(d: &CohorteTicketDetail, id: Id) -> &CohorteFlowLine {
        d.flow.iter().find(|l| l.id == id).expect("a line")
    }

    #[test]
    fn a_plan_waiting_for_approval_is_read_whole() {
        let d = detail(CP1);
        assert_eq!(d.current, Some(Id::Checkpoint1));
        assert_eq!(d.state, "cp1");
        let ask = d.ask.as_ref().unwrap();
        assert_eq!(ask.kind, CohorteAsk::Checkpoint);
        assert_eq!(ask.line, Some(Id::Checkpoint1));
        assert_eq!(ask.checkpoint, Some(1));
        assert_eq!(ask.reason.as_deref(), Some("the plan is ready"));
        assert!(ask.since.is_some() && ask.questions.is_empty());
        let plan = d.plan.as_ref().unwrap();
        assert_eq!(plan.summary, "An export endpoint and a button.");
        assert_eq!(plan.criteria[0].id, "C1");
        assert_eq!(plan.surfaces[0].tasks, ["endpoint"]);
        assert_eq!(plan.assumptions, ["UTF-8"]);
        assert_eq!(plan.contract.as_deref(), Some("GET /export.csv"));
        assert_eq!(line(&d, Id::Plan).state, State::Done);
        assert_eq!(d.branch.as_deref(), Some("feature/export-csv"));
        // Empty texts and Cohorte's "?" are not facts.
        assert_eq!((d.value, d.size, d.requester), (None, None, None));
        assert_eq!(d.cost_usd, Some(0.0));
    }

    #[test]
    fn checkpoint_2_after_a_stopped_fix() {
        let d = detail(CP2);
        assert_eq!(d.current, Some(Id::Checkpoint2));
        assert_eq!(line(&d, Id::Checkpoint1).state, State::Done);
        assert!(line(&d, Id::Checkpoint1).ended_at.is_some());
        assert_eq!(line(&d, Id::Build).state, State::Done);
        assert_eq!(line(&d, Id::Review).state, State::Failed);
        assert_eq!(line(&d, Id::Checkpoint2).state, State::Waiting);
        assert_eq!(line(&d, Id::Verify).state, State::Todo);
        assert_eq!(line(&d, Id::Review).cost_usd, Some(0.3));
        assert_eq!(d.rounds, Some(1));
        assert!(d.ask.unwrap().reason.unwrap().starts_with("fix asks:"));
    }

    #[test]
    fn a_busy_lead_runs_and_a_waiting_one_asks() {
        let d = detail(FRAMING);
        assert_eq!(d.current, Some(Id::Plan));
        assert_eq!(line(&d, Id::Plan).state, State::Running);
        assert_eq!(d.ask, None);

        let mut waiting = value(FRAMING);
        waiting["feature"]["driver"] = Value::Null;
        let d = read_detail(&waiting, "p1", "export-csv", false);
        assert_eq!(line(&d, Id::Plan).state, State::Waiting);
        let ask = d.ask.unwrap();
        assert_eq!(ask.kind, CohorteAsk::Lead);
        assert_eq!(ask.reason.as_deref(), Some("the lead waits for your reply"));
        assert_eq!((ask.since, ask.checkpoint), (None, None));
    }

    #[test]
    fn questions_come_from_the_waiting_entries() {
        let d = detail(QUESTION);
        let ask = d.ask.unwrap();
        assert_eq!(ask.kind, CohorteAsk::Question);
        assert_eq!(ask.checkpoint, Some(2));
        assert_eq!(
            ask.questions,
            [CohorteQuestion {
                question: "Which auth provider?".into(),
                options: vec!["OIDC".into(), "Password".into()],
            }]
        );
        assert_eq!(d.criteria, ["can sign in"]);
        assert_eq!(d.plan, None);
    }

    #[test]
    fn a_permission_shows_what_is_asked_and_offers_the_terminal() {
        let mut asked = value(QUESTION);
        asked["waiting"] =
            json!([{"kind": "permission", "run": "r1", "what": "Bash: npm publish"}]);
        let d = read_detail(&asked, "p1", "add-login", false);
        let ask = d.ask.as_ref().unwrap();
        assert_eq!(ask.kind, CohorteAsk::Permission);
        assert_eq!(ask.reason.as_deref(), Some("Bash: npm publish"));
        assert_eq!((ask.checkpoint, ask.questions.len()), (None, 0));
        assert_eq!(d.decisions[0], CohorteDecision::Answer);
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["ask"]["kind"], "permission");
        assert_eq!(json["decisions"], json!(["answer", "reframe", "abandon"]));
        assert!(json.get("terminal").is_none());
    }

    #[test]
    fn the_captured_answers_give_their_decisions() {
        use CohorteDecision as D;
        assert_eq!(detail(CP1).decisions, [D::Abandon]);
        assert_eq!(detail(CP2).decisions, [D::Answer, D::Reframe, D::Abandon]);
        // A live driver and a running drive: nothing is asked, nothing to decide.
        assert_eq!(detail(FRAMING).decisions, []);
        assert_eq!(detail(SHOW).decisions, [D::Validate, D::Reject]);
        assert_eq!(detail(MERGED).decisions, []);
        assert_eq!(detail(LOST).decisions, [D::TakeOver]);
    }

    #[test]
    fn a_merged_pull_request_with_no_stages() {
        let d = detail(MERGED);
        assert_eq!((d.current, d.ask.as_ref()), (None, None));
        assert_eq!(line(&d, Id::Merge).state, State::Done);
        assert_eq!(line(&d, Id::Ship).state, State::Done);
        for id in [Id::Plan, Id::Build, Id::Review, Id::Verify] {
            assert_eq!(line(&d, id).state, State::Unknown, "{id:?}");
        }
        assert_eq!(
            d.pr,
            Some(CohortePullRequest {
                number: 7,
                state: Some("MERGED".into()),
                checks: Some("passing".into()),
            })
        );
        assert_eq!(d.size.as_deref(), Some("S"));
    }

    #[test]
    fn a_ticket_nobody_took_has_its_need_and_no_feature_facts() {
        let d = detail(SHOW);
        assert_eq!(d.current, Some(Id::Ticket));
        assert_eq!(d.state, "validate");
        let ask = d.ask.as_ref().unwrap();
        assert_eq!(ask.kind, CohorteAsk::Validate);
        assert_eq!((ask.line, ask.reason.as_ref()), (Some(Id::Ticket), None));
        assert_eq!(
            d.need.as_deref(),
            Some("A user who forgot it is locked out\nThey call support")
        );
        // The bad entry is skipped.
        assert_eq!(d.criteria, ["a reset link is emailed"]);
        assert_eq!(d.depends_on, ["add-login"]);
        assert_eq!(d.requester.as_deref(), Some("Product"));
        // A bare date reads as that day's noon, UTC.
        assert_eq!(d.created_at, Some(1_797_249_600_000));
        assert!(d.branch.is_none() && d.cost_usd.is_none() && d.pr.is_none());
    }

    #[test]
    fn an_unknown_phase_and_stage_are_never_guessed() {
        let mut odd = value(CP2);
        odd["feature"]["phase"] = json!("acceptance");
        odd["feature"]["checkpoint"] = Value::Null;
        odd["rest"] = Value::Null;
        let d = read_detail(&odd, "p1", "export-csv", false);
        assert_eq!((d.current, d.ask.as_ref()), (None, None));
        assert_eq!(d.state, "acceptance");

        odd["feature"]["phase"] = json!("autopilot");
        odd["feature"]["stages"] = json!([{"stage": "dance", "status": "done"}, 4, {}]);
        let d = read_detail(&odd, "p1", "export-csv", false);
        assert_eq!(d.current, None);
        assert_eq!(line(&d, Id::Build).state, State::Unknown);
    }

    #[test]
    fn a_failure_falls_back_to_the_error_text() {
        let mut failed = value(CP2);
        failed["feature"]["phase"] = json!("failed");
        failed["feature"]["checkpoint"] = Value::Null;
        failed["feature"]["error"] = json!("the build broke");
        failed["rest"] = Value::Null;
        let d = read_detail(&failed, "p1", "export-csv", false);
        let ask = d.ask.as_ref().unwrap();
        assert_eq!(ask.kind, CohorteAsk::Failed);
        assert_eq!(ask.line, Some(Id::Review));
        assert_eq!(ask.reason.as_deref(), Some("the build broke"));
        assert_eq!(line(&d, Id::Review).state, State::Failed);
    }

    #[test]
    fn every_string_is_stripped_and_cut() {
        let mut hostile = value(QUESTION);
        hostile["ticket"]["title"] = json!(format!("a\u{1b}\u{202e}\nb{}", "x".repeat(400)));
        hostile["ticket"]["need"] = json!("one\r\n\ttwo\u{0}\u{2066}");
        hostile["feature"]["checkpoint"]["reason"] = json!("r".repeat(3_000));
        let options: Vec<_> = (0..30).map(|_| json!({"label": "o".repeat(400)})).collect();
        hostile["waiting"][0]["questions"][0] =
            json!({"question": "q".repeat(2_000), "options": options});
        let d = read_detail(&hostile, "p1", "add-login", false);
        assert!(d.title.starts_with("a bx"));
        assert_eq!(d.title.chars().count(), 200);
        assert_eq!(d.need.as_deref(), Some("one\n two"));
        let ask = d.ask.unwrap();
        assert_eq!(ask.reason.unwrap().len(), 2_000);
        assert_eq!(ask.questions[0].question.len(), 1_000);
        assert_eq!(ask.questions[0].options.len(), 20);
        assert_eq!(ask.questions[0].options[0].len(), 300);
    }

    const LOST: &str = include_str!("fixtures/v1.9.0/status-lost.synthetic.json");

    #[test]
    fn a_lost_ticket_is_known_from_the_answers_wait_or_from_the_feed() {
        let d = detail(LOST);
        let ask = d.ask.as_ref().unwrap();
        assert_eq!(ask.kind, CohorteAsk::Lost);
        assert_eq!(ask.line, Some(Id::Build));
        assert_eq!(
            ask.reason.as_deref(),
            Some("The process driving this ticket is gone")
        );
        assert!(ask.since.is_some() && ask.questions.is_empty());
        assert_eq!(line(&d, Id::Build).state, State::Failed);

        // Only the feed says it: no wait in the answer.
        let mut unflagged = value(LOST);
        unflagged["waiting"] = json!([]);
        assert_eq!(read_detail(&unflagged, "p1", "export-csv", false).ask, None);
        let d = read_detail(&unflagged, "p1", "export-csv", true);
        let ask = d.ask.unwrap();
        assert_eq!(ask.kind, CohorteAsk::Lost);
        assert_eq!((ask.reason, ask.since), (None, None));

        // It wins over the question and the checkpoint.
        let d = read_detail(&value(QUESTION), "p1", "add-login", true);
        let ask = d.ask.unwrap();
        assert_eq!(ask.kind, CohorteAsk::Lost);
        assert_eq!((ask.checkpoint, ask.questions.len()), (None, 0));
        assert_eq!(serde_json::to_value(ask).unwrap()["kind"], "lost");

        // A finished ticket is never lost.
        let d = read_detail(&value(MERGED), "p1", "add-login", true);
        assert_eq!(d.ask, None);
    }

    const PAUSE_PENDING: &str = include_str!("fixtures/v1.0.1/status-pause-pending.json");
    const NO_CONTROL: &str = include_str!("fixtures/v1.0.1/status-no-control.json");

    fn offered_by(answer: &Value) -> (Vec<CohorteAction>, Option<CohortePending>) {
        let d = read_detail(answer, "p1", "remind-patients", false);
        (d.actions, d.pending)
    }

    #[test]
    fn a_backlog_ticket_nobody_took_can_be_taken() {
        let mut backlog = value(SHOW);
        backlog["ticket"]["status"] = json!("backlog");
        assert_eq!(offered_by(&backlog), (vec![CohorteAction::Take], None));
        for status in ["discussion", "validate", "done", "building"] {
            backlog["ticket"]["status"] = json!(status);
            assert_eq!(offered_by(&backlog), (vec![], None), "{status}");
        }
        // An epic is never taken from here.
        backlog["ticket"]["status"] = json!("backlog");
        backlog["ticket"]["type"] = json!("epic");
        assert_eq!(offered_by(&backlog), (vec![], None));
    }

    #[test]
    fn a_ticket_in_progress_that_nobody_took_runs_nothing() {
        for (status, plan) in [("building", None), ("framing", Some(State::Todo))] {
            let mut answer = value(SHOW);
            answer["ticket"]["status"] = json!(status);
            let d = read_detail(&answer, "p1", "asked", false);
            assert_eq!(d.state, status);
            assert_eq!((d.ask.as_ref(), d.actions.as_slice()), (None, &[][..]));
            assert!(d.flow.iter().all(|l| l.state != State::Running), "{status}");
            assert_eq!(d.current, plan.map(|_| Id::Plan), "{status}");
            if let Some(state) = plan {
                assert_eq!(line(&d, Id::Plan).state, state);
            }
        }
    }

    #[test]
    fn the_title_is_shown_without_its_marks() {
        let mut answer = value(SHOW);
        answer["ticket"]["title"] = json!("**Reset** the `pass_word`");
        assert_eq!(
            read_detail(&answer, "p1", "asked", false).title,
            "Reset the pass_word"
        );
        answer["ticket"]["title"] = json!("` `");
        assert_eq!(read_detail(&answer, "p1", "a_b_c", false).title, "a_b_c");
    }

    #[test]
    fn a_running_autopilot_offers_what_its_control_allows() {
        use CohorteAction::{Pause, Resume, Stop};
        let none = (vec![], None);
        assert_eq!(offered_by(&value(NO_CONTROL)), (vec![Pause, Stop], None));
        assert_eq!(
            offered_by(&value(PAUSE_PENDING)),
            (vec![Resume, Stop], Some(CohortePending::Pause))
        );

        let mut answer = value(NO_CONTROL);
        answer["control"] = json!({"action": "cancel"});
        assert_eq!(offered_by(&answer), (vec![], Some(CohortePending::Stop)));
        for control in [json!({"action": "dance"}), json!({}), json!("pause")] {
            answer["control"] = control;
            assert_eq!(offered_by(&answer), none, "{}", answer["control"]);
        }
        // A Cohorte with no such action publishes no key at all.
        answer.as_object_mut().unwrap().remove("control");
        assert_eq!(offered_by(&answer), none);
        // Any other phase.
        let mut answer = value(NO_CONTROL);
        answer["feature"]["phase"] = json!("ship");
        assert_eq!(offered_by(&answer), none);
    }

    #[test]
    fn a_ticket_that_asks_something_offers_nothing() {
        for text in [CP1, CP2, QUESTION, LOST, MERGED] {
            assert_eq!(offered_by(&value(text)), (vec![], None));
        }
        let pending = read_detail(&value(PAUSE_PENDING), "p1", "remind-patients", true);
        assert!(pending.ask.is_some());
        assert_eq!((pending.actions, pending.pending), (vec![], None));
        let mut epic = value(NO_CONTROL);
        epic["ticket"]["type"] = json!("epic");
        assert_eq!(offered_by(&epic), (vec![], None));
    }

    #[test]
    fn actions_and_pending_serialize_to_the_contract_shape() {
        let json = serde_json::to_value(detail(PAUSE_PENDING)).unwrap();
        assert_eq!(json["actions"], json!(["resume", "stop"]));
        assert_eq!(json["pending"], "pause");
        let json = serde_json::to_value(detail(CP1)).unwrap();
        assert_eq!(json["actions"], json!([]));
        assert!(json.get("pending").is_none());
    }

    #[test]
    fn only_the_expected_schema_major_is_an_answer() {
        let answer =
            |schema: &str| format!(r#"{{"schema":"{schema}","ticket":{{"id":"a"}}}}"#).into_bytes();
        let kind = Answer::Ticket;
        assert!(parse_answer(&answer("cohorte.ticket-show/1"), kind).is_some());
        assert!(parse_answer(&answer("cohorte.ticket-show/1.4"), kind).is_some());
        for schema in [
            "cohorte.ticket-show/2",
            "cohorte.autopilot-status/1",
            "cohorte.ticket-show",
        ] {
            assert!(parse_answer(&answer(schema), kind).is_none(), "{schema}");
        }
        assert!(parse_answer(b"error: nope", kind).is_none());
        assert!(parse_answer(br#"{"schema":"cohorte.ticket-show/1"}"#, kind).is_none());
        assert!(parse_answer(CP1.as_bytes(), Answer::Autopilot).is_some());
    }

    #[test]
    fn the_detail_serializes_to_the_contract_shape() {
        let json = serde_json::to_value(detail(CP2)).unwrap();
        assert_eq!(json["projectId"], "p1");
        assert_eq!(json["id"], "asked");
        assert_eq!(json["current"], "checkpoint2");
        assert_eq!(json["costUsd"], 0.8);
        assert_eq!(json["ask"]["kind"], "checkpoint");
        assert_eq!(json["ask"]["line"], "checkpoint2");
        assert_eq!(json["ask"]["questions"], json!([]));
        assert!(json["createdAt"].is_u64() && json["updatedAt"].is_u64());
        assert_eq!(json["dependsOn"], json!([]));
        assert!(json.get("pr").is_none() && json.get("value").is_none());
        let build = &json["flow"][3];
        assert_eq!(build["id"], "build");
        assert_eq!(build["state"], "done");
        assert!(build["startedAt"].is_u64() && build["durationMs"].is_u64());
        assert!(build.get("verdict").is_none() && build.get("note").is_none());
        assert_eq!(json["plan"]["coherence"], json!([]));
    }
}
