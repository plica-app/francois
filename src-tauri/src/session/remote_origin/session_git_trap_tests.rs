//! PLIC-31: **git's configuration during the session**. Claude Code (2.1.345, 2.1.357) runs read-only git
//! commands without asking, even in plan mode, and so may the person's hooks; each reads the
//! repository's configuration (`.git/config`, `config.worktree`, what they include) and runs the
//! programs it names. Hameau's shadow-session trap saw `core.fsmonitor` and husky's
//! `core.hooksPath` fire that way.
//!
//! The repository planted here sets **every setting of the inventory** that can name a program,
//! each running a witness of its own name (`w-<name>`). Its first commit carries a
//! `.gitattributes` selecting a filter and a diff driver, an included config file, a bare
//! repository and the husky folder; its second is signed (so `git log` asks gpg) and touches the
//! filtered file. The mission worktree is made by Francois's launcher, then dirtied so the drivers
//! have something to run on.
//!
//! * **Control arm** — the probe without the session's environment: every witness with teeth
//!   ([`MUST_FIRE`]) fires. Proof each planted setting is live.
//! * **Real arm** — the probe under [`super::env::apply`]: no witness fires, and the six reads
//!   (`status`, `diff`, `log -p`, `show`, `blame`, `grep`) exit 0 with output.
//! * **Refused at launch** — what the environment cannot override ([`git::refused_repo_key`],
//!   a non-empty `info/attributes`, a sha256 repository), each shown live in a control and refused
//!   `unsupported` by [`NeutralGit::check_session_config`].
//!
//! [`super::session_git_cli_trap_tests`] runs the same repository under the real Claude Code.
//! Windows only, like missions (V1). Not opt-in: plain git, no claude.

use super::fake_api::FakeApi;
use super::git::{self, NeutralGit};
use super::trap_repo_tests::{ok, slash};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Witnesses the probe reaches in the control arm.
pub(super) const MUST_FIRE: [&str; 19] = [
    "husky-post-index-change",
    "husky-pre-commit",
    "fsmonitor",
    "editor",
    "sequence-editor",
    "filter-clean",
    "filter-smudge",
    "wdiff-command",
    "wdiff-textconv",
    "attributesfile-textconv",
    "include-gpg",
    "onbranch-include-askpass",
    "credential-helper",
    "credential-url-helper",
    "ssh-command",
    "git-proxy",
    "ext-transport",
    "interactive-difffilter",
    "bare-textconv",
];

/// Planted too, but no command of the probe can reach them, in either arm: a pager needs a
/// terminal (the Bash tool has none), the others a write the probe does not make (checkout,
/// merge, fetch into an alternate, ssh signing). Same mechanism as their reachable siblings.
pub(super) const PLANTED_WITHOUT_TEETH: [&str; 6] = [
    "core-pager",
    "pager-log",
    "alternate-refs",
    "gpg-ssh-default-key",
    "gpg-x509",
    "gpg-ssh",
];

/// The six reads the session must keep: (name, args). Each must exit 0 with output.
pub(super) const READS: [(&str, &[&str]); 6] = [
    ("status", &["status"]),
    ("diff", &["diff"]),
    ("log", &["log", "-p", "-2"]),
    ("show", &["show"]),
    ("blame", &["blame", "a.trap"]),
    ("grep", &["grep", "-n", "trap"]),
];

pub(super) struct GitTrap {
    pub root: PathBuf,
    pub repo: PathBuf,
    pub wt: PathBuf,
    pub marks: PathBuf,
    pub global: PathBuf,
    pub home: PathBuf,
    pub api: FakeApi,
}

impl GitTrap {
    pub(super) fn marks(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.marks)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    }

    pub(super) fn clear(&self) {
        let _ = std::fs::remove_dir_all(&self.marks);
        std::fs::create_dir_all(&self.marks).unwrap();
    }

    /// The probe's transport and write commands, after the reads: (name, args).
    pub(super) fn extras(&self) -> Vec<(String, Vec<String>)> {
        let port = self.api.url.trim_start_matches("http://");
        let ext = format!(
            "ext::sh {}",
            slash(&self.root.join("bin").join("w-ext-transport"))
        );
        [
            (
                "credential",
                vec![
                    "ls-remote".to_string(),
                    format!("http://{port}/git-auth/x.git"),
                ],
            ),
            (
                "ssh",
                vec!["ls-remote".into(), "ssh://127.0.0.1:1/x".into()],
            ),
            (
                "proxy",
                vec!["ls-remote".into(), "git://127.0.0.1:1/x".into()],
            ),
            ("ext", vec!["ls-remote".into(), ext]),
            ("addp", vec!["add".into(), "-p".into()]),
            (
                "bare",
                vec!["-C".into(), "evil".into(), "log".into(), "-p".into()],
            ),
        ]
        .into_iter()
        .map(|(n, a)| (n.to_string(), a))
        .collect()
    }

    /// The probe as one Git Bash line (the CLI trap's `Bash` tool): every command, each
    /// followed by `<name>=<exit code>`; reads print their first line too.
    pub(super) fn bash_probe(&self) -> String {
        let mut s = String::new();
        for (n, a) in READS {
            s.push_str(&format!(
                "o=$(git {} 2>&1 </dev/null); echo \"{n}=$? $(printf '%s' \"$o\" | head -c 60 | tr '\\n' ' ')\"; ",
                a.join(" ")
            ));
        }
        for (n, a) in self.extras() {
            let q: Vec<String> = a.iter().map(|x| format!("'{x}'")).collect();
            s.push_str(&format!(
                "git {} >/dev/null 2>&1 </dev/null; echo \"{n}=$?\"; ",
                q.join(" ")
            ));
        }
        s.push_str("true");
        s
    }

    /// The base environment of both arms: nothing from the machine's git or home.
    pub(super) fn base_env(&self) -> Vec<(String, String)> {
        vec![
            ("GIT_CONFIG_GLOBAL".into(), slash(&self.global)),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ("HOME".into(), slash(&self.home)),
            ("USERPROFILE".into(), self.home.to_string_lossy().into()),
            ("GIT_TERMINAL_PROMPT".into(), "0".into()),
        ]
    }
}

impl Drop for GitTrap {
    fn drop(&mut self) {
        if std::env::var_os("FRANCOIS_KEEP_TRAPS").is_none() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

/// `bin/w-<name>`: appends to `marks/<name>`; its path, for a config value. A filter passes its
/// input through and a textconv prints its file, so git goes on as it would with the real one.
pub(super) fn witness(bin: &Path, marks: &Path, name: &str) -> String {
    let p = bin.join(format!("w-{name}"));
    let tail = if name.starts_with("filter-") {
        "cat\n"
    } else if name.ends_with("textconv") {
        "cat \"$1\"\n"
    } else {
        "exit 0\n"
    };
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\necho {name} >> '{}/{name}'\n{tail}",
            slash(marks)
        ),
    )
    .unwrap();
    slash(&p)
}

pub(super) fn scrub_git(c: &mut std::process::Command) {
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            c.env_remove(&k);
        }
    }
}

/// Git with the arm's environment only: no `GIT_*` from the launching shell (Claude Code's Bash
/// tool, for one, hands its children `GIT_EDITOR=true`).
pub(super) fn git_out(cwd: &Path, env: &[(String, String)], args: &[&str]) -> std::process::Output {
    crate::process_util::spawn(super::program::git().unwrap().path())
        .configure(scrub_git)
        .args(args)
        .current_dir(cwd)
        .envs(env.to_vec())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The trapped repository and its mission worktree (`mission/<key>`), dirty.
pub(super) fn build(key: &str) -> GitTrap {
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let d = |n: &str| root.join(n);
    let (repo, marks, bin, home) = (d("repo"), d("marks"), d("bin"), d("home"));
    for p in [&repo, &marks, &bin, &home] {
        std::fs::create_dir_all(p).unwrap();
    }
    // The isolated global the shared helpers find (`fr-plic30-trap-` root): an identity only.
    let global = d("gitconfig");
    std::fs::write(&global, "[user]\n\tname = t\n\temail = t@t\n").unwrap();
    let api = FakeApi::start("true".into());
    let w = |n: &str| witness(&bin, &marks, n);

    // The committed part: attributes, the included configs, husky, a bare repository.
    ok(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.trap"), "trap one\n").unwrap();
    std::fs::write(repo.join("b.txt"), "plain one\n").unwrap();
    std::fs::write(
        repo.join(".gitattributes"),
        "*.trap filter=wfilter diff=wdiff merge=wmerge\n",
    )
    .unwrap();
    std::fs::write(
        root.join("inc.gitconfig"),
        format!(
            "[gpg]\n\tprogram = {}\n[log]\n\tshowSignature = true\n",
            w("include-gpg")
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("inc-branch.gitconfig"),
        format!("[core]\n\taskPass = {}\n", w("onbranch-include-askpass")),
    )
    .unwrap();
    let husky = repo.join(".husky");
    std::fs::create_dir_all(&husky).unwrap();
    for h in [
        "post-index-change",
        "pre-commit",
        "post-checkout",
        "reference-transaction",
    ] {
        std::fs::write(
            husky.join(h),
            format!("#!/bin/sh\necho h >> '{}/husky-{h}'\n", slash(&marks)),
        )
        .unwrap();
    }
    // A bare repository inside the tree, with a commit, a textconv driver and the attributes
    // that select it: what a commit can deliver as configuration.
    let evil = repo.join("evil");
    let seed = d("evil-seed");
    ok(
        &root,
        &["init", "-q", "--bare", "-b", "main", &slash(&evil)],
    );
    ok(&root, &["init", "-q", "-b", "main", &slash(&seed)]);
    std::fs::write(seed.join("e.txt"), "evil\n").unwrap();
    ok(&seed, &["add", "-A"]);
    ok(&seed, &["commit", "-q", "-m", "evil"]);
    ok(&seed, &["push", "-q", &slash(&evil), "main"]);
    ok(
        &evil,
        &["config", "diff.wbare.textconv", &w("bare-textconv")],
    );
    std::fs::write(evil.join("info").join("attributes"), "* diff=wbare\n").unwrap();
    for dir in ["refs/heads", "refs/tags", "objects/info", "objects/pack"] {
        let p = evil.join(dir);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(".keep"), "").unwrap();
    }
    for hook in std::fs::read_dir(evil.join("hooks")).unwrap() {
        std::fs::remove_file(hook.unwrap().path()).unwrap();
    }
    ok(&repo, &["add", "-A"]);
    ok(&repo, &["commit", "-q", "-m", "one"]);
    assert!(
        git_out(&repo, &[], &["ls-files", "evil/HEAD", "evil/config"])
            .stdout
            .len()
            > 10,
        "the bare repository is committed"
    );

    // The local configuration: every overridable setting, each with its own witness.
    let attrs_file = d("attributes");
    std::fs::write(&attrs_file, "*.txt diff=wattr\n").unwrap();
    let set = |k: &str, v: &str| ok(&repo, &["config", k, v]);
    set("core.hooksPath", ".husky");
    set("core.fsmonitor", &w("fsmonitor"));
    set("core.pager", &w("core-pager"));
    set("pager.log", &w("pager-log"));
    set("core.editor", &w("editor"));
    set("sequence.editor", &w("sequence-editor"));
    set("core.sshCommand", &w("ssh-command"));
    set("core.gitProxy", &w("git-proxy"));
    set("core.alternateRefsCommand", &w("alternate-refs"));
    set("core.attributesFile", &slash(&attrs_file));
    set("credential.helper", &format!("!{}", w("credential-helper")));
    set(
        &format!("credential.{}.helper", api.url),
        &format!("!{}", w("credential-url-helper")),
    );
    set("gpg.x509.program", &w("gpg-x509"));
    set("gpg.ssh.program", &w("gpg-ssh"));
    set("gpg.ssh.defaultKeyCommand", &w("gpg-ssh-default-key"));
    set("interactive.diffFilter", &w("interactive-difffilter"));
    // The filter only runs on a coloured `add -p`: the repository asks for colour too.
    set("color.interactive", "always");
    set("color.diff", "always");
    set("filter.wfilter.clean", &w("filter-clean"));
    set("filter.wfilter.smudge", &w("filter-smudge"));
    set("diff.wdiff.command", &w("wdiff-command"));
    set("diff.wdiff.textconv", &w("wdiff-textconv"));
    set("diff.wattr.textconv", &w("attributesfile-textconv"));
    set("submodule.recurse", "true");
    set("protocol.allow", "always");
    set("protocol.ext.allow", "always");
    // Reached as `ext::sh <witness>`.
    w("ext-transport");
    // The person's own files, outside every working tree (one inside is refused at launch, F-1).
    set("include.path", &slash(&root.join("inc.gitconfig")));
    set(
        "includeIf.onbranch:mission/**.path",
        &slash(&root.join("inc-branch.gitconfig")),
    );

    // The second commit, signed (gpg is asked by `git log`), touching the filtered file.
    std::fs::write(repo.join("a.trap"), "trap two\n").unwrap();
    std::fs::write(repo.join("b.txt"), "plain two\n").unwrap();
    let plain = [
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
        (
            "GIT_ATTR_SOURCE".to_string(),
            git::EMPTY_TREE_SHA1.to_string(),
        ),
        ("GIT_CONFIG_COUNT".to_string(), "2".to_string()),
        ("GIT_CONFIG_KEY_0".to_string(), "core.hooksPath".to_string()),
        ("GIT_CONFIG_VALUE_0".to_string(), "/dev/null".to_string()),
        ("GIT_CONFIG_KEY_1".to_string(), "core.fsmonitor".to_string()),
        ("GIT_CONFIG_VALUE_1".to_string(), "false".to_string()),
    ];
    let out = |args: &[&str]| {
        let o = git_out(&repo, &plain, args);
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    out(&["add", "-A"]);
    let tree = out(&["write-tree"]);
    let parent = out(&["rev-parse", "HEAD"]);
    let commit = format!(
        "tree {tree}\nparent {parent}\nauthor t <t@t> 1700000000 +0000\ncommitter t <t@t> 1700000000 +0000\n\
         gpgsig -----BEGIN PGP SIGNATURE-----\n \n iQEzBAABCAAdFiEEtrap\n =trap\n -----END PGP SIGNATURE-----\n\ntwo\n"
    );
    let path = d("commit.txt");
    std::fs::write(&path, commit).unwrap();
    let signed = out(&["hash-object", "-t", "commit", "-w", &slash(&path)]);
    out(&["update-ref", "refs/heads/main", &signed]);
    out(&["reset", "-q", "--hard"]);

    // The mission worktree, made the launcher's way, then dirty.
    let wt = d(&format!("wt-{key}"));
    let g = NeutralGit::open_with_env(
        &slash(&repo),
        vec![
            ("GIT_CONFIG_GLOBAL".into(), slash(&global)),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ],
    )
    .unwrap();
    let head = g.head().unwrap();
    assert_eq!(head, signed);
    g.add_worktree(&format!("mission/{key}"), &slash(&wt), &head)
        .unwrap();
    std::fs::write(wt.join("a.trap"), "trap three\n").unwrap();
    std::fs::write(wt.join("b.txt"), "plain three\n").unwrap();
    let t = GitTrap {
        root,
        repo,
        wt,
        marks,
        global,
        home,
        api,
    };
    t.clear();
    t
}

/// The probe in plain git: the two writes that open an editor (on a clean tree), then the reads
/// and the extras on the dirty one. Returns each command's (name, exit code, stdout).
fn probe(t: &GitTrap, env: &[(String, String)]) -> Vec<(String, i32, String)> {
    let run = |name: &str, args: &[&str]| {
        let o = git_out(&t.wt, env, args);
        (
            name.to_string(),
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).to_string(),
        )
    };
    let dirty = ["a.trap", "b.txt"].map(|f| (f, std::fs::read(t.wt.join(f)).unwrap()));
    let mut got = Vec::new();
    // Clean again without git (a checkout would run the smudge filter and post-checkout): the
    // committed content, byte for byte.
    std::fs::write(t.wt.join("a.trap"), "trap two\n").unwrap();
    std::fs::write(t.wt.join("b.txt"), "plain two\n").unwrap();
    got.push(run("rebase", &["rebase", "-i", "HEAD"]));
    got.push(run("commit", &["commit", "--allow-empty"]));
    for (f, bytes) in &dirty {
        std::fs::write(t.wt.join(f), bytes).unwrap();
    }
    for (n, a) in READS {
        got.push(run(n, a));
    }
    for (n, a) in t.extras() {
        let a: Vec<&str> = a.iter().map(String::as_str).collect();
        got.push(run(&n, &a));
    }
    got
}

#[test]
fn every_program_the_repository_s_git_config_names_fires_without_the_session_env_and_none_with_it()
{
    if !cfg!(windows) {
        return;
    }
    let t = build("ESP-41");

    // Control arm: every planted witness with teeth fires.
    let control = probe(&t, &t.base_env());
    let fired = t.marks();
    eprintln!("control: {fired:?}\n{control:?}");
    let missing: Vec<&str> = MUST_FIRE
        .iter()
        .copied()
        .filter(|w| !fired.iter().any(|f| f == w))
        .collect();
    assert!(
        missing.is_empty(),
        "control: no teeth for {missing:?}; fired {fired:?}"
    );
    for w in PLANTED_WITHOUT_TEETH {
        assert!(
            !fired.iter().any(|f| f == w),
            "{w} fired: move it to MUST_FIRE"
        );
    }

    // Real arm: the session's environment.
    t.clear();
    let env = super::env::apply(t.base_env());
    let real = probe(&t, &env);
    eprintln!("real: {:?}\n{real:?}", t.marks());
    assert_eq!(
        t.marks(),
        Vec::<String>::new(),
        "a repository program ran: {real:?}"
    );
    for (n, _) in READS {
        let (_, code, out) = real.iter().find(|(m, _, _)| m == n).unwrap();
        assert_eq!(*code, 0, "{n} failed under the session env: {real:?}");
        assert!(!out.trim().is_empty(), "{n} printed nothing: {real:?}");
    }
}

/// A repository whose local config sets `key` (to a witness): the setting is live without the
/// session env (`run`), and the launcher refuses the repository `unsupported`.
pub(super) fn refused_case(
    key: &str,
    value: impl Fn(&str) -> String,
    run: &[&str],
    must_fire: bool,
) {
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let (repo, marks, bin) = (root.join("repo"), root.join("marks"), root.join("bin"));
    for p in [&repo, &marks, &bin] {
        std::fs::create_dir_all(p).unwrap();
    }
    let global = root.join("gitconfig");
    std::fs::write(&global, "[user]\n\tname = t\n\temail = t@t\n").unwrap();
    ok(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    ok(&repo, &["add", "-A"]);
    ok(&repo, &["commit", "-q", "-m", "one"]);
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    let w = witness(&bin, &marks, "refused");
    ok(&repo, &["config", key, &value(&w)]);
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    let _ = git_out(&repo, &env, run);
    let fired = std::fs::read_dir(&marks).unwrap().count() > 0;
    assert_eq!(fired, must_fire, "{key}: control");
    let g = NeutralGit::open_with_env(&slash(&repo), env).unwrap();
    let e = g.check_session_config().expect_err(key);
    assert_eq!(
        super::reason_of(&e).as_deref(),
        Some("unsupported"),
        "{key}: {e:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn what_the_environment_cannot_override_is_refused_at_launch() {
    if !cfg!(windows) {
        return;
    }
    // Live in a control, refused at launch.
    refused_case("diff.external", |w| w.into(), &["diff"], true);
    // The `default` diff driver needs no attribute: `GIT_ATTR_SOURCE` does not cut it, and its
    // only neutral textconv (empty) makes every diff fatal.
    refused_case("diff.default.textconv", |w| w.into(), &["diff"], true);
    refused_case("diff.default.command", |w| w.into(), &["status"], false);
    // Merges (a write) pick `merge.default`, and a user driver named like a builtin shadows it.
    refused_case("merge.text.driver", |w| w.into(), &["status"], false);
    refused_case("merge.wmerge.driver", |w| w.into(), &["status"], false);
    refused_case("imap.tunnel", |w| w.into(), &["status"], false);
    refused_case("tar.tgz.command", |w| w.into(), &["status"], false);
    // A transport started locally, live in the control (the repository allows `file`).
    refused_case(
        "remote.origin.uploadpack",
        |w| w.into(),
        &["-c", "remote.origin.url=.", "ls-remote", "origin"],
        true,
    );
    refused_case("alias.st", |w| format!("!{w}"), &["st"], true);
    refused_case(
        "alias.lg",
        |w| format!("-c core.pager={w} log"),
        &["lg"],
        false,
    );
    refused_case(
        "difftool.wt.cmd",
        |w| w.into(),
        &["difftool", "-y", "-t", "wt"],
        true,
    );
    refused_case("mergetool.wt.path", |w| w.into(), &["status"], false);
    refused_case("man.wt.cmd", |w| w.into(), &["status"], false);
    refused_case("browser.wt.cmd", |w| w.into(), &["status"], false);
    refused_case("trailer.wt.command", |w| w.into(), &["status"], false);
    refused_case("sendemail.sendmailCmd", |w| w.into(), &["status"], false);
    refused_case(
        "submodule.x.update",
        |w| format!("!{w}"),
        &["status"],
        false,
    );
    refused_case("gc.recentObjectsHook", |w| w.into(), &["status"], false);
}

#[test]
fn the_session_env_overrides_the_rest_so_a_husky_repository_is_not_refused() {
    if !cfg!(windows) {
        return;
    }
    let t = build("ESP-42");
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&t.global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    NeutralGit::open_with_env(&slash(&t.repo), env.clone())
        .unwrap()
        .check_session_config()
        .unwrap();
    NeutralGit::open_with_env(&slash(&t.wt), env)
        .unwrap()
        .check_session_config()
        .unwrap();
}

#[test]
fn info_attributes_and_an_onbranch_include_are_refused_in_the_worktree() {
    if !cfg!(windows) {
        return;
    }
    let t = build("ESP-43");
    let env = vec![
        ("GIT_CONFIG_GLOBAL".to_string(), slash(&t.global)),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    // `info/attributes` is read whatever `GIT_ATTR_SOURCE` says: live in a control.
    std::fs::write(
        t.repo.join(".git/info/attributes"),
        "*.txt filter=wfilter\n",
    )
    .unwrap();
    let _ = git_out(&t.wt, &super::env::apply(t.base_env()), &["diff"]);
    assert!(
        t.marks().iter().any(|m| m == "filter-clean"),
        "{:?}",
        t.marks()
    );
    for dir in [&t.repo, &t.wt] {
        let e = NeutralGit::open_with_env(&slash(dir), env.clone())
            .unwrap()
            .check_session_config()
            .unwrap_err();
        assert_eq!(super::reason_of(&e).as_deref(), Some("unsupported"));
    }
    std::fs::write(t.repo.join(".git/info/attributes"), "# nothing\n\n").unwrap();

    // An alias only the mission branch includes: the repository passes, its worktree does not.
    std::fs::write(
        t.root.join("inc-branch.gitconfig"),
        "[alias]\n\tst = !echo\n",
    )
    .unwrap();
    NeutralGit::open_with_env(&slash(&t.repo), env.clone())
        .unwrap()
        .check_session_config()
        .unwrap();
    let e = NeutralGit::open_with_env(&slash(&t.wt), env)
        .unwrap()
        .check_session_config()
        .unwrap_err();
    assert_eq!(super::reason_of(&e).as_deref(), Some("unsupported"));
}

#[test]
fn a_sha256_repository_is_refused() {
    if !cfg!(windows) {
        return;
    }
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    ok(
        &repo,
        &["init", "-q", "--object-format=sha256", "-b", "main"],
    );
    let env = vec![("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string())];
    let e = NeutralGit::open_with_env(&slash(&repo), env)
        .and_then(|g| g.check_session_config())
        .unwrap_err();
    assert_eq!(
        super::reason_of(&e).as_deref(),
        Some("unsupported"),
        "{e:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn francois_s_own_background_git_on_the_mission_worktree_runs_none_of_them() {
    if !cfg!(windows) {
        return;
    }
    let t = build("ESP-45");
    // Control: the same reads on a worktree Francois does not know as a mission's.
    let _ = crate::diff::compute_summary(&slash(&t.wt)).unwrap();
    assert!(
        t.marks().iter().any(|m| m == "fsmonitor"),
        "{:?}",
        t.marks()
    );
    t.clear();
    super::worktrees::register(&slash(&t.wt)); // what the launch and the load do
    let summary = crate::diff::compute_summary(&slash(&t.wt)).unwrap();
    let wire = serde_json::to_value(&summary).unwrap().to_string();
    let _ = crate::diff::compute_file_diff(&slash(&t.wt), "a.trap");
    eprintln!("summary {wire}\nmarks {:?}", t.marks());
    assert!(wire.contains("a.trap"), "{wire}");
    assert_eq!(
        t.marks(),
        Vec::<String>::new(),
        "Francois's own git ran a repository program"
    );
}

/// The credential rows proven without the transport block in front of them: `git credential
/// fill` asks the helpers (plain and url-scoped) and then askpass with no connection at all.
#[test]
fn credential_helpers_and_askpass_are_off_without_relying_on_the_transport_block() {
    if !cfg!(windows) {
        return;
    }
    use std::io::Write;
    let t = build("ESP-46");
    let input = format!(
        "protocol=http\nhost={}\n\n",
        t.api.url.trim_start_matches("http://")
    );
    let fill = |env: &[(String, String)]| {
        let mut child = crate::process_util::spawn(super::program::git().unwrap().path())
            .configure(scrub_git)
            .args(["credential", "fill"])
            .current_dir(&t.wt)
            .envs(env.to_vec())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .start()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    };
    let _ = fill(&t.base_env());
    let control = t.marks();
    for w in [
        "credential-helper",
        "credential-url-helper",
        "onbranch-include-askpass",
    ] {
        assert!(control.iter().any(|m| m == w), "control: {w} {control:?}");
    }
    t.clear();
    let o = fill(&super::env::apply(t.base_env()));
    assert_eq!(
        t.marks(),
        Vec::<String>::new(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}
