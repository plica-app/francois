//! PLIC-31 (MI-11 H2-a): the mission worktree **as written on disk**, checked after the
//! extraction and before the agent starts.
//!
//! The plan's check ([`super::git::repo_shaped_dir`]) compares the paths a commit *names*. NTFS
//! joins paths that are written differently into one folder: an 8.3 alias (`aparen~1` is
//! `aparentdir` on a volume that makes short names — C: does, E: does not) or a case it folds
//! (`ÉÉ` / `éé`). So a commit can spread `HEAD`, `config`, `objects` and `refs` over paths that
//! each look harmless and still check out as one folder git opens with `--git-dir`. Here the
//! folders are read back by their **real** names:
//!
//! * a folder holding `HEAD` beside any of `config`, `config.worktree`, `commondir`, `objects`,
//!   `refs`, or `config` beside `objects` or `refs`, is refused — the plan's rules R1/R2;
//! * a file whose first bytes are `gitdir:` is refused — MI-11 H2-b, again on what was written
//!   (a link checked out as a file included).
//!
//! * a **link** — symbolic link or junction — is refused (N-B3): `--git-dir=vendor/archive` would
//!   follow it to a git directory outside the tree, and nothing here can check where it will lead
//!   later. git writes links as plain files unless `core.symlinks` is on (Git for Windows' default
//!   is off), so this only meets a person who turned it on. `-c core.symlinks=false` on the
//!   `worktree add` was the alternative; it is not free of side effects: the same person's own
//!   git, link-aware, would then show every committed link as changed and could commit it as a
//!   plain file.
//!
//! No link is ever followed: the walk stays inside the worktree. Any error reading the tree
//! refuses (fail closed).

use super::Refusal;
use crate::ipc::AppError;
use std::path::Path;

/// The first folder of `root` (relative, `/` separated; `""` is `root` itself) shaped like a git
/// directory, the first file that points at one, or the first link.
pub(crate) fn find(root: &Path) -> std::io::Result<Option<String>> {
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let (mut head, mut config, mut other, mut tree) = (false, false, false, false);
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = std::fs::symlink_metadata(entry.path())?;
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "head" => head = true,
                "config" => config = true,
                "config.worktree" | "commondir" => other = true,
                "objects" | "refs" => tree = true,
                _ => {}
            }
            let child = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            // A symbolic link or a junction (Windows: any name-surrogate reparse point). Other
            // reparse points — a cloud placeholder — are ordinary files and folders: walked.
            if meta.file_type().is_symlink() {
                return Ok(Some(child));
            }
            if meta.is_dir() {
                // The worktree's own `.git` is a file; a folder of that name is the repository's.
                stack.push((entry.path(), child));
            } else if meta.is_file()
                // The worktree's own `.git` file, written by `git worktree add` (git checks out
                // no `.git` path of a commit).
                && !(rel.is_empty() && name.eq_ignore_ascii_case(".git"))
                && starts_with_gitdir(&entry.path())?
            {
                return Ok(Some(child));
            }
        }
        if (head && (config || other || tree)) || (config && tree) {
            return Ok(Some(rel));
        }
    }
    Ok(None)
}

fn starts_with_gitdir(path: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let mut buf = [0u8; 7];
    let mut f = std::fs::File::open(path)?;
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(super::git::is_gitfile(&buf[..n]))
}

/// [`find`] as the launch's refusal: `unsupported` when the worktree holds either shape, `git`
/// when it cannot be read.
pub(crate) fn check(worktree: &str) -> Result<(), AppError> {
    match find(Path::new(worktree)) {
        Ok(None) => Ok(()),
        Ok(Some(at)) => Err(Refusal::Unsupported.error(format!(
            "the worktree as written on disk holds a git directory, a pointer to one or a link ({})",
            if at.is_empty() { "at its root" } else { &at }
        ))),
        Err(e) => Err(Refusal::Git.error(format!("could not read the worktree back: {e}"))),
    }
}

/// A junction at `link` leading to the folder `target` (tests; needs no privilege, unlike a
/// symbolic link).
#[cfg(all(test, windows))]
pub(crate) fn junction(link: &Path, target: &Path) {
    let o = crate::process_util::spawn("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(link.to_string_lossy().replace('/', "\\"))
        .arg(target.to_string_lossy().replace('/', "\\"))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

#[cfg(all(test, not(windows)))]
pub(crate) fn junction(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("fr-disk-shape-{}", crate::session::uuid()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(root: &Path, rel: &str, content: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    #[test]
    fn an_ordinary_tree_passes_and_each_shape_is_found() {
        let d = tmp();
        touch(&d, ".git", "gitdir: E:/repo/.git/worktrees/x\n");
        touch(&d, "src/objects/model.rs", "x");
        touch(&d, "config", "[app]");
        touch(&d, "HEAD.md", "notes");
        touch(&d, "docs/git.md", "a line\ngitdir: in the middle\n");
        assert_eq!(find(&d).unwrap(), None);
        for (rel, extra) in [
            ("a/b", vec!["HEAD", "config"]),
            ("c", vec!["HEAD", "commondir"]),
            ("e", vec!["config", "refs/x"]),
            ("f", vec!["Head", "OBJECTS/x"]),
        ] {
            let e = tmp();
            for name in &extra {
                touch(&e, &format!("{rel}/{name}"), "x");
            }
            assert_eq!(find(&e).unwrap().as_deref(), Some(rel), "{extra:?}");
            assert!(check(&e.to_string_lossy()).is_err());
            let _ = std::fs::remove_dir_all(e);
        }
        let _ = std::fs::remove_dir_all(d);
    }

    /// PLIC-31 (N-B3): a link leads git out of the checked tree (`--git-dir=vendor/archive`), so
    /// the worktree may hold none. A junction stands in for the symbolic link git would write
    /// where `core.symlinks` is on: same reparse class, no privilege needed.
    #[test]
    fn a_link_in_the_worktree_is_found_and_never_followed() {
        let (d, outside) = (tmp(), tmp());
        touch(&d, "src/a.rs", "x");
        touch(&outside, "HEAD", "x");
        let link = d.join("vendor");
        std::fs::create_dir_all(&link).unwrap();
        let link = link.join("archive");
        junction(&link, &outside);
        assert_eq!(find(&d).unwrap().as_deref(), Some("vendor/archive"));
        let e = check(&d.to_string_lossy()).unwrap_err();
        assert_eq!(super::super::reason_of(&e).as_deref(), Some("unsupported"));
        // The link itself, never through it.
        std::fs::remove_dir(&link)
            .or_else(|_| std::fs::remove_file(&link))
            .unwrap();
        assert!(outside.join("HEAD").exists());
        assert_eq!(find(&d).unwrap(), None);
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[test]
    fn a_file_that_points_at_a_git_directory_is_found() {
        let d = tmp();
        touch(&d, "vendor/archive", "gitdir: //host/share/x.git\n");
        // A `.git` file below the root is the commit's, not the worktree's.
        let e = tmp();
        touch(&e, "sub/.git", "gitdir: //host/share/x.git\n");
        assert_eq!(find(&e).unwrap().as_deref(), Some("sub/.git"));
        let _ = std::fs::remove_dir_all(e);
        assert_eq!(find(&d).unwrap().as_deref(), Some("vendor/archive"));
        let e = super::super::reason_of(&check(&d.to_string_lossy()).unwrap_err());
        assert_eq!(e.as_deref(), Some("unsupported"));
        let _ = std::fs::remove_dir_all(d);
    }
}
