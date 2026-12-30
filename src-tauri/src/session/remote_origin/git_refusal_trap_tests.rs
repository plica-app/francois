//! PLIC-31 (MI-11, second verification): what `git-session-v1` cannot disarm through the
//! environment, refused at launch instead — each shown live first, in plain git.
//!
//! * **H2** — a git directory committed in the tree, opened explicitly (`--git-dir`, `GIT_DIR`,
//!   `GIT_COMMON_DIR`, or a `commondir` file): `safe.bareRepository=explicit` only stops
//!   discovery, and the refusals read the main repository's configuration only. Refused when the
//!   commit's tree holds one ([`NeutralGit::check_tree`]).
//! * **M-a** — `merge.default=text` on the command scope made a repository driver named `text`
//!   live (`merge.text.driver`, `merge.text.recursive`): dropped, and every local
//!   `merge.<driver>.*` plus `merge.default` refused.
//! * **F-1** — an `include.path` into a working tree is re-read on every git call, so a pull
//!   during the session could bring a key the launch never saw: refused.
//! * **F-2** — `hook.<name>.*` (config-defined hooks, honoured by a git newer than the one
//!   `git-v1` was proven with): refused now.
//!
//! Windows only, like missions (V1). Not opt-in: plain git, no claude.

use super::git::{self, NeutralGit};
use super::session_git_trap_tests::{git_out, refused_case, witness};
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

/// A trap root (`fr-plic30-trap-…`, so the shared helpers find its isolated global config).
fn root() -> (Root, PathBuf, PathBuf, PathBuf, Vec<(String, String)>) {
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let (repo, marks, bin) = (root.join("repo"), root.join("marks"), root.join("bin"));
    for p in [&repo, &marks, &bin] {
        std::fs::create_dir_all(p).unwrap();
    }
    let global = root.join("gitconfig");
    std::fs::write(&global, "[user]\n\tname = t\n\temail = t@t\n").unwrap();
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
        ("HOME".to_string(), slash(&root)),
    ];
    ok(&repo, &["init", "-q", "-b", "main"]);
    (Root(root), repo, marks, bin, env)
}

fn fired(marks: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(marks)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

fn clear(marks: &Path) {
    for e in std::fs::read_dir(marks).unwrap() {
        let _ = std::fs::remove_file(e.unwrap().path());
    }
}

fn session_env(base: &[(String, String)]) -> Vec<(String, String)> {
    super::env::apply(base.to_vec())
}

fn assert_unsupported(r: Result<(), crate::ipc::AppError>, what: &str) {
    let e = r.expect_err(what);
    assert_eq!(
        super::reason_of(&e).as_deref(),
        Some("unsupported"),
        "{what}: {e:?}"
    );
}

// --- F-2, M-a: the refused keys -------------------------------------------------------------

#[test]
fn config_defined_hooks_and_every_merge_driver_key_are_refused_at_launch() {
    if !cfg!(windows) {
        return;
    }
    // F-2: git 2.51.2 does not honour them yet (no teeth in the control), a newer git would.
    refused_case("hook.wt.command", |w| w.into(), &["status"], false);
    refused_case("hook.wt.event", |_| "pre-commit".into(), &["status"], false);
    // M-a: any driver of the repository's, whatever its name, and the default it would pick.
    refused_case("merge.default", |_| "wt".into(), &["status"], false);
    refused_case("merge.text.recursive", |_| "wt".into(), &["status"], false);
    refused_case("merge.wt.driver", |w| w.into(), &["status"], false);
    refused_case("merge.wt.name", |_| "x".into(), &["status"], false);
}

/// A criss-cross history on `f` (two merge bases, so a merge builds a virtual ancestor), with
/// the drivers planted after it was made. Returns the two tips.
fn criss_cross(repo: &Path) -> (String, String) {
    let commit = |m: &str| ok(repo, &["commit", "-q", "-am", m]);
    std::fs::write(repo.join("f"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n").unwrap();
    ok(repo, &["add", "-A"]);
    ok(repo, &["commit", "-q", "-m", "base"]);
    ok(repo, &["branch", "b"]);
    std::fs::write(repo.join("f"), "1a\n2\n3\n4\n5\n6\n7\n8\n9\n").unwrap();
    commit("a1");
    ok(repo, &["checkout", "-q", "b"]);
    std::fs::write(repo.join("f"), "1\n2\n3\n4\n5\n6\n7\n8\n9b\n").unwrap();
    commit("b1");
    ok(repo, &["branch", "b1"]);
    ok(repo, &["merge", "-q", "--no-edit", "main"]);
    ok(repo, &["checkout", "-q", "main"]);
    ok(repo, &["merge", "-q", "--no-edit", "b1"]);
    std::fs::write(repo.join("f"), "1a\n2\n3x\n4\n5\n6\n7\n8\n9b\n").unwrap();
    commit("a2");
    ok(repo, &["checkout", "-q", "b"]);
    std::fs::write(repo.join("f"), "1a\n2\n3\n4\n5\n6\n7y\n8\n9b\n").unwrap();
    commit("b2");
    ok(repo, &["checkout", "-q", "main"]);
    let rev = |r: &str| {
        String::from_utf8_lossy(&git_out(repo, &[], &["rev-parse", r]).stdout)
            .trim()
            .to_string()
    };
    (rev("main"), rev("b"))
}

#[test]
fn a_merge_runs_no_driver_of_the_repository_s_under_the_session_env() {
    if !cfg!(windows) {
        return;
    }
    let (_root, repo, marks, bin, base) = root();
    let (a, b) = criss_cross(&repo);
    let bases = git_out(&repo, &base, &["merge-base", "--all", &a, &b]);
    assert_eq!(
        String::from_utf8_lossy(&bases.stdout).lines().count(),
        2,
        "a criss-cross history"
    );
    ok(
        &repo,
        &[
            "config",
            "merge.text.driver",
            &witness(&bin, &marks, "text-driver"),
        ],
    );
    ok(&repo, &["config", "merge.text.recursive", "wrec"]);
    ok(
        &repo,
        &[
            "config",
            "merge.wrec.driver",
            &witness(&bin, &marks, "recursive-driver"),
        ],
    );
    let merge = ["merge-tree", "--write-tree", a.as_str(), b.as_str()];

    // Control: `merge.default=text` (the profile before this fix) makes both drivers live.
    let mut old = vec!["-c", "merge.default=text"];
    old.extend(merge);
    let _ = git_out(&repo, &session_env(&base), &old);
    assert_eq!(fired(&marks), ["recursive-driver", "text-driver"]);
    clear(&marks);

    // The session's environment as it is: git's own text merge, nothing of the repository's.
    let o = git_out(&repo, &session_env(&base), &merge);
    assert_eq!(fired(&marks), Vec::<String>::new(), "{o:?}");
    assert!(o.status.success(), "{o:?}");
    // And the launch refuses the repository anyway.
    assert_unsupported(
        NeutralGit::open_with_env(&slash(&repo), base).and_then(|g| g.check_session_config()),
        "merge drivers",
    );
}

// --- H2: a git directory committed in the tree --------------------------------------------------

/// `inner.git`, a bare repository with history and a `diff.default.textconv`, written into
/// `repo` as plain files (what a commit delivers). `shape` trims it to a variant.
fn plant_git_dir(root: &Path, repo: &Path, textconv: &str) -> PathBuf {
    let seed = root.join("seed");
    ok(root, &["init", "-q", "-b", "main", &slash(&seed)]);
    std::fs::write(seed.join("e.txt"), "one\n").unwrap();
    ok(&seed, &["add", "-A"]);
    ok(&seed, &["commit", "-q", "-m", "one"]);
    std::fs::write(seed.join("e.txt"), "two\n").unwrap();
    ok(&seed, &["commit", "-q", "-am", "two"]);
    let inner = repo.join("inner.git");
    ok(
        root,
        &["clone", "-q", "--bare", &slash(&seed), &slash(&inner)],
    );
    ok(&inner, &["config", "diff.default.textconv", textconv]);
    for hook in std::fs::read_dir(inner.join("hooks")).unwrap() {
        std::fs::remove_file(hook.unwrap().path()).unwrap();
    }
    for dir in ["refs/heads", "refs/tags", "objects/info", "objects/pack"] {
        let p = inner.join(dir);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(".keep"), "").unwrap();
    }
    inner
}

fn commit_all(repo: &Path) -> String {
    ok(repo, &["add", "-A"]);
    ok(repo, &["commit", "-q", "-m", "tree"]);
    String::from_utf8_lossy(&git_out(repo, &[], &["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}

#[test]
fn a_git_directory_committed_in_the_tree_runs_its_config_when_opened_explicitly_so_it_is_refused() {
    if !cfg!(windows) {
        return;
    }
    let (root, repo, marks, bin, base) = root();
    let w = witness(&bin, &marks, "inner-textconv");
    plant_git_dir(&root.0, &repo, &w);
    let head = commit_all(&repo);
    let env = session_env(&base);

    // Live under the session's environment: the hole the environment cannot close.
    let _ = git_out(&repo, &env, &["--git-dir=inner.git", "log", "-p", "-1"]);
    assert_eq!(fired(&marks), ["inner-textconv"], "--git-dir");
    clear(&marks);
    let mut with_dir = env.clone();
    with_dir.push(("GIT_DIR".into(), "inner.git".into()));
    let _ = git_out(&repo, &with_dir, &["log", "-p", "-1"]);
    assert_eq!(fired(&marks), ["inner-textconv"], "GIT_DIR");
    clear(&marks);

    let g = NeutralGit::open_with_env(&slash(&repo), base).unwrap();
    assert_unsupported(g.check_tree(&head), "a bare repository in the tree");
}

#[test]
fn a_split_git_directory_is_refused_too() {
    if !cfg!(windows) {
        return;
    }
    // (a) `d1` holds only HEAD and a `commondir` naming `d2`, which has no HEAD: `--git-dir=d1`
    //     reads `d2/config`.
    let (root, repo, marks, bin, base) = root();
    let w = witness(&bin, &marks, "split-textconv");
    let inner = plant_git_dir(&root.0, &repo, &w);
    let d2 = repo.join("d2");
    std::fs::rename(&inner, &d2).unwrap();
    std::fs::rename(d2.join("HEAD"), repo.join("HEAD.moved")).unwrap();
    let d1 = repo.join("d1");
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::rename(repo.join("HEAD.moved"), d1.join("HEAD")).unwrap();
    std::fs::write(d1.join("commondir"), "../d2\n").unwrap();
    let head = commit_all(&repo);
    let env = session_env(&base);
    let _ = git_out(&repo, &env, &["--git-dir=d1", "log", "-p", "-1"]);
    assert_eq!(fired(&marks), ["split-textconv"], "commondir");
    clear(&marks);
    // (b) no `commondir` file: `GIT_COMMON_DIR` names `d2` (its config, objects/, refs/).
    let mut with_common = env.clone();
    with_common.push(("GIT_DIR".into(), "d1".into()));
    with_common.push(("GIT_COMMON_DIR".into(), "d2".into()));
    let _ = git_out(&repo, &with_common, &["log", "-p", "-1"]);
    assert_eq!(fired(&marks), ["split-textconv"], "GIT_COMMON_DIR");

    let g = NeutralGit::open_with_env(&slash(&repo), base.clone()).unwrap();
    assert_unsupported(g.check_tree(&head), "a split git directory");
    // `d2` alone (no HEAD anywhere) is refused on its own.
    std::fs::remove_dir_all(&d1).unwrap();
    let head = commit_all(&repo);
    assert_unsupported(g.check_tree(&head), "a headless common dir");
}

#[test]
fn a_config_that_says_bare_is_refused_and_an_ordinary_tree_is_not() {
    if !cfg!(windows) {
        return;
    }
    let (_root, repo, _marks, _bin, base) = root();
    std::fs::create_dir_all(repo.join("src/objects")).unwrap();
    std::fs::write(repo.join("src/objects/model.rs"), "x\n").unwrap();
    std::fs::write(repo.join("config"), "[app]\n\tbare = false\n").unwrap();
    std::fs::write(repo.join("HEAD.md"), "notes\n").unwrap();
    // Not git's syntax (ssh, YAML): git cannot read it as a configuration either (exit 1).
    std::fs::create_dir_all(repo.join("ssh")).unwrap();
    std::fs::write(repo.join("ssh/config"), "Host foo\n  HostName bar\n").unwrap();
    std::fs::create_dir_all(repo.join("app")).unwrap();
    std::fs::write(repo.join("app/config"), "a: 1\nb:\n  - c\n").unwrap();
    let head = commit_all(&repo);
    let g = NeutralGit::open_with_env(&slash(&repo), base).unwrap();
    g.check_tree(&head).expect("an ordinary tree");

    std::fs::create_dir_all(repo.join("vendor/x")).unwrap();
    std::fs::write(repo.join("vendor/x/CONFIG"), "[core]\n\tBare = true\n").unwrap();
    let head = commit_all(&repo);
    assert_unsupported(g.check_tree(&head), "config with bare = true");
}

#[test]
fn the_repo_shape_rules() {
    let shaped = |paths: &[&str]| {
        let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        git::repo_shaped_dir(&paths, |_| false)
    };
    assert_eq!(shaped(&["a.txt", "src/main.rs"]), None);
    assert_eq!(
        shaped(&["x/HEAD", "x/objects/info/.keep"]).as_deref(),
        Some("x")
    );
    assert_eq!(
        shaped(&["x/HEAD", "x/refs/heads/.keep"]).as_deref(),
        Some("x")
    );
    assert_eq!(shaped(&["x/head", "x/Config"]).as_deref(), Some("x"));
    assert_eq!(shaped(&["x/HEAD", "x/commondir"]).as_deref(), Some("x"));
    assert_eq!(
        shaped(&["x/HEAD", "x/config.worktree"]).as_deref(),
        Some("x")
    );
    assert_eq!(
        shaped(&["y/z/config", "y/z/refs/a"]).as_deref(),
        Some("y/z")
    );
    assert_eq!(shaped(&["HEAD", "objects/a"]).as_deref(), Some(""));
    // `objects` / `refs` committed as a gitlink or a symlink: a leaf in `ls-tree -r`, a folder
    // once checked out (Hameau's probe, git 2.51.2).
    assert_eq!(shaped(&["x/HEAD", "x/objects"]).as_deref(), Some("x"));
    assert_eq!(shaped(&["y/config", "y/refs"]).as_deref(), Some("y"));
    // A file named like a git directory's part, alone or not beside the others: kept.
    assert_eq!(shaped(&["x/HEAD", "y/objects/a", "z/refs/b"]), None);
    assert_eq!(shaped(&["x/objects/a", "x/refs/b"]), None);
    assert_eq!(shaped(&["x/HEAD/y", "x/objects/a"]), None);
    let bare = |paths: &[&str]| {
        let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        git::repo_shaped_dir(&paths, |p| p == "v/config")
    };
    assert_eq!(bare(&["v/config"]).as_deref(), Some("v"));
}

#[test]
fn the_shared_trap_repository_with_its_bare_evil_is_refused_by_the_tree_check() {
    if !cfg!(windows) {
        return;
    }
    let t = super::session_git_trap_tests::build("ESP-47");
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&t.global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    let g = NeutralGit::open_with_env(&slash(&t.repo), env).unwrap();
    let head = g.head().unwrap();
    assert_unsupported(g.check_tree(&head), "evil/");
}

// --- F-1: an include into a working tree -------------------------------------------------------

#[test]
fn an_include_into_a_working_tree_is_refused_and_one_elsewhere_is_not() {
    if !cfg!(windows) {
        return;
    }
    let (root, repo, _marks, _bin, base) = root();
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    commit_all(&repo);
    let check = || {
        NeutralGit::open_with_env(&slash(&repo), base.clone())
            .and_then(|g| g.check_session_config())
    };
    let set = |k: &str, v: &str| ok(&repo, &["config", k, v]);
    let unset = |k: &str| ok(&repo, &["config", "--unset-all", k]);

    // The person's own file, outside every working tree: kept (it is read like the rest).
    std::fs::write(root.0.join("mine.gitconfig"), "[color]\n\tui = auto\n").unwrap();
    set("include.path", &slash(&root.0.join("mine.gitconfig")));
    check().expect("an include outside the tree");
    set("include.path", "~/mine.gitconfig");
    check().expect("~/ is the person's home");
    unset("include.path");
    // Inside the repository's git dir: not a working tree.
    std::fs::write(repo.join(".git/extra.gitconfig"), "").unwrap();
    set("include.path", "extra.gitconfig");
    check().expect("a file of the git dir");
    unset("include.path");

    // Into the checkout: a committed file, or one a pull could create later.
    set("include.path", "../shared.gitconfig");
    assert_unsupported(check(), "an include of a file that does not exist yet");
    std::fs::write(repo.join("shared.gitconfig"), "").unwrap();
    assert_unsupported(check(), "an include of a tracked file");
    unset("include.path");
    set(
        "include.path",
        &slash(&repo.join("sub/../shared.gitconfig")),
    );
    assert_unsupported(check(), "an absolute include into the checkout");
    unset("include.path");
    set("includeIf.gitdir:**.path", "../shared.gitconfig");
    assert_unsupported(check(), "a conditional include into the checkout");
    unset("includeIf.gitdir:**.path");

    // Into another working tree of the same repository.
    let other = root.0.join("other-wt");
    ok(&repo, &["worktree", "add", "-q", "-b", "o", &slash(&other)]);
    set("include.path", &slash(&other.join("x.gitconfig")));
    assert_unsupported(check(), "an include into a linked worktree");
    unset("include.path");
    check().expect("nothing left");
}
