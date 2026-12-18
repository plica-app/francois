//! PLIC-31: the mission worktrees this process knows, so **Francois's own** background git (the
//! Changes panel, the code explorer — every call through `diff::git::git`) reads them under the
//! same environment as the session's own git ([`super::git::session_env`]). Without it, a
//! `git status` of the panel ran the repository's `core.fsmonitor`, its clean and smudge filters
//! and its diff driver in the mission worktree (`session_git_trap_tests`).
//!
//! Registered when a remote session is launched ([`super::launch::start`]) and when one is loaded
//! from disk. A folder inside a registered worktree is covered too.

use std::sync::{Mutex, OnceLock};

fn set() -> &'static Mutex<Vec<String>> {
    static SET: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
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

/// `path` is a mission worktree.
pub(crate) fn register(path: &str) {
    let p = norm(path);
    if p.is_empty() {
        return;
    }
    let mut s = set().lock().unwrap_or_else(|e| e.into_inner());
    if !s.contains(&p) {
        s.push(p);
    }
}

/// `cwd` is a registered mission worktree or a folder inside one.
pub(crate) fn covers(cwd: &str) -> bool {
    let c = norm(cwd);
    set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|p| c == *p || c.starts_with(&format!("{p}/")))
}

/// The environment Francois's own git adds in `cwd`: the session's git environment in a mission
/// worktree, nothing elsewhere (an ordinary session keeps its fsmonitor, filters and drivers).
pub(crate) fn git_env_for(cwd: &str) -> Vec<(String, String)> {
    if covers(cwd) {
        super::git::session_env()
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
}
