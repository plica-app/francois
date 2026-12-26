//! Start, reply and drop a conversation with the product owner (FR-11, FR-12). Run by
//! [`super::act`]'s runner; the words are never logged, kept or put in an error.

use super::act::{self, Acting, Claim, Limits, Sentences};
use super::answer::{self, Start};
use super::command::{self, Kind};
use super::read::{self, valid_id, Commands};
use super::talk::{self, CohorteTalk, CohorteTalkState};
use super::{
    CohorteProblem, CohorteProjectRead, CohorteProjectState, CohorteSnapshot, GroupKey, Hub,
};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde_json::Value;

// The sentences of spec §8.
const BUSY: &str = "Another message is being sent.";
const MOVED_ON: &str = "The conversation has moved on. Nothing was sent.";
const NOT_STARTED: &str = "Cohorte did not start. Nothing was sent.";
const UNCONFIRMED: &str = "Cohorte did not confirm. Look in the list before sending again.";
const UNREAD: &str = "Could not read this conversation. Nothing was sent.";
const OLD: &str = "New tickets need Cohorte 1.12 or later. Nothing was sent.";
const OTHER_ACCOUNT: &str =
    "Its tickets are kept by another account. Use \"Read them with\" first.";
const UNREADABLE: &str = "Its tickets cannot be read";
const LOADING: &str = "Reading Cohorte";
/// [`answer::NOT_UNCHANGED`] for a start, where there is nothing to answer yet.
const NOT_UNCHANGED_START: &str = "This installation of Cohorte cannot receive your words \
                                   unchanged. Nothing was sent. Write it in a terminal.";

const SAID: Sentences = Sentences {
    not_started: NOT_STARTED,
    unconfirmed: UNCONFIRMED,
};

/// What the three commands run with; the tests replace each.
struct Run<'a> {
    commands: Commands<'a>,
    words: Start<'a>,
    limits: Limits,
}

/// `francois:cohorte:startTalk`: the new conversation's id, when Cohorte names it.
pub(super) fn start(
    hub: &Hub,
    acting: &Acting,
    project_id: &str,
    need: &str,
) -> Result<Option<String>, AppError> {
    start_with(hub, acting, project_id, need, &production())
}

/// `francois:cohorte:replyTalk`.
pub(super) fn reply(
    hub: &Hub,
    acting: &Acting,
    conversation: (&str, &str),
    words: &str,
    asked_at: Option<u64>,
) -> Result<(), AppError> {
    reply_with(hub, acting, conversation, words, asked_at, &production())
}

/// `francois:cohorte:dropTalk`.
pub(super) fn drop_talk(
    hub: &Hub,
    acting: &Acting,
    conversation: (&str, &str),
) -> Result<(), AppError> {
    drop_with(hub, acting, conversation, &production())
}

fn production() -> Run<'static> {
    Run {
        commands: &command::command,
        words: &command::words_command,
        limits: act::LIMITS,
    }
}

/// FR-5: why a conversation cannot be started or continued for this project.
fn choosable(project: &CohorteProjectState) -> Result<(), AppError> {
    let why = match project.read {
        CohorteProjectRead::Loading => LOADING,
        CohorteProjectRead::Unavailable => UNREADABLE,
        CohorteProjectRead::Ready => {
            if matches!(project.problem, Some(CohorteProblem::OtherAccount { .. })) {
                OTHER_ACCOUNT
            } else if project.talks != Some(true) {
                OLD
            } else {
                return Ok(());
            }
        }
    };
    Err(act::failed(why))
}

fn invalid(why: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, why)
}

fn sendable(words: &str) -> Result<(), AppError> {
    answer::words_problem(words).map_or(Ok(()), |why| Err(invalid(why)))
}

/// Where a project's commands run and its `--project` argument, when it can be chosen.
fn chosen(
    hub: &Hub,
    snapshot: &CohorteSnapshot,
    project_id: &str,
) -> Result<(GroupKey, String), AppError> {
    let unknown = || invalid("no such Cohorte project");
    let project = snapshot
        .projects
        .iter()
        .find(|p| p.project_id == project_id)
        .ok_or_else(unknown)?;
    choosable(project)?;
    let (key, root) = hub.project_of(project_id).ok_or_else(unknown)?;
    let root = read::project_argument(&root, key.distro.as_deref());
    Ok((key, root))
}

/// The same, for a conversation of the last known state.
fn known(hub: &Hub, (project_id, run_id): (&str, &str)) -> Result<(GroupKey, String), AppError> {
    let snapshot = hub.snapshot();
    let place = chosen(hub, &snapshot, project_id)?;
    let there = valid_id(run_id)
        && snapshot
            .talks
            .iter()
            .any(|t| t.project_id == project_id && t.run_id == run_id);
    there
        .then_some(place)
        .ok_or_else(|| invalid("no such Cohorte conversation"))
}

fn argv(head: &[&str], tail: &[&str], root: &str) -> Vec<String> {
    let common = ["--json", "--no-interactive", "--project", root];
    head.iter()
        .chain(tail)
        .chain(&common)
        .map(|a| a.to_string())
        .collect()
}

fn claim(acting: &Acting, project_id: &str, what: &str) -> Result<Claim, AppError> {
    acting
        .claim(project_id, what)
        .ok_or_else(|| act::failed(BUSY))
}

/// Neither `what` below can be a ticket's id, which `:` is not part of.
fn talk_turn(acting: &Acting, (project_id, run_id): (&str, &str)) -> Result<Claim, AppError> {
    claim(acting, project_id, &format!("talk:{run_id}"))
}

/// The conversation as Cohorte has it now; `None`: it is gone.
fn fresh(
    key: &GroupKey,
    root: &str,
    (project_id, run_id): (&str, &str),
    run: &Run,
) -> Result<Option<CohorteTalk>, AppError> {
    let unread = || AppError::new(ErrorCode::CohorteReadFailed, UNREAD);
    let args = ["ticket", "list", "--json", "--project", root].map(String::from);
    let out = read::read_once((run.commands)(Kind::Read, key, &args)).map_err(|_| unread())?;
    let value = serde_json::from_slice::<Value>(&out)
        .ok()
        .filter(|value| act::is_schema(value, "cohorte.ticket-list/"))
        .ok_or_else(unread)?;
    let talks = value["talks"].as_array().ok_or_else(|| act::failed(OLD))?;
    Ok(talks
        .iter()
        .filter_map(|entry| talk::talk(entry, project_id))
        .find(|t| t.run_id == run_id))
}

/// One run, waited for, and what it printed unless that is a refusal.
fn said(command: CommandBuilder, run: &Run, claim: Claim) -> Result<Value, AppError> {
    let out = act::run(command, run.limits, claim, SAID)?;
    let value: Value = serde_json::from_slice(&out).map_err(|_| act::failed(UNCONFIRMED))?;
    match act::refusal(&value, UNCONFIRMED) {
        Some(refused) => Err(refused),
        None => Ok(value),
    }
}

/// Sends the words of a start or a reply. Gives the conversation Cohorte names.
fn detached(
    key: &GroupKey,
    args: &[String],
    run: &Run,
    claim: Claim,
    not_unchanged: &str,
) -> Result<Option<String>, AppError> {
    let command = (run.words)(key, args).ok_or_else(|| act::failed(not_unchanged))?;
    let value = said(command, run, claim)?;
    if !(act::is_schema(&value, "cohorte.detached/") && value["detached"].is_object()) {
        return Err(act::failed(UNCONFIRMED));
    }
    Ok(value["talk"]
        .as_str()
        .filter(|id| valid_id(id))
        .map(String::from))
}

fn start_with(
    hub: &Hub,
    acting: &Acting,
    project_id: &str,
    need: &str,
    run: &Run,
) -> Result<Option<String>, AppError> {
    sendable(need)?;
    let (key, root) = chosen(hub, &hub.snapshot(), project_id)?;
    let claim = claim(acting, project_id, ":start")?;
    // One argument: words that start with `--` cannot read as a flag.
    let need = format!("--need={need}");
    let args = argv(&["ticket", "ask"], &[&need, "--detach"], &root);
    detached(&key, &args, run, claim, NOT_UNCHANGED_START)
}

fn reply_with(
    hub: &Hub,
    acting: &Acting,
    conversation: (&str, &str),
    words: &str,
    asked_at: Option<u64>,
    run: &Run,
) -> Result<(), AppError> {
    use CohorteTalkState::{Asks, Failed, Lost, Waits};
    sendable(words)?;
    let (key, root) = known(hub, conversation)?;
    let claim = talk_turn(acting, conversation)?;
    fresh(&key, &root, conversation, run)?
        .filter(|t| matches!(t.state, Asks | Waits | Failed | Lost) && t.since == asked_at)
        .ok_or_else(|| act::failed(MOVED_ON))?;
    let note = format!("--note={words}");
    let head = ["ticket", "ask", "--to", conversation.1];
    let args = argv(&head, &[&note, "--detach"], &root);
    detached(&key, &args, run, claim, answer::NOT_UNCHANGED).map(|_| ())
}

fn drop_with(
    hub: &Hub,
    acting: &Acting,
    conversation: (&str, &str),
    run: &Run,
) -> Result<(), AppError> {
    let (key, root) = known(hub, conversation)?;
    let claim = talk_turn(acting, conversation)?;
    fresh(&key, &root, conversation, run)?
        .filter(|t| t.state != CohorteTalkState::Filed)
        .ok_or_else(|| act::failed(MOVED_ON))?;
    let args = argv(&["ticket", "ask", "--drop", conversation.1], &[], &root);
    let value = said((run.commands)(Kind::Action, &key, &args), run, claim)?;
    let dropped =
        act::is_schema(&value, "cohorte.talk/") && value["talk"]["dropped"] == Value::Bool(true);
    dropped
        .then_some(())
        .ok_or_else(|| act::failed(UNCONFIRMED))
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
