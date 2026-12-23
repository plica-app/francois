//! PLIC-31: the mission worktrees this process knows, so **Francois's own** background git (the
//! Changes panel, the code explorer — every call through `diff::git::git`) reads them under the
//! same environment as the session's own git ([`super::git::session_env`]). Without it, a
//! `git status` of the panel ran the repository's `core.fsmonitor`, its clean and smudge filters
//! and its diff driver in the mission worktree (`session_git_trap_tests`).
//!
//! Registered when a remote session is launched ([`super::launch::start`]) and when one is loaded
//! from disk. A folder inside a registered worktree is covered too.

use std::sync::{Mutex, OnceLock};

/// A mission worktree and the filters git sees there (MI-11 M-d: [`super::git::filter_overrides`]).
struct Entry {
    path: String,
    filters: Vec<String>,
}

fn set() -> &'static Mutex<Vec<Entry>> {
    static SET: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(Vec::new()))
}

fn norm(p: &str) -> String {
    let s = p.replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).trim_end_matches('/');
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_string()
    }
}

/// `path` is a mission worktree; the filters git sees there are read now (again on every turn,
/// so a filter the person adds later is neutralised from the next turn on). A listing git
/// cannot give keeps what was known (`lfs` is always neutralised).
pub(crate) fn register(path: &str) {
    let filters = super::git::filters_in(path);
    register_with(path, filters);
}

/// [`register`] with the filters given (`None`: keep what is known).
pub(crate) fn register_with(path: &str, filters: Option<Vec<String>>) {
    let p = norm(path);
    if p.is_empty() {
        return;
    }
    let mut s = set().lock().unwrap_or_else(|e| e.into_inner());
    match s.iter_mut().find(|e| e.path == p) {
        Some(e) => {
            if let Some(f) = filters {
                e.filters = f;
            }
        }
        None => s.push(Entry {
            path: p,
            filters: filters.unwrap_or_default(),
        }),
    }
}

fn inside(c: &str, p: &str) -> bool {
    c == p || c.starts_with(&format!("{p}/"))
}

/// `cwd` is a registered mission worktree or a folder inside one.
pub(crate) fn covers(cwd: &str) -> bool {
    let c = norm(cwd);
    set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|e| inside(&c, &e.path))
}

/// The filters known for the mission worktree(s) covering `cwd`; none elsewhere.
pub(crate) fn filters_for(cwd: &str) -> Vec<String> {
    let c = norm(cwd);
    let mut out: Vec<String> = Vec::new();
    for e in set().lock().unwrap_or_else(|e| e.into_inner()).iter() {
        if inside(&c, &e.path) {
            for f in &e.filters {
                if !out.contains(f) {
                    out.push(f.clone());
                }
            }
        }
    }
    out
}

/// The environment Francois's own git adds in `cwd`: the session's git environment in a mission
/// worktree (its filters included), nothing elsewhere (an ordinary session keeps its fsmonitor,
/// filters and drivers).
pub(crate) fn git_env_for(cwd: &str) -> Vec<(String, String)> {
    if covers(cwd) {
        super::git::session_env_with(&filters_for(cwd))
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_worktree_and_its_folders_are_covered_and_nothing_else() {
        let id = crate::session::uuid();
        let wt = format!("C:\\wt\\fr-{id}\\");
        register(&wt);
        assert!(covers(&format!("C:/wt/fr-{id}")));
        assert!(covers(&format!("C:/wt/fr-{id}/src")));
        assert!(!covers(&format!("C:/wt/fr-{id}-other")));
        assert!(!covers("C:/wt"));
        assert_eq!(
            git_env_for(&format!("C:/wt/fr-{id}/src")),
            super::super::git::session_env()
        );
        assert!(git_env_for(&format!("C:/elsewhere/{id}")).is_empty());
    }

    /// PLIC-31 (MI-11 M-d): the filters known for a worktree reach Francois's own git there.
    #[test]
    fn a_worktrees_filters_are_neutralised_in_its_git_env() {
        let id = crate::session::uuid();
        let wt = format!("C:/wt/fr-f-{id}");
        register_with(&wt, Some(vec!["crypt".into()]));
        assert_eq!(filters_for(&format!("{wt}/src")), ["crypt"]);
        let env = git_env_for(&wt);
        assert!(env.iter().any(|(_, v)| v == "filter.crypt.smudge"));
        assert!(env.iter().any(|(_, v)| v == "filter.lfs.process"));
        // An unreadable listing keeps what was known.
        register_with(&wt, None);
        assert_eq!(filters_for(&wt), ["crypt"]);
        assert!(filters_for(&format!("C:/wt/fr-f-{id}-other")).is_empty());
    }
}
