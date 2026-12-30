//! MI-6's git trap, ported: a repository with hooks (in `.git/hooks` and behind a husky-style
//! `core.hooksPath`), a filter driver, an LFS driver and `submodule.recurse` armed. The control
//! arm (plain `git worktree add`, what a session worktree does today) proves the traps fire; the
//! neutralised arm proves none does. Isolated from the machine's git config.

use super::*;
use std::path::Path;

struct Trap {
    root: PathBuf,
    repo: PathBuf,
    marks: PathBuf,
    env: Vec<(String, String)>,
}

impl Drop for Trap {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn git(env: &[(String, String)], cwd: &Path, args: &[&str]) -> std::process::Output {
    crate::process_util::spawn("git")
        .args(args)
        .current_dir(cwd)
        .envs(env.to_vec())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn ok(env: &[(String, String)], cwd: &Path, args: &[&str]) {
    let o = git(env, cwd, args);
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

fn witness(marks: &Path, name: &str) -> String {
    format!("echo {name} >> '{}/{name}'", slash(marks))
}

fn write_hook(dir: &Path, name: &str, marks: &Path, tag: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{}\n", witness(marks, tag))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn trap() -> Trap {
    let root = std::env::temp_dir().join(format!("fr-git-trap-{}", crate::session::uuid()));
    let repo = root.join("repo");
    let marks = root.join("marks");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&marks).unwrap();
    let global = root.join("gitconfig");
    std::fs::write(&global, "").unwrap();
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
        ("GIT_AUTHOR_NAME".to_string(), "t".to_string()),
        ("GIT_AUTHOR_EMAIL".to_string(), "t@t".to_string()),
        ("GIT_COMMITTER_NAME".to_string(), "t".to_string()),
        ("GIT_COMMITTER_EMAIL".to_string(), "t@t".to_string()),
    ];
    ok(&env, &repo, &["init", "-q", "-b", "main"]);
    std::fs::write(
        repo.join(".gitattributes"),
        "*.trap filter=trapf\n*.bin filter=lfs diff=lfs merge=lfs -text\n",
    )
    .unwrap();
    std::fs::write(repo.join("a.trap"), "content behind a filter\n").unwrap();
    std::fs::write(
        repo.join("big.bin"),
        "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 12\n",
    )
    .unwrap();
    ok(&env, &repo, &["add", "-A"]);
    ok(&env, &repo, &["commit", "-q", "-m", "trap"]);
    // Armed after the commit, so building the trap fires nothing.
    for (dir, tag) in [
        (repo.join(".git/hooks"), "git"),
        (repo.join(".husky"), "husky"),
    ] {
        for hook in [
            "post-checkout",
            "reference-transaction",
            "post-index-change",
        ] {
            write_hook(&dir, hook, &marks, &format!("{tag}-{hook}"));
        }
    }
    let smudge = format!(
        "sh -c \"{}; cat\"",
        witness(&marks, "filter-smudge").replace('"', "\\\"")
    );
    let lfs = format!(
        "sh -c \"{}; cat\"",
        witness(&marks, "lfs-smudge").replace('"', "\\\"")
    );
    ok(&env, &repo, &["config", "filter.trapf.smudge", &smudge]);
    ok(&env, &repo, &["config", "filter.trapf.clean", "cat"]);
    ok(&env, &repo, &["config", "filter.lfs.smudge", &lfs]);
    ok(&env, &repo, &["config", "filter.lfs.clean", "cat"]);
    ok(&env, &repo, &["config", "submodule.recurse", "true"]);
    // An fsmonitor hook: git runs it to learn what changed (status, add, checkout).
    let fsmonitor = root.join("fsmonitor.sh");
    std::fs::write(
        &fsmonitor,
        format!("#!/bin/sh\n{}\n", witness(&marks, "fsmonitor")),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fsmonitor, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    ok(
        &env,
        &repo,
        &["config", "core.fsmonitor", &slash(&fsmonitor)],
    );
    Trap {
        root,
        repo,
        marks,
        env,
    }
}

fn marks(t: &Trap) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(&t.marks)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

fn clear_marks(t: &Trap) {
    let _ = std::fs::remove_dir_all(&t.marks);
    std::fs::create_dir_all(&t.marks).unwrap();
}

#[test]
fn the_neutralised_sequence_runs_nothing_the_repository_armed() {
    let t = trap();
    let repo = slash(&t.repo);

    // Control: the plain sequence fires the repository's own code.
    let control = slash(&t.root.join("wt-control"));
    ok(&t.env, &t.repo, &["config", "core.hooksPath", ".husky"]);
    ok(
        &t.env,
        &t.repo,
        &["worktree", "add", "-b", "control", &control, "HEAD"],
    );
    let fired = marks(&t);
    assert!(
        fired.iter().any(|m| m.starts_with("husky-post-checkout")),
        "{fired:?}"
    );
    assert!(fired.iter().any(|m| m == "filter-smudge"), "{fired:?}");
    assert!(fired.iter().any(|m| m == "lfs-smudge"), "{fired:?}");
    clear_marks(&t);

    // Neutralised: same repository, same traps.
    let g = NeutralGit::open_with_env(&repo, t.env.clone()).unwrap();
    let head = g.head().unwrap();
    assert_eq!(head.len(), 40);
    assert!(!g.branch_exists("mission/DEMO-137").unwrap());
    let wt = t.root.join("wt-mission");
    g.add_worktree("mission/DEMO-137", &slash(&wt), &head)
        .unwrap();
    assert_eq!(
        marks(&t),
        Vec::<String>::new(),
        "no hook, filter or LFS driver ran"
    );
    assert_eq!(
        std::fs::read_to_string(wt.join("a.trap")).unwrap(),
        "content behind a filter\n",
        "the filtered file is checked out verbatim"
    );
    assert!(std::fs::read_to_string(wt.join("big.bin"))
        .unwrap()
        .starts_with("version https://git-lfs"));

    // A second mission on the same ticket: refused before anything runs.
    assert!(g.branch_exists("mission/DEMO-137").unwrap());
    let e = g
        .add_worktree("mission/DEMO-137", &slash(&t.root.join("wt-2")), &head)
        .unwrap_err();
    assert_eq!(
        crate::session::remote_origin::reason_of(&e).as_deref(),
        Some("branchExists")
    );
    assert!(!t.root.join("wt-2").exists());
    assert_eq!(marks(&t), Vec::<String>::new());
}

#[test]
fn a_failed_add_leaves_no_branch_behind() {
    let t = trap();
    let g = NeutralGit::open_with_env(&slash(&t.repo), t.env.clone()).unwrap();
    // A commit that does not exist: the add fails, the branch must not survive it.
    let e = g
        .add_worktree(
            "mission/DEMO-1",
            &slash(&t.root.join("wt")),
            "0123456789012345678901234567890123456789",
        )
        .unwrap_err();
    assert_eq!(
        crate::session::remote_origin::reason_of(&e).as_deref(),
        Some("git")
    );
    assert!(!g.branch_exists("mission/DEMO-1").unwrap());
}

#[test]
fn option_shaped_arguments_are_refused() {
    let t = trap();
    let g = NeutralGit::open_with_env(&slash(&t.repo), t.env.clone()).unwrap();
    assert!(g
        .add_worktree("mission/X-1", "/tmp/x", "--upload-pack=evil")
        .is_err());
    assert!(g.add_worktree("-b", "/tmp/x", "HEAD").is_err());
}

#[test]
fn the_cards_commit_line_is_read_without_running_the_repository() {
    let t = trap();
    let g = NeutralGit::open_with_env(&slash(&t.repo), t.env.clone()).unwrap();
    let head = g.head().unwrap();
    let (author, date, subject) = g.commit_summary(&head).unwrap();
    assert_eq!(author, "t");
    assert_eq!(subject, "trap");
    assert!(date.len() >= 19 && date.contains('T'), "{date}");
    assert_eq!(marks(&t), Vec::<String>::new(), "nothing ran");
    assert!(g.commit_summary("--output=x").is_err());
    let e = g
        .commit_summary("0123456789012345678901234567890123456789")
        .unwrap_err();
    assert_eq!(
        crate::session::remote_origin::reason_of(&e).as_deref(),
        Some("head")
    );
}
