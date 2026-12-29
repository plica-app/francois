//! `francois:cohorte:folders` (specs/say-which-folder-the-cohorte-folder-field-wants.md FR-4):
//! the Claude folders of this computer that hold something for a project, one read at a time.

use super::elsewhere::has_tickets;
use super::folder::uses_cohorte;
use super::{lane, GroupKey, Hub, Member};
use crate::project::{cohorte_dir_refusal, folder_identity, CohorteDirPlaces};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

const MAX_LOOKED: usize = 8;

/// Contract `CohorteFolder`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CohorteFolder {
    pub path: String,
    pub tickets: usize,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct CohorteFolders {
    pub folders: Vec<CohorteFolder>,
}

/// What the places to look in are taken from.
pub(super) struct Sources {
    pub(super) project_id: String,
    pub(super) root: String,
    pub(super) other_roots: Vec<String>,
    /// The `cohorteDir` of the other projects.
    pub(super) other_dirs: Vec<String>,
    pub(super) home: Option<PathBuf>,
    /// The home of the project's distribution, for a project inside WSL.
    pub(super) distro_home: Option<PathBuf>,
    /// The Claude accounts in registry order; `None` = the built-in one.
    pub(super) accounts: Vec<Option<String>>,
    /// The project's own `cohorteDir` as the registry has it now.
    pub(super) cohorte_dir: Option<String>,
}

impl Sources {
    /// Whether `path` is not a Claude folder this project can be read from (FR-1).
    fn refuses(&self, path: &str) -> bool {
        let account_folders: Vec<String> = self.accounts.iter().flatten().cloned().collect();
        let rules = CohorteDirPlaces {
            own_root: &self.root,
            other_roots: &self.other_roots,
            home: self.home.as_deref(),
            account_folders: &account_folders,
        };
        cohorte_dir_refusal(path, &rules).is_some()
    }
}

fn text(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// The folders directly in `home` whose name starts with `.claude`, by name. Nothing else of
/// the home is touched.
fn claude_named(home: Option<&Path>) -> Vec<String> {
    let Some(Ok(entries)) = home.map(std::fs::read_dir) else {
        return Vec::new();
    };
    let mut names: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|name| name.to_string_lossy().starts_with(".claude"))
        .collect();
    names.sort();
    let home = home.unwrap_or_else(|| Path::new(""));
    names
        .into_iter()
        .map(|name| text(home.join(name)))
        .collect()
}

/// In the order of FR-4: only Claude folders, each once, without `current`, at most 8.
pub(super) fn places(sources: &Sources, current: Option<&str>) -> Vec<String> {
    let home = sources.home.as_deref();
    let accounts = sources.accounts.iter().filter_map(|folder| {
        folder
            .clone()
            .or_else(|| home.map(|home| text(home.join(".claude"))))
    });
    let mut seen: Vec<_> = current.map(folder_identity).into_iter().collect();
    accounts
        .chain(claude_named(home))
        .chain(claude_named(sources.distro_home.as_deref()))
        .chain(sources.other_dirs.iter().cloned())
        .filter(|path| !sources.refuses(path))
        .filter(|path| {
            let identity = folder_identity(path);
            let new = !seen.contains(&identity);
            if new {
                seen.push(identity);
            }
            new
        })
        .take(MAX_LOOKED)
        .collect()
}

impl Hub {
    /// Blocks while it reads; one lookup at a time, ended by `stop_all`.
    pub(super) fn offer(&self, sources: &Sources) -> Vec<CohorteFolder> {
        let _one = self.offering.lock().unwrap_or_else(PoisonError::into_inner);
        if !uses_cohorte(&sources.root) {
            return Vec::new();
        }
        let id = &sources.project_id;
        let (own, misplaced) = {
            let groups = self.lock();
            let own = groups.by_key.iter().find_map(|(key, group)| {
                let member = group.members.iter().find(|m| &m.project_id == id)?;
                Some((key.clone(), member.clone()))
            });
            (own, groups.misplaced.contains(id))
        };
        let distro = crate::wsl::wsl_unc_to_linux(&sources.root).map(|(distro, _)| distro);
        // The built-in folder of where the project runs.
        let built_in = sources
            .distro_home
            .as_deref()
            .or(sources.home.as_deref())
            .map(|home| text(home.join(".claude")));
        let (planned, member) = match own {
            Some((key, member)) => (Some(key), member),
            None if misplaced => (None, Member::new(id, id, &sources.root)),
            // Not planned yet: what it reads is not known.
            None => return Vec::new(),
        };
        // `refresh` re-plans off-thread: a folder selected a moment ago is not planned yet.
        let selected = sources
            .cohorte_dir
            .as_ref()
            .filter(|dir| {
                planned
                    .as_ref()
                    .is_none_or(|key| key.folder.as_ref() != Some(*dir))
            })
            .filter(|dir| !sources.refuses(dir))
            .map(|dir| GroupKey {
                folder: Some(dir.clone()),
                distro: distro.clone(),
            });
        let read = selected.or(planned);
        if read
            .as_ref()
            .and_then(|key| self.document_of(key))
            .is_some_and(|document| has_tickets(&document, &member))
        {
            return Vec::new();
        }
        let current = read.and_then(|key| key.folder.or(built_in));
        let host_built_in = sources
            .home
            .as_deref()
            .map(|home| folder_identity(&text(home.join(".claude"))));
        places(sources, current.as_deref())
            .into_iter()
            .filter_map(|path| {
                // Read as the account is: with no `CLAUDE_CONFIG_DIR`. Inside a distro that
                // would be the distribution's own folder, not this one.
                let unset = distro.is_none() && host_built_in == Some(folder_identity(&path));
                let key = GroupKey {
                    folder: (!unset).then(|| path.clone()),
                    distro: distro.clone(),
                };
                let document = self.document_of(&key)?;
                has_tickets(&document, &member).then(|| CohorteFolder {
                    tickets: lane::entries(&document, std::slice::from_ref(&member))
                        .1
                        .len(),
                    path,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "offer_tests.rs"]
mod tests;
