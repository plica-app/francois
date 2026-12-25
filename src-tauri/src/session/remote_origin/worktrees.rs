//! PLIC-31: the mission worktrees this process knows, so **Francois's own** background git (the
//! Changes panel, the code explorer — every call through `diff::git::git`) reads them under the
//! same environment as the session's own git ([`super::git::session_env`]). Without it, a
//! `git status` of the panel ran the repository's `core.fsmonitor`, its clean and smudge filters
//! and its diff driver in the mission worktree (`session_git_trap_tests`).
//!
//! Registered when a remote session is launched ([`super::launch::start`]) and when one is loaded
//! from disk. A folder inside a registered worktree is covered too, under any name of it: git
//! answers with the resolved path, so a worktree reached through a junction, a symlink or a short
//! 8.3 name would otherwise lose its cover at the second git call.

use std::sync::{Mutex, OnceLock};

/// A mission worktree and the filters git sees there (MI-11 M-d: [`super::git::filter_overrides`]).
struct Entry {
    path: String,
    /// The same folder with its links and short names resolved, when the disk answers.
    real: Option<String>,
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

/// `path` resolved on disk, in the form [`norm`] gives.
fn resolved(path: &str) -> Option<String> {
    let real = std::fs::canonicalize(path).ok()?;
    let real = real.to_string_lossy().replace('\\', "/");
    Some(match real.strip_prefix("//?/UNC/") {
        Some(share) => norm(&format!("//{share}")),
        None => norm(&real),
    })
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
    let real = resolved(path);
    let mut s = set().lock().unwrap_or_else(|e| e.into_inner());
    match s.iter_mut().find(|e| e.path == p) {
        Some(e) => {
            if real.is_some() {
                e.real = real;
            }
            if let Some(f) = filters {
                e.filters = f;
            }
        }
        None => s.push(Entry {
            path: p,
            real,
            filters: filters.unwrap_or_default(),
        }),
    }
}

fn inside(c: &str, p: &str) -> bool {
    c == p || c.starts_with(&format!("{p}/"))
}

/// The names to look `cwd` up by: as given, and resolved. The disk is read only once a mission
/// worktree is known, so git calls cost nothing more without one.
fn names_of(cwd: &str) -> Vec<String> {
    let known = !set().lock().unwrap_or_else(|e| e.into_inner()).is_empty();
    let real = if known { resolved(cwd) } else { None };
    std::iter::once(norm(cwd)).chain(real).collect()
}

impl Entry {
    fn covers(&self, names: &[String]) -> bool {
        names.iter().any(|n| {
            inside(n, &self.path) || self.real.as_deref().is_some_and(|real| inside(n, real))
        })
    }
}

/// `cwd` is a registered mission worktree or a folder inside one.
pub(crate) fn covers(cwd: &str) -> bool {
    let names = names_of(cwd);
    set()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|e| e.covers(&names))
}

/// The filters known for the mission worktree(s) covering `cwd`; none elsewhere.
pub(crate) fn filters_for(cwd: &str) -> Vec<String> {
    let names = names_of(cwd);
    let mut out: Vec<String> = Vec::new();
    for e in set().lock().unwrap_or_else(|e| e.into_inner()).iter() {
        if e.covers(&names) {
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

    /// The same folder under another name (a junction, a symlink, a short 8.3 name) is the same
    /// worktree: git answers with the resolved path whatever name the session was given.
    #[test]
    fn a_worktree_is_covered_under_every_name_of_its_folder() {
        let root = std::env::temp_dir().join(format!("fr-alias-{}", crate::session::uuid()));
        let (real, alias) = (root.join("real"), root.join("alias"));
        for d in ["one/src", "two/src"] {
            std::fs::create_dir_all(real.join(d)).unwrap();
        }
        #[cfg(windows)]
        assert!(crate::process_util::spawn("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&alias)
            .arg(&real)
            .output()
            .unwrap()
            .status
            .success());
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let at = |base: &std::path::Path, d: &str| base.join(d).to_string_lossy().to_string();

        register_with(&at(&alias, "one"), Some(vec!["crypt".into()]));
        assert!(covers(&at(&real, "one/src")));
        assert_eq!(filters_for(&at(&real, "one/src")), ["crypt"]);
        register_with(&at(&real, "two"), Some(vec!["crypt".into()]));
        assert!(covers(&at(&alias, "two/src")));
        assert_eq!(filters_for(&at(&alias, "two/src")), ["crypt"]);
        assert!(!covers(&at(&real, "")));

        #[cfg(windows)]
        let _ = std::fs::remove_dir(&alias);
        #[cfg(unix)]
        let _ = std::fs::remove_file(&alias);
        let _ = std::fs::remove_dir_all(&root);
    }
}
