//! Epics and their runs (specs/start-pause-or-stop-an-epic-run-from-the-view.md): the list's rows
//! from the feed, one epic read on demand, what is offered for its run, and the four commands.
//! A run is moved through [`super::act`]'s runner, which kills nothing.

use super::act::{self, failed, Acting, Limits};
use super::backlog::{self, Backlog};
use super::command::{self, Kind};
use super::detail::{block, day_or_instant};
use super::document::{Document, Run};
use super::lane::{self, quoted, sanitize};
use super::read::{self, Commands};
use super::{title, CohorteTextPart, Hub, Located, Member};
use crate::ipc::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_TITLE: usize = 200;
const MAX_STATE: usize = 40;
const MAX_KEY: usize = 40;
const MAX_GOAL: usize = 4_000;
const MAX_ERROR: usize = 300;
const MAX_REQUESTER: usize = 200;
const MAX_PRIORITY: usize = 40;
/// Tickets at a time when no run says otherwise.
const PARALLEL: u64 = 2;
const MAX_PARALLEL: u64 = 8;
/// The checkpoint causes `--resume` goes on with, from Cohorte 1.12.
const RESUMABLE: [&str; 3] = ["paused", "cancelled", "interrupted"];

// ---------- contract types (contract/cohorte-tickets.ts, mirrored) ----------

/// Declared in display order: the rows are sorted on it.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum CohorteEpicLane {
    Running,
    Backlog,
    Done,
    Unknown,
}

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CohorteEpicFigures {
    pub total: u32,
    pub merged: u32,
    pub active: u32,
    pub waiting: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteEpicRowRun {
    pub running: bool,
    #[serde(flatten)]
    pub figures: CohorteEpicFigures,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteEpicRow {
    pub id: String,
    pub project_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub lane: CohorteEpicLane,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<CohorteEpicRowRun>,
    /// Only, and always, in a grouped project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<CohorteEpicProgress>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CohorteEpicProgress {
    pub done: u32,
    pub total: u32,
}

impl From<(u32, u32)> for CohorteEpicProgress {
    fn from((done, total): (u32, u32)) -> Self {
        CohorteEpicProgress { done, total }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteEpicAction {
    Start,
    Pause,
    Resume,
    Stop,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CohorteEpicHold {
    NothingLeft,
    NotValidated,
    ResumeNeeds112,
    NoControl,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteEpicTicket {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
    pub state: String,
    pub depends_on: Vec<String>,
    pub in_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteEpicTotals {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decisions: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_rounds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waited_ms: Option<u64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteEpicRun {
    pub running: bool,
    pub paused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    pub totals: CohorteEpicTotals,
    #[serde(flatten)]
    pub figures: CohorteEpicFigures,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CohorteEpicDetail {
    pub id: String,
    pub project_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_parts: Option<Vec<CohorteTextPart>>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    pub tickets: Vec<CohorteEpicTicket>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<CohorteEpicRun>,
    pub left: u32,
    pub not_validated: u32,
    pub parallel: u64,
    pub actions: Vec<CohorteEpicAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<CohorteEpicHold>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requester: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    pub progress: CohorteEpicProgress,
}

/// Counted on the states the run gives its tickets.
fn figures(tickets: &[Value]) -> CohorteEpicFigures {
    let count = |state: &str| tickets.iter().filter(|t| t["state"] == state).count() as u32;
    CohorteEpicFigures {
        total: tickets.len() as u32,
        merged: count("done"),
        active: count("running"),
        waiting: count("you"),
    }
}

/// A title without its marks and its parts, else the id.
fn title_or(written: Option<&str>, id: &str) -> (String, Option<Vec<CohorteTextPart>>) {
    written
        .map(|t| title::line(t, MAX_TITLE))
        .filter(|t| !t.plain.is_empty())
        .map_or_else(|| (id.to_string(), None), |t| (t.plain, t.parts))
}

// ---------- the list's rows (FR-1) ----------

/// A row with what it is sorted by beyond its own fields.
pub(super) struct Ranked {
    row: CohorteEpicRow,
    position: usize,
    project_name: String,
    /// The number of its key, on a Backlog row of a grouped project: it has an order of its own.
    backlog: Option<u64>,
}

/// The run of epic `id` the feed names; the first when there are several.
fn run_named<'a>(
    document: &'a Document,
    roots: &lane::Roots,
    member: &Member,
    id: &str,
) -> Option<&'a Run> {
    document
        .runs
        .iter()
        .find(|r| r.epic.id == id && roots.get(r.project.root.as_str()) == Some(&member.root))
}

fn lane_of(run: Option<&Run>, status: Option<&str>) -> CohorteEpicLane {
    if run.is_some_and(|r| r.state == "done") || matches!(status, Some("done" | "rejected")) {
        CohorteEpicLane::Done
    } else if run.is_some_and(|r| r.running.as_bool() == Some(true)) {
        CohorteEpicLane::Running
    } else if status.is_some_and(lane::is_named_status) {
        CohorteEpicLane::Backlog
    } else {
        CohorteEpicLane::Unknown
    }
}

/// The epics of one document that belong to `members`, unsorted.
pub(super) fn rows(document: &Document, members: &[Member]) -> Vec<Ranked> {
    let (roots, entries) = lane::entries(document, members);
    let grouped = document.grouped.then(|| Backlog::new(&entries));
    entries
        .iter()
        .enumerate()
        .filter_map(|(position, entry)| {
            let ticket = entry.ticket?;
            if ticket.kind.as_deref() != Some("epic") {
                return None;
            }
            let run = run_named(document, &roots, entry.member, entry.id);
            let status = ticket.status.as_deref();
            let id = sanitize(entry.id, MAX_TITLE);
            let lane = match &grouped {
                Some(backlog) if backlog.is_over(entry) => CohorteEpicLane::Done,
                Some(_) => CohorteEpicLane::Backlog,
                None => lane_of(run, status),
            };
            let (title, title_parts) = title_or(ticket.title.as_deref(), &id);
            Some(Ranked {
                position,
                project_name: entry.member.name.to_lowercase(),
                backlog: (grouped.is_some() && lane == CohorteEpicLane::Backlog)
                    .then(|| backlog::key_number(&ticket.key)),
                row: CohorteEpicRow {
                    project_id: entry.member.project_id.clone(),
                    title,
                    title_parts,
                    key: quoted(ticket.key.as_str(), MAX_KEY),
                    lane,
                    progress: grouped.as_ref().map(|b| b.progress_of(entry).into()),
                    state: sanitize(status.unwrap_or_default(), MAX_STATE),
                    run: run.and_then(|r| {
                        Some(CohorteEpicRowRun {
                            running: r.running.as_bool() == Some(true),
                            figures: figures(r.tickets.as_array()?),
                        })
                    }),
                    id,
                },
            })
        })
        .collect()
}

/// Lane order, then Cohorte's. In the Backlog, the epics of the grouped projects come after,
/// by project name, the number of their key, then id.
pub(super) fn ordered(mut rows: Vec<Ranked>) -> Vec<CohorteEpicRow> {
    rows.sort_by(|a, b| {
        a.row
            .lane
            .cmp(&b.row.lane)
            .then_with(|| a.backlog.is_some().cmp(&b.backlog.is_some()))
            .then_with(|| match (a.backlog, b.backlog) {
                (Some(x), Some(y)) => (&a.project_name, x).cmp(&(&b.project_name, y)),
                _ => (a.position, &a.project_name).cmp(&(b.position, &b.project_name)),
            })
            .then_with(|| a.row.id.cmp(&b.row.id))
            .then_with(|| a.row.project_id.cmp(&b.row.project_id))
    });
    rows.into_iter().map(|r| r.row).collect()
}

/// What the feed says of an epic, beyond its existence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    /// The feed names a run of it.
    pub(super) has_run: bool,
    pub(super) grouped: bool,
}

/// The epic in one document: whose it is, and what the feed says of it.
pub(super) fn named<'a>(
    document: &'a Document,
    members: &'a [Member],
    project_id: &str,
    id: &str,
) -> Option<(&'a Member, Seen)> {
    let (roots, entries) = lane::entries(document, members);
    let entry = entries
        .into_iter()
        .filter(|e| e.ticket.and_then(|t| t.kind.as_deref()) == Some("epic"))
        .find(|e| e.member.project_id == project_id && e.id == id)?;
    let seen = Seen {
        has_run: run_named(document, &roots, entry.member, id).is_some(),
        grouped: document.grouped,
    };
    Some((entry.member, seen))
}

// ---------- one epic (FR-2, FR-3, FR-11) ----------

/// Cohorte's phase, else its status.
fn state_of(ticket: &Value) -> &str {
    ticket["feature"]["phase"]
        .as_str()
        .or_else(|| ticket["status"].as_str())
        .unwrap_or_default()
}

fn is_over(ticket: &Value) -> bool {
    matches!(ticket["status"].as_str(), Some("done" | "rejected"))
}

/// A non-negative finite number.
fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

fn count(value: &Value) -> Option<u64> {
    number(value).filter(|n| n.fract() == 0.0).map(|n| n as u64)
}

fn totals(run: &Value, tickets: &[Value]) -> CohorteEpicTotals {
    let totals = &run["autonomy"]["totals"];
    let millis = |name: &str| number(&totals[name]).map(|n| n as u64);
    let rounds: Vec<u64> = tickets
        .iter()
        .filter_map(|t| count(&t["autonomy"]["rounds"]["review"]))
        .collect();
    CohorteEpicTotals {
        decisions: count(&totals["decisions"]),
        permissions: count(&totals["permissions"]),
        review_rounds: (!rounds.is_empty()).then(|| rounds.iter().sum()),
        cost_usd: number(&totals["costUsd"]),
        duration_ms: millis("durationMs"),
        waited_ms: millis("waitingOnHumanMs"),
    }
}

/// A ticket at checkpoint 2 that 1.12 says it stopped, whether the run or the list says so.
fn stopped_at_cp2(checkpoint: &Value, phase: &Value) -> bool {
    (phase == "cp2" || checkpoint["kind"] == "cp2")
        && checkpoint["cause"]
            .as_str()
            .is_some_and(|cause| RESUMABLE.contains(&cause))
}

/// What FR-3 reads.
struct Offer<'a> {
    run: Option<&'a Value>,
    left: u32,
    not_validated: u32,
    /// The list answer carries a `talks` array.
    one_twelve: bool,
    resumable: bool,
}

/// FR-3, first match wins.
fn offer(o: &Offer) -> (Vec<CohorteEpicAction>, Option<CohorteEpicHold>) {
    use CohorteEpicAction::{Pause, Resume, Start, Stop};
    use CohorteEpicHold as Hold;

    let live = o.run.is_some_and(|r| r["running"] == true);
    let paused = o.run.and_then(|r| r["paused"].as_bool());
    if live {
        return match paused {
            None => (vec![], Some(Hold::NoControl)),
            Some(false) => (vec![Pause, Stop], None),
            Some(true) if o.one_twelve => (vec![Resume, Stop], None),
            Some(true) => (vec![Stop], Some(Hold::ResumeNeeds112)),
        };
    }
    if o.left == 0 {
        return (vec![], Some(Hold::NothingLeft));
    }
    if paused == Some(true) {
        return if o.one_twelve {
            (vec![Resume], None)
        } else {
            (vec![Start], Some(Hold::ResumeNeeds112))
        };
    }
    if o.not_validated == o.left {
        return (vec![], Some(Hold::NotValidated));
    }
    if o.run.is_some() && o.one_twelve && o.resumable {
        return (vec![Start, Resume], None);
    }
    (vec![Start], None)
}

/// The page, from the list's answer and the run's. `None`: the list has no such epic.
/// `grouped`: the tickets outside the run follow the Backlog's order.
pub(super) fn detail(
    list: &Value,
    run: Option<&Value>,
    project_id: &str,
    id: &str,
    grouped: bool,
) -> Option<CohorteEpicDetail> {
    let all = list["tickets"].as_array()?;
    let epic = all.iter().find(|t| t["id"] == id)?;
    let children: Vec<&Value> = all.iter().filter(|t| t["parent"] == id).collect();
    let run = run.map(|r| &r["run"]);
    let run_tickets: &[Value] = run
        .and_then(|r| r["tickets"].as_array())
        .map_or(&[], Vec::as_slice);
    let mut order: Vec<&str> = run
        .and_then(|r| r["order"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for ticket in run_tickets.iter().filter_map(|t| t["id"].as_str()) {
        if !order.contains(&ticket) {
            order.push(ticket);
        }
    }
    let position = |t: &Value| order.iter().position(|id| t["id"] == *id);

    let mut shown: Vec<&Value> = children
        .iter()
        .copied()
        .filter(|t| position(t).is_some() || t["status"] != "rejected")
        .collect();
    // Stable: those outside the run keep Cohorte's order, unless the project is grouped.
    shown.sort_by_cached_key(|t| {
        let at = position(t);
        let outside =
            (grouped && at.is_none()).then(|| (backlog::listed_order(all, t), t["id"].as_str()));
        (at.unwrap_or(usize::MAX), outside)
    });
    let progress = backlog::progress(
        children
            .iter()
            .filter(|t| t["type"] != "epic")
            .map(|t| (t["feature"]["phase"].as_str(), t["status"].as_str())),
    );
    let tickets = shown
        .into_iter()
        .filter_map(|t| {
            let raw = t["id"].as_str()?;
            let id = sanitize(raw, MAX_TITLE);
            let error = run_tickets
                .iter()
                .find(|r| r["id"] == raw)
                .and_then(|r| quoted(r["error"].as_str(), MAX_ERROR));
            let (title, title_parts) = title_or(t["title"].as_str(), &id);
            Some(CohorteEpicTicket {
                title,
                title_parts,
                state: sanitize(state_of(t), MAX_STATE),
                depends_on: t["dependsOn"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|d| quoted(d.as_str(), MAX_TITLE))
                    .collect(),
                in_run: run.is_none() || position(t).is_some(),
                error,
                key: quoted(t["key"].as_str(), MAX_KEY),
                id,
            })
        })
        .collect();

    let left: Vec<&&Value> = children.iter().filter(|t| !is_over(t)).collect();
    let not_validated = left
        .iter()
        .filter(|t| matches!(t["status"].as_str(), Some("validate" | "discussion")))
        .count() as u32;
    let resumable = run_tickets
        .iter()
        .any(|t| stopped_at_cp2(&t["checkpoint"], &t["phase"]))
        || left.iter().any(|t| {
            let feature = &t["feature"];
            stopped_at_cp2(&feature["checkpoint"], &feature["phase"])
        });
    let (actions, hold) = offer(&Offer {
        run,
        left: left.len() as u32,
        not_validated,
        one_twelve: list["talks"].is_array(),
        resumable,
    });
    let shown_id = sanitize(id, MAX_TITLE);

    let (title, title_parts) = title_or(epic["title"].as_str(), &shown_id);

    Some(CohorteEpicDetail {
        project_id: project_id.into(),
        title,
        title_parts,
        state: sanitize(state_of(epic), MAX_STATE),
        key: quoted(epic["key"].as_str(), MAX_KEY),
        goal: block(&epic["need"], MAX_GOAL),
        tickets,
        run: run.map(|r| CohorteEpicRun {
            running: r["running"] == true,
            paused: r["paused"] == true,
            started_at: r["startedAt"].as_str().and_then(lane::millis),
            totals: totals(r, run_tickets),
            figures: figures(run_tickets),
        }),
        left: left.len() as u32,
        not_validated,
        parallel: run
            .and_then(|r| r["parallel"].as_u64())
            .filter(|n| (1..=MAX_PARALLEL).contains(n))
            .unwrap_or(PARALLEL),
        actions,
        hold,
        value: block(&epic["value"], MAX_GOAL),
        requester: quoted(epic["requester"].as_str(), MAX_REQUESTER),
        priority: quoted(epic["priority"].as_str(), MAX_PRIORITY),
        created_at: day_or_instant(&epic["created"]),
        progress: progress.into(),
        id: shown_id,
    })
}

fn unreadable() -> AppError {
    AppError::new(
        ErrorCode::CohorteReadFailed,
        "Cohorte's answer is unreadable",
    )
}

/// FR-2, step 2: the answer is read by its content. `None`: there is no run.
fn run_of(out: &[u8], id: &str, feed_names_one: bool) -> Result<Option<Value>, AppError> {
    let value: Value = serde_json::from_slice(out).map_err(|_| unreadable())?;
    if act::is_schema(&value, "cohorte.run/") && value["run"]["epic"]["id"] == id {
        return Ok(Some(value));
    }
    if act::is_schema(&value, "cohorte.error/") && !feed_names_one {
        return Ok(None);
    }
    Err(unreadable())
}

/// The epic in the last known state, with an id safe to put in an argv.
fn find(hub: &Hub, project_id: &str, id: &str) -> Result<(Located, Seen), AppError> {
    read::valid_id(id)
        .then(|| hub.locate_epic(project_id, id))
        .flatten()
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput, "no such Cohorte epic"))
}

/// The two runs of FR-2.
fn read_found(
    (found, seen): &(Located, Seen),
    project_id: &str,
    id: &str,
    commands: Commands,
) -> Result<CohorteEpicDetail, AppError> {
    let root = read::root_argument(found);
    let argv = |head: &[&str]| -> Vec<String> {
        head.iter()
            .copied()
            .chain(["--json", "--project", root.as_str()])
            .map(String::from)
            .collect()
    };
    let out = read::succeeded(commands(Kind::Read, &found.key, &argv(&["ticket", "list"])))?;
    let list: Value = serde_json::from_slice(&out).map_err(|_| unreadable())?;
    if !act::is_schema(&list, "cohorte.ticket-list/") {
        return Err(unreadable());
    }
    let status = argv(&["run", id, "--status"]);
    let out = read::answered(commands(Kind::Read, &found.key, &status))?;
    let run = run_of(&out, id, seen.has_run)?;
    detail(&list, run.as_ref(), project_id, id, seen.grouped).ok_or_else(unreadable)
}

fn read_epic(
    hub: &Hub,
    project_id: &str,
    id: &str,
    commands: Commands,
) -> Result<CohorteEpicDetail, AppError> {
    read_found(&find(hub, project_id, id)?, project_id, id, commands)
}

/// `francois:cohorte:epic`.
pub(super) fn epic(hub: &Hub, project_id: &str, id: &str) -> Result<CohorteEpicDetail, AppError> {
    read_epic(hub, project_id, id, &command::command)
}

// ---------- acting on a run (FR-4..FR-6) ----------

/// FR-5: the four commands, and no other.
fn args(action: CohorteEpicAction, epic: &str, parallel: u64, root: &str) -> Vec<String> {
    let parallel = parallel.to_string();
    let flags: &[&str] = match action {
        CohorteEpicAction::Start => &["--parallel", &parallel, "--detach"],
        CohorteEpicAction::Pause => &["--pause"],
        CohorteEpicAction::Resume => &["--resume"],
        CohorteEpicAction::Stop => &["--cancel"],
    };
    ["run", epic]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["--json", "--no-interactive", "--project", root])
        .map(String::from)
        .collect()
}

/// The sentences of [`super::act`], said of an epic.
fn of_epic(sentence: &str) -> String {
    sentence.replace("ticket", "epic")
}

fn not_done(sentence: &str) -> AppError {
    failed(&of_epic(sentence))
}

/// FR-6: by the content, not the exit code.
fn answer(action: CohorteEpicAction, out: &[u8]) -> Result<(), AppError> {
    let value: Value = serde_json::from_slice(out).map_err(|_| not_done(act::UNCONFIRMED))?;
    // Cohorte's own words are never reworded.
    if let Some(refused) = act::refusal(&value, &of_epic(act::UNCONFIRMED)) {
        return Err(refused);
    }
    if !act::is_schema(&value, "cohorte.run/") {
        return Err(not_done(act::UNCONFIRMED));
    }
    let started = value["detached"].is_object() || value["run"]["running"] == true;
    if action == CohorteEpicAction::Start && !started {
        return Err(not_done(act::ENDED_AT_ONCE));
    }
    Ok(())
}

/// FR-4: an action runs only when a read made just now still offers it. One at a time per epic.
fn act_with(
    hub: &Hub,
    acting: &Acting,
    (project_id, id): (&str, &str),
    action: CohorteEpicAction,
    commands: Commands,
    limits: Limits,
) -> Result<(), AppError> {
    let found = find(hub, project_id, id)?;
    let claim = acting
        .claim(project_id, id)
        .ok_or_else(|| not_done(act::BUSY))?;
    let detail = read_found(&found, project_id, id, commands)
        .map_err(|_| AppError::new(ErrorCode::CohorteReadFailed, of_epic(act::UNREAD)))?;
    if !detail.actions.contains(&action) {
        return Err(not_done(act::MOVED_ON));
    }
    let root = read::root_argument(&found.0);
    let args = args(action, id, detail.parallel, &root);
    let command = commands(Kind::Action, &found.0.key, &args);
    let out = act::run(command, limits, claim, act::TICKET)
        .map_err(|e| AppError::new(e.code, of_epic(&e.message)))?;
    answer(action, &out)
}

/// `francois:cohorte:epicAct`. Blocks until Cohorte has answered.
pub(super) fn epic_act(
    hub: &Hub,
    acting: &Acting,
    project_id: &str,
    id: &str,
    action: CohorteEpicAction,
) -> Result<(), AppError> {
    act_with(
        hub,
        acting,
        (project_id, id),
        action,
        &command::command,
        act::LIMITS,
    )
}

#[cfg(test)]
#[path = "epic_tests.rs"]
mod tests;
