//! What a ticket changed (FRAN-199): `ticket show --detail` and `ticket diff` read into the
//! contract's shapes. Paths and lines come from a repository (SEC-1).

use super::activity::{self, CohorteActivity};
use super::command::{self, Kind};
use super::decide_detail::{self, CohorteDecide, CohorteRedChecks};
use super::lane::sanitize;
use super::read::{self, root_argument, Commands};
use super::{GroupKey, Hub, Located};
use crate::ipc::{AppError, ErrorCode};
use crate::process_util::CommandBuilder;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Cohorte compares a whole tree to answer the list.
pub(super) const MORE_TIMEOUT: Duration = Duration::from_secs(30);

const MAX_PATH: usize = 1_000;
const MAX_NAME: usize = 200;
const MAX_WORDS: usize = 300;
const MAX_LINE: usize = 2_000;
const MAX_FILES: usize = 2_000;
const MAX_LINES: usize = 5_000;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CohorteFileStatus {
    Added,
    Modified,
    Deleted,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteChangedFile {
    pub path: String,
    pub status: CohorteFileStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    /// The two figures say nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteChangeGroup {
    pub name: String,
    pub additions: u64,
    pub deletions: u64,
    pub files: Vec<CohorteChangedFile>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteChanges {
    pub groups: Vec<CohorteChangeGroup>,
    pub files: u64,
    pub more: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CohorteTicketMore {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<CohorteChanges>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decide: Option<CohorteDecide>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub red: Option<CohorteRedChecks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<CohorteActivity>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteDiffLine {
    /// `hunk`, `add`, `del`, `ctx` or `note`.
    pub kind: &'static str,
    #[serde(rename = "oldNo", skip_serializing_if = "Option::is_none")]
    pub old_no: Option<u64>,
    #[serde(rename = "newNo", skip_serializing_if = "Option::is_none")]
    pub new_no: Option<u64>,
    pub text: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteFileDiff {
    pub path: String,
    pub lines: Vec<CohorteDiffLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

// ---------- reading ----------

/// The characters that reorder what is read.
const BIDI: [char; 12] = [
    '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}',
    '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

fn mark(c: char) -> String {
    format!("<U+{:04X}>", u32::from(c))
}

/// A listed path as the repository names it, to be asked for. A control character stays marked.
fn unmarked(path: &str) -> String {
    BIDI.iter().fold(path.to_string(), |path, &c| {
        path.replace(&mark(c), c.encode_utf8(&mut [0; 4]))
    })
}

/// SEC-1: a control or bidirectional character is written out, never dropped, so that it is seen.
/// At most `max` characters, and a mark is never split.
fn shown(text: &str, max: usize, keep_tab: bool) -> String {
    let mut out = String::new();
    let mut length = 0;
    for c in text.chars() {
        let hidden = (c.is_control() && !(keep_tab && c == '\t')) || BIDI.contains(&c);
        let mark = hidden.then(|| mark(c));
        length += mark.as_ref().map_or(1, String::len);
        if length > max {
            break;
        }
        match mark {
            Some(mark) => out.push_str(&mark),
            None => out.push(c),
        }
    }
    out
}

/// Cohorte's own words, on one line; blank reads as absent.
fn words(value: &Value) -> Option<String> {
    Some(sanitize(value.as_str()?, MAX_WORDS)).filter(|t| !t.is_empty())
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The answer, when it is `<name>/1`.
fn document(bytes: &[u8], name: &str) -> Option<Value> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let version = value["schema"]
        .as_str()?
        .strip_prefix(name)?
        .strip_prefix('/')?;
    (version.split('.').next() == Some("1")).then_some(value)
}

/// `None`: no path to list, or one too long to be asked for again.
fn changed_file(value: &Value) -> Option<CohorteChangedFile> {
    let raw = value["path"].as_str().filter(|p| !p.is_empty())?;
    // Uncut: a shortened path would name another file. A mark only lengthens it.
    let path = shown(raw, usize::MAX, false);
    if path.chars().count() > MAX_PATH {
        return None;
    }
    let binary = value["binary"].as_bool() == Some(true);
    let (plus, minus) = (value["plus"].as_u64(), value["minus"].as_u64());
    Some(CohorteChangedFile {
        path,
        status: match value["status"].as_str() {
            Some("A") => CohorteFileStatus::Added,
            Some("D") => CohorteFileStatus::Deleted,
            _ => CohorteFileStatus::Modified,
        },
        additions: plus.unwrap_or_default(),
        deletions: minus.unwrap_or_default(),
        binary,
        uncounted: value["uncounted"].as_bool() == Some(true)
            || (!binary && (plus.is_none() || minus.is_none())),
    })
}

fn changes(value: &Value) -> Option<CohorteChanges> {
    if !value.is_object() {
        return None;
    }
    let error = words(&value["error"]);
    let mut groups = Vec::new();
    let (mut listed, mut left_out) = (0, 0);
    // With an error, Cohorte's words are all there is to show.
    let published = error.is_none().then(|| items(&value["groups"]));
    for group in published.into_iter().flatten() {
        let mut files = Vec::new();
        for file in items(&group["files"]) {
            match changed_file(file).filter(|_| listed < MAX_FILES) {
                Some(file) => {
                    files.push(file);
                    listed += 1;
                }
                None => left_out += 1,
            }
        }
        if files.is_empty() {
            continue;
        }
        groups.push(CohorteChangeGroup {
            name: sanitize(group["name"].as_str().unwrap_or_default(), MAX_NAME),
            additions: group["plus"].as_u64().unwrap_or_default(),
            deletions: group["minus"].as_u64().unwrap_or_default(),
            files,
        });
    }
    let more = value["more"]
        .as_u64()
        .unwrap_or_default()
        .saturating_add(left_out);
    Some(CohorteChanges {
        groups,
        files: value["files"]
            .as_u64()
            .unwrap_or_else(|| more.saturating_add(listed as u64)),
        more,
        error,
    })
}

/// `None`: not `cohorte.ticket-detail/1`.
fn detail_document(bytes: &[u8]) -> Option<Value> {
    document(bytes, "cohorte.ticket-detail")
}

fn more_of(answer: &Value) -> CohorteTicketMore {
    CohorteTicketMore {
        changes: changes(&answer["detail"]["changes"]),
        decide: decide_detail::decide(answer),
        red: decide_detail::red(answer),
        activity: activity::activity(answer),
    }
}

/// Anything but `cohorte.ticket-detail/1` is another Cohorte, which publishes nothing here.
pub(super) fn parse_more(bytes: &[u8]) -> CohorteTicketMore {
    detail_document(bytes)
        .map(|answer| more_of(&answer))
        .unwrap_or_default()
}

/// `None`: an entry that is no heading, note or line.
fn diff_line(value: &Value) -> Option<CohorteDiffLine> {
    let line = |kind, old_no, new_no, text: &str| CohorteDiffLine {
        kind,
        old_no,
        new_no,
        text: shown(text, MAX_LINE, true),
    };
    if let Some(heading) = value["hunk"].as_str() {
        return Some(line("hunk", None, None, heading));
    }
    if let Some(note) = value["note"].as_str() {
        return Some(line("note", None, None, note));
    }
    let text = value["t"].as_str()?;
    let (old_no, new_no) = (value["o"].as_u64(), value["n"].as_u64());
    match value["s"].as_str()? {
        "+" => Some(line("add", None, new_no, text)),
        "-" => Some(line("del", old_no, None, text)),
        " " => Some(line("ctx", old_no, new_no, text)),
        _ => None,
    }
}

/// `path`: the one that was asked for. `None`: not `cohorte.ticket-diff/1`.
fn parse_diff(bytes: &[u8], path: &str) -> Option<CohorteFileDiff> {
    let value = document(bytes, "cohorte.ticket-diff")?;
    let mut read = items(&value["lines"]).filter_map(diff_line);
    let lines: Vec<_> = read.by_ref().take(MAX_LINES).collect();
    Some(CohorteFileDiff {
        path: path.into(),
        cut: read.next().is_some(),
        lines,
        note: words(&value["note"]),
    })
}

// ---------- the runs ----------

/// A path that stays under the project's root and reads as no option. `..` is refused as a part of
/// the path, not inside a name (`[...slug].tsx`).
fn valid_path(path: &str) -> bool {
    let mut start = path.chars();
    let drive = start.next().is_some_and(|c| c.is_ascii_alphabetic()) && start.next() == Some(':');
    !path.is_empty()
        && path.chars().count() <= MAX_PATH
        && !path.starts_with(['-', '/', '\\'])
        && !drive
        && !path.chars().any(char::is_control)
        && !path.split(['/', '\\']).any(|part| part == "..")
}

fn failed(why: &str) -> AppError {
    AppError::new(ErrorCode::CohorteReadFailed, why)
}

pub(super) fn more_args(id: &str, root: &str) -> Vec<String> {
    [
        "ticket",
        "show",
        id,
        "--detail",
        "--json",
        "--project",
        root,
    ]
    .map(String::from)
    .to_vec()
}

fn diff_args(id: &str, path: &str, root: &str) -> Vec<String> {
    ["ticket", "diff", id, path, "--json", "--project", root]
        .map(String::from)
        .to_vec()
}

/// The bytes of one `ticket show --detail`.
fn detail_bytes(
    found: &Located,
    id: &str,
    commands: Commands,
    timeout: Duration,
) -> Result<Vec<u8>, AppError> {
    let args = more_args(id, &root_argument(found));
    let command = commands(Kind::Read, &found.key, &args);
    read::succeeded_within(command, timeout)
}

/// That run's document; `None` when it is not one.
pub(super) fn detail_answer(
    found: &Located,
    id: &str,
    commands: Commands,
    timeout: Duration,
) -> Result<Option<Value>, AppError> {
    detail_bytes(found, id, commands, timeout).map(|out| detail_document(&out))
}

fn more_from(
    found: &Located,
    id: &str,
    commands: Commands,
    timeout: Duration,
) -> Result<CohorteTicketMore, AppError> {
    detail_bytes(found, id, commands, timeout).map(|out| parse_more(&out))
}

/// How the run that carries a path is built; `None` when this install cannot receive it.
type PathCommands<'a> = &'a dyn Fn(&GroupKey, &[String]) -> Option<CommandBuilder>;

/// The path is checked before anything is built, let alone started.
fn diff_from(
    found: &Located,
    id: &str,
    path: &str,
    build: PathCommands,
) -> Result<CohorteFileDiff, AppError> {
    if !valid_path(path) {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "not a file of the project",
        ));
    }
    let args = diff_args(id, &unmarked(path), &root_argument(found));
    let command = build(&found.key, &args)
        .ok_or_else(|| failed("This install of Cohorte cannot receive a file's path"))?;
    let out = read::succeeded(command)?;
    parse_diff(&out, path).ok_or_else(|| failed("Cohorte's answer is unreadable"))
}

/// `francois:cohorte:ticketMore`.
pub(super) fn ticket_more(
    hub: &Hub,
    project_id: &str,
    id: &str,
) -> Result<CohorteTicketMore, AppError> {
    let found = read::find(hub, project_id, id)?;
    more_from(&found, id, &command::command, MORE_TIMEOUT)
}

/// `francois:cohorte:fileDiff`.
pub(super) fn file_diff(
    hub: &Hub,
    project_id: &str,
    id: &str,
    path: &str,
) -> Result<CohorteFileDiff, AppError> {
    let found = read::find(hub, project_id, id)?;
    diff_from(&found, id, path, &command::path_command)
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
