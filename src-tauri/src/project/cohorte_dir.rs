//! The optional per-project Cohorte folder (`ProjectMeta.cohorteDir`): what a Claude folder is
//! (specs/say-which-folder-the-cohorte-folder-field-wants.md FR-1), how `project_update` reads
//! and refuses it, and the registry view the `cohorte` domain groups from.

use super::*;
use crate::ipc::{AppError, ErrorCode};
use serde_json::Value;
use std::path::Path;
use tauri::{AppHandle, Manager};

const MISSING_MSG: &str =
    "This folder does not exist. Give the full path of a Claude folder, for example ~/.claude-perso.";
const OWN_ROOT_MSG: &str = "This is the project's own folder. Choose the Claude folder where Cohorte keeps its tickets, for example ~/.claude-perso.";
const NOT_CLAUDE_MSG: &str = "This is not a Claude folder. Choose the one where Cohorte keeps this project's tickets, for example ~/.claude-perso.";
/// What Claude Code writes in a folder it runs with; only its existence is looked at.
const CLAUDE_MARKER: &str = ".claude.json";

/// `None` leaves the field, `Some(None)` clears it, `Some(Some(dir))` sets it.
pub(crate) type CohorteDirPatch = Option<Option<String>>;

/// Read off the raw payload: a command argument cannot tell an omitted key from `null`. The
/// folder itself is judged by [`check_patch`].
pub(crate) fn requested(value: Option<&Value>) -> Result<CohorteDirPatch, AppError> {
    match value {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(raw)) => Ok(Some(Some(raw.clone()))),
        Some(_) => Err(refused(CohorteDirRefusal::Missing)),
    }
}

/// Why a folder cannot be a project's Cohorte folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CohorteDirRefusal {
    Missing,
    OwnRoot,
    NotClaude,
}

fn refused(why: CohorteDirRefusal) -> AppError {
    let message = match why {
        CohorteDirRefusal::Missing => MISSING_MSG,
        CohorteDirRefusal::OwnRoot => OWN_ROOT_MSG,
        CohorteDirRefusal::NotClaude => NOT_CLAUDE_MSG,
    };
    AppError::new(ErrorCode::InvalidInput, message)
}

/// What a folder is judged against.
pub struct CohorteDirPlaces<'a> {
    pub own_root: &'a str,
    pub other_roots: &'a [String],
    pub home: Option<&'a Path>,
    /// The `CLAUDE_CONFIG_DIR` of each Claude account of Francois.
    pub account_folders: &'a [String],
}

/// Symlinks resolved, then compared as the registry compares roots. A path that cannot be
/// resolved is compared as written.
pub fn folder_identity(path: &str) -> Vec<String> {
    match std::fs::canonicalize(path) {
        Ok(resolved) => root_components(&resolved.to_string_lossy()),
        Err(_) => root_components(path),
    }
}

/// `/root` or `/home/<name>` inside a distro.
fn is_distro_home(path: &str) -> bool {
    crate::wsl::wsl_unc_to_linux(path).is_some_and(|(_, linux)| {
        linux == "/root"
            || linux
                .strip_prefix("/home/")
                .is_some_and(|name| !name.is_empty() && !name.contains('/'))
    })
}

/// FR-1, first match wins; `None`: it is a Claude folder. Existence only: no file is opened.
pub fn cohorte_dir_refusal(path: &str, places: &CohorteDirPlaces) -> Option<CohorteDirRefusal> {
    let folder = Path::new(path);
    if !folder.is_absolute() || !folder.is_dir() {
        return Some(CohorteDirRefusal::Missing);
    }
    let identity = folder_identity(path);
    let is = |other: &str| !other.is_empty() && folder_identity(other) == identity;
    if is(places.own_root) {
        return Some(CohorteDirRefusal::OwnRoot);
    }
    // Before the markers: the home holds a `.claude.json`, and Cohorte run with a wrong folder
    // can leave one in a project.
    let is_home = places.home.is_some_and(|home| is(&home.to_string_lossy()));
    if is_home || is_distro_home(path) || places.other_roots.iter().any(|root| is(root)) {
        return Some(CohorteDirRefusal::NotClaude);
    }
    let built_in = places
        .home
        .is_some_and(|home| is(&home.join(".claude").to_string_lossy()));
    if built_in
        || places.account_folders.iter().any(|account| is(account))
        || folder.join(CLAUDE_MARKER).is_file()
    {
        return None;
    }
    // The built-in folder of any system or distribution; never a registered project's `.claude`.
    let beside = folder.file_name().is_some_and(|name| name == ".claude")
        && folder.parent().is_some_and(|parent| {
            let parent_identity = folder_identity(&parent.to_string_lossy());
            let in_a_project = std::iter::once(places.own_root)
                .chain(places.other_roots.iter().map(String::as_str))
                .any(|root| folder_identity(root) == parent_identity);
            !in_a_project && parent.join(CLAUDE_MARKER).is_file()
        });
    (!beside).then_some(CohorteDirRefusal::NotClaude)
}

/// Trimmed, a leading `~` expanded, separators unified.
fn expand(raw: &str, home: Option<&Path>) -> String {
    let trimmed = raw.trim();
    let after_tilde = trimmed
        .strip_prefix('~')
        .filter(|rest| rest.is_empty() || rest.starts_with(std::path::is_separator));
    match (after_tilde, home) {
        (Some(rest), Some(home)) => {
            let rest = rest.trim_start_matches(std::path::is_separator);
            normalize_root(&home.join(rest).to_string_lossy())
        }
        _ => normalize_root(trimmed),
    }
}

/// The folder to store, or the refusal to show under the field.
pub(crate) fn validate(raw: &str, places: &CohorteDirPlaces) -> Result<String, AppError> {
    let folder = expand(raw, places.home);
    match cohorte_dir_refusal(&folder, places) {
        Some(why) => Err(refused(why)),
        None => Ok(folder),
    }
}

/// FR-2: judges the folder of an update before anything of it is written. The registry lock is
/// held only to copy the roots. An unknown project is left to the update to report.
pub(crate) fn check_patch(
    state: &ProjectRegistry,
    project_id: &str,
    new_root: Option<&str>,
    patch: CohorteDirPatch,
    home: Option<&Path>,
    account_folders: &[String],
) -> Result<CohorteDirPatch, AppError> {
    let Some(Some(raw)) = patch else {
        return Ok(patch);
    };
    let (mut own_root, mut other_roots) = (None, Vec::new());
    {
        let doc = state
            .doc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for project in &doc.projects {
            if project.id == project_id {
                own_root = Some(project.root.clone());
            } else {
                other_roots.push(project.root.clone());
            }
        }
    }
    let Some(own_root) = own_root else {
        return Ok(Some(Some(raw)));
    };
    // An update that also moves the project is judged against where it goes.
    let own_root = new_root.map(normalize_root).unwrap_or(own_root);
    let places = CohorteDirPlaces {
        own_root: &own_root,
        other_roots: &other_roots,
        home,
        account_folders,
    };
    validate(&raw, &places).map(|folder| Some(Some(folder)))
}

/// A registered project, as far as picking its Cohorte folder goes.
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub root: String,
    pub cohorte_dir: Option<String>,
    pub account_id: Option<String>,
}

pub fn folder_rows(app: &AppHandle) -> Vec<FolderRow> {
    let Some(state) = app.try_state::<ProjectRegistry>() else {
        return Vec::new();
    };
    let doc = state
        .doc
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    doc.projects
        .iter()
        .map(|p| FolderRow {
            id: p.id.clone(),
            name: p.name.clone(),
            root: p.root.clone(),
            cohorte_dir: p.cohorte_dir.clone(),
            account_id: p.defaults.account_id.clone(),
        })
        .collect()
}

#[cfg(test)]
#[path = "cohorte_dir_tests.rs"]
mod tests;
