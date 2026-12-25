//! PLIC-31 (MI-11, third verification): the tree a mission checks out, and `git archive` — each
//! shown live first, in plain git.
//!
//! * **H2-a** — paths a commit writes apart that NTFS joins into one folder: 8.3 aliases (on a
//!   volume that makes short names; C: does, E: does not) and non-ASCII case (`ÉÉ` / `éé`). The
//!   plan sees `HEAD`, `config`, `objects` and `refs` in different folders; the checkout writes
//!   them into one. Refused by [`super::disk_shape`] on the worktree as written, before any agent
//!   starts (and the case fold at the plan too, [`super::git::repo_shaped_dir`]).
//! * **H2-b** — a file `gitdir: <path>` (a symbolic link included) sends `--git-dir` to a git
//!   directory outside the tree, whose configuration then runs. Refused at the plan
//!   ([`NeutralGit::check_tree`]) and on disk.
//! * **M-d** — `git archive` reads the archived tree's `.gitattributes` whatever
//!   `GIT_ATTR_SOURCE` says, so it runs the person's filter on the paths the repository picks.
//!   Each filter found in any scope is emptied in the session's environment
//!   ([`super::git::filter_overrides`]).
//! * **F-n1** — a local `core.unsetEnvVars` refused at launch.
//!
//! Windows only, like missions (V1). Not opt-in: plain git, no claude.

use super::git::NeutralGit;
use super::session_git_trap_tests::{git_out, witness};
use super::trap_repo_tests::{ok, slash};
use std::path::{Path, PathBuf};

struct Root(PathBuf);
impl Drop for Root {
    fn drop(&mut self) {
        if std::env::var_os("FRANCOIS_KEEP_TRAPS").is_none() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

struct Trap {
    root: Root,
    repo: PathBuf,
    marks: PathBuf,
    bin: PathBuf,
    global: PathBuf,
    /// The person's git, isolated: this global file, no system file, this home.
    base: Vec<(String, String)>,
}

/// A trap root under `parent` (named `fr-plic30-trap-…`, so the shared helpers find its global).
fn trap_in(parent: &Path) -> Trap {
    let root = parent.join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let (repo, marks, bin) = (root.join("repo"), root.join("marks"), root.join("bin"));
    for p in [&repo, &marks, &bin] {
        std::fs::create_dir_all(p).unwrap();
    }
    let global = root.join("gitconfig");
    std::fs::write(&global, "[user]\n\tname = t\n\temail = t@t\n").unwrap();
    let base = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
        ("HOME".to_string(), slash(&root)),
    ];
    ok(&repo, &["init", "-q", "-b", "main"]);
    ok(&repo, &["config", "core.symlinks", "false"]);
    Trap {
        root: Root(root),
        repo,
        marks,
        bin,
        global,
        base,
    }
}

fn fired(marks: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(marks)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// `path` in the index with `content`, never written to the working tree (so names NTFS would
/// join stay apart in the commit).
fn stage(t: &Trap, mode: &str, path: &str, content: &str) {
    let f = t.root.0.join(format!("blob-{}", crate::session::uuid()));
    std::fs::write(&f, content).unwrap();
    let o = git_out(&t.repo, &t.base, &["hash-object", "-w", &slash(&f)]);
    let oid = String::from_utf8_lossy(&o.stdout).trim().to_string();
    assert_eq!(oid.len(), 40, "{}", String::from_utf8_lossy(&o.stderr));
    ok(
        &t.repo,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("{mode},{oid},{path}"),
        ],
    );
}

fn commit(t: &Trap) -> String {
    ok(&t.repo, &["commit", "-q", "-m", "tree"]);
    String::from_utf8_lossy(&git_out(&t.repo, &t.base, &["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}

fn neutral(t: &Trap) -> NeutralGit {
    NeutralGit::open_with_env(&slash(&t.repo), t.base.clone()).unwrap()
}

fn unsupported(r: Result<(), crate::ipc::AppError>, what: &str) {
    let e = r.expect_err(what);
    assert_eq!(
        super::reason_of(&e).as_deref(),
        Some("unsupported"),
        "{what}: {e:?}"
    );
}

/// The repository-shaped parts, spread over `dirs` (HEAD, config, objects, refs).
fn spread(t: &Trap, dirs: [&str; 4]) {
    stage(
        t,
        "100644",
        &format!("{}/HEAD", dirs[0]),
        "ref: refs/heads/main\n",
    );
    stage(
        t,
        "100644",
        &format!("{}/config", dirs[1]),
        "[core]\n\tbare = false\n",
    );
    stage(t, "100644", &format!("{}/objects/x", dirs[2]), "x\n");
    stage(t, "100644", &format!("{}/refs/x", dirs[3]), "x\n");
}

/// The names of `dir`'s entries.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[test]
fn eight_dot_three_aliases_that_join_into_a_git_directory_are_refused_on_disk() {
    if !cfg!(windows) {
        return;
    }
    // A volume that makes 8.3 names: C: does (the system drive), E: does not.
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        eprintln!("skipped: no LOCALAPPDATA, so no folder on the system drive");
        return;
    };
    let parent = PathBuf::from(local).join("Temp");
    let t = trap_in(&parent);
    let probe = t.root.0.join("probe").join("aparentdir");
    std::fs::create_dir_all(&probe).unwrap();
    if !t.root.0.join("probe").join("aparen~1").exists() {
        eprintln!(
            "skipped: {} makes no 8.3 names, so this arm cannot run here",
            parent.display()
        );
        return;
    }
    spread(
        &t,
        [
            "aparentdir/longdirname",
            "aparentdir/longdi~1",
            "aparen~1/longdirname",
            "aparen~1/longdirname",
        ],
    );
    let head = commit(&t);
    let g = neutral(&t);
    // The plan reads four paths, none of them a git directory on its own.
    g.check_tree(&head).expect("the plan alone cannot see it");
    let dest = t.root.0.join("wt");
    g.add_worktree("mission/T-1", &slash(&dest), &head).unwrap();
    // Written, they are one folder: the trap has teeth.
    assert_eq!(
        names(&dest.join("aparentdir").join("longdirname")),
        ["HEAD", "config", "objects", "refs"]
    );
    unsupported(
        super::disk_shape::check(&slash(&dest)),
        "the 8.3 aliases on disk",
    );
    g.remove_worktree("mission/T-1", &slash(&dest));
}

#[test]
fn non_ascii_case_that_joins_into_a_git_directory_is_refused_at_the_plan_and_on_disk() {
    if !cfg!(windows) {
        return;
    }
    let t = trap_in(&std::env::temp_dir());
    spread(&t, ["ÉÉ", "Éé", "éé", "éé"]);
    let head = commit(&t);
    let g = neutral(&t);
    unsupported(g.check_tree(&head), "Unicode case at the plan");
    let dest = t.root.0.join("wt");
    g.add_worktree("mission/T-2", &slash(&dest), &head).unwrap();
    let folders = names(&dest);
    let folders: Vec<&String> = folders
        .iter()
        .filter(|n| n.ends_with('É') || n.ends_with('é'))
        .collect();
    if folders.len() != 1 {
        eprintln!("skipped (disk half): this volume keeps {folders:?} apart");
    } else {
        assert_eq!(
            names(&dest.join(folders[0])),
            ["HEAD", "config", "objects", "refs"]
        );
        unsupported(
            super::disk_shape::check(&slash(&dest)),
            "Unicode case on disk",
        );
    }
    g.remove_worktree("mission/T-2", &slash(&dest));
}

/// A bare repository outside the tree, with history and a `diff.default.textconv`.
fn outside_repo(t: &Trap, textconv: &str) -> PathBuf {
    let seed = t.root.0.join("seed");
    ok(&t.root.0, &["init", "-q", "-b", "main", &slash(&seed)]);
    std::fs::write(seed.join("e.txt"), "one\n").unwrap();
    ok(&seed, &["add", "-A"]);
    ok(&seed, &["commit", "-q", "-m", "one"]);
    std::fs::write(seed.join("e.txt"), "two\n").unwrap();
    ok(&seed, &["commit", "-q", "-am", "two"]);
    let outside = t.root.0.join("outside.git");
    ok(
        &t.root.0,
        &["clone", "-q", "--bare", &slash(&seed), &slash(&outside)],
    );
    ok(&outside, &["config", "diff.default.textconv", textconv]);
    outside
}

#[test]
fn a_gitfile_pointing_outside_the_tree_is_refused_at_the_plan_and_on_disk() {
    if !cfg!(windows) {
        return;
    }
    let t = trap_in(&std::env::temp_dir());
    let w = witness(&t.bin, &t.marks, "outside-textconv");
    let outside = outside_repo(&t, &w);
    let pointer = format!("gitdir: {}\n", slash(&outside));
    // Live under the session's environment: what the plan must refuse.
    std::fs::create_dir_all(t.repo.join("vendor")).unwrap();
    std::fs::write(t.repo.join("vendor/archive"), &pointer).unwrap();
    let env = super::env::apply(t.base.clone());
    let _ = git_out(
        &t.repo,
        &env,
        &["--git-dir=vendor/archive", "log", "-p", "-1"],
    );
    assert_eq!(fired(&t.marks), ["outside-textconv"], "--git-dir=<gitfile>");

    // A regular file …
    ok(&t.repo, &["add", "vendor/archive"]);
    let head = commit(&t);
    let g = neutral(&t);
    unsupported(g.check_tree(&head), "a gitfile");
    ok(&t.repo, &["rm", "-q", "--cached", "vendor/archive"]);
    std::fs::remove_file(t.repo.join("vendor/archive")).unwrap();
    // … a symbolic link (git grep does not search links) …
    stage(&t, "120000", "vendor/link", &pointer);
    let head = commit(&t);
    unsupported(
        g.check_tree(&head),
        "a link whose target reads as a gitfile",
    );
    // … and on disk: `core.symlinks=false` writes the link as a file holding its target.
    let dest = t.root.0.join("wt");
    g.add_worktree("mission/T-3", &slash(&dest), &head).unwrap();
    unsupported(super::disk_shape::check(&slash(&dest)), "the link on disk");
    g.remove_worktree("mission/T-3", &slash(&dest));
    // An ordinary mention of `gitdir:` inside a file is not refused.
    ok(&t.repo, &["rm", "-q", "--cached", "vendor/link"]);
    std::fs::write(
        t.repo.join("notes.md"),
        "# Notes\ngitdir: is git's pointer file\n",
    )
    .unwrap();
    ok(&t.repo, &["add", "notes.md"]);
    let head = commit(&t);
    g.check_tree(&head).expect("a mention is not a gitfile");
}

#[test]
fn git_archive_runs_none_of_the_persons_filters_the_tree_selects() {
    if !cfg!(windows) {
        return;
    }
    let t = trap_in(&std::env::temp_dir());
    let smudge = witness(&t.bin, &t.marks, "filter-smudge");
    let clean = witness(&t.bin, &t.marks, "filter-clean");
    let process = witness(&t.bin, &t.marks, "filter-process");
    // The person's own filter (global scope); the repository only chooses where it applies.
    let mut g = std::fs::read_to_string(&t.global).unwrap();
    g.push_str(&format!(
        "[filter \"p\"]\n\tsmudge = {smudge}\n\tclean = {clean}\n[filter \"q\"]\n\tprocess = {process}\n"
    ));
    std::fs::write(&t.global, g).unwrap();
    std::fs::write(
        t.repo.join(".gitattributes"),
        "*.txt filter=p\n*.dat filter=q\n",
    )
    .unwrap();
    std::fs::write(t.repo.join("a.txt"), "a\n").unwrap();
    std::fs::write(t.repo.join("b.dat"), "b\n").unwrap();
    ok(&t.repo, &["add", ".gitattributes", "a.txt", "b.dat"]);
    let head = commit(&t);
    for m in names(&t.marks) {
        std::fs::remove_file(t.marks.join(m)).unwrap();
    }
    let ng = neutral(&t);
    let filters = ng.filters().unwrap();
    assert!(
        filters.iter().any(|f| f == "p") && filters.iter().any(|f| f == "q"),
        "{filters:?}"
    );
    let out = t.root.0.join("out");

    // Control: the session's environment as it was (`lfs` only) runs the smudge, and the
    // long-running `process` filter (the witness speaks no protocol: archive may fail there).
    let before = super::env::apply(t.base.clone());
    let _ = git_out(&t.repo, &before, &["archive", "-o", &slash(&out), &head]);
    assert_eq!(
        fired(&t.marks),
        ["filter-process", "filter-smudge"],
        "archive without the overrides"
    );
    for m in names(&t.marks) {
        std::fs::remove_file(t.marks.join(m)).unwrap();
    }

    // With every filter found neutralised: nothing runs, tar and zip alike, and archive works.
    let env = super::env::apply_with(t.base.clone(), &filters);
    for format in ["tar", "zip"] {
        let o = git_out(
            &t.repo,
            &env,
            &[
                "archive",
                &format!("--format={format}"),
                "-o",
                &slash(&out),
                &head,
            ],
        );
        assert!(
            o.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(std::fs::metadata(&out).unwrap().len() > 0);
    }
    let _ = git_out(&t.repo, &env, &["status", "--porcelain"]);
    assert!(fired(&t.marks).is_empty(), "ran: {:?}", fired(&t.marks));
    // Through the worktree registry too, as every spawn of the session gets it.
    let found = super::git::filters_in_with(&slash(&t.repo), &t.base);
    assert_eq!(found.as_deref(), Some(filters.as_slice()));
    super::worktrees::register_with(&slash(&t.repo), found);
    let spawn = super::env::for_worktree(&slash(&t.repo), super::env::apply(t.base.clone()));
    let o = git_out(&t.repo, &spawn, &["archive", "-o", &slash(&out), &head]);
    assert!(o.status.success());
    assert!(
        fired(&t.marks).is_empty(),
        "spawn env ran: {:?}",
        fired(&t.marks)
    );
}

#[test]
fn a_local_unset_env_vars_is_refused_at_launch() {
    if !cfg!(windows) {
        return;
    }
    let t = trap_in(&std::env::temp_dir());
    std::fs::write(t.repo.join("a.txt"), "a\n").unwrap();
    ok(&t.repo, &["add", "a.txt"]);
    commit(&t);
    neutral(&t)
        .check_session_config()
        .expect("an ordinary repository");
    ok(
        &t.repo,
        &["config", "core.unsetEnvVars", "GIT_CONFIG_COUNT"],
    );
    unsupported(neutral(&t).check_session_config(), "core.unsetEnvVars");
}

/// The on-disk check sits between the worktree's creation and anything that runs in it, and a
/// failure removes the worktree and its branch (`launch::start`).
#[test]
fn the_launch_checks_the_tree_on_disk_before_the_session_exists() {
    let src = include_str!("launch.rs");
    let start = &src[src.find("pub(crate) fn start(").unwrap()..];
    let add = start.find("git.add_worktree(").unwrap();
    let disk = start.find("super::disk_shape::check(&p.worktree)").unwrap();
    let create = start.find("create_session_impl(").unwrap();
    assert!(
        add < disk && disk < create,
        "add_worktree, then the disk check, then the session"
    );
    let after = &start[disk..create];
    assert!(after.contains("git.remove_worktree(&p.branch, &p.worktree)"));
    assert!(after.contains("return Err(e)"));
}
