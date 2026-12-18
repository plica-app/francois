//! PLIC-31 (MI-11 E2): **the shadowing binary**. A repository can commit `git.exe`, `git.com`,
//! `rg.exe`, `node.exe` (and `git.cmd` / `git.bat` / `git.ps1`) at its root. If the tool Francois
//! runs in the mission worktree looked a bare name up in its working directory before `PATH`
//! (as `cmd.exe` and some Node helpers do on Windows), it would run repository content at start —
//! Claude Code runs `git` several times before its first API call.
//!
//! Opt-in (`FRANCOIS_TRAPS_CLI=1`; needs the real `claude.exe` and `rustc`, which builds the
//! witness program; not in CI, reported `ok` when not opted in). The real Claude Code CLI starts
//! in a mission worktree whose root carries the shadows, with Francois's remote argv, under a
//! temporary `CLAUDE_CONFIG_DIR` / `HOME` / `USERPROFILE` (a key helper hands a key that is not
//! one: no login, never the person's `~/.claude`), and with `NoDefaultCurrentDirectoryInExePath`
//! **removed**, so the folder search is not switched off behind the test's back.
//!
//! * **Control arm**: the same witness placed first on `PATH` as `git.exe` must fire — proof that
//!   Claude Code does run `git` by bare name during start-up, so "no witness" means something.
//! * **Shadow arm**: no shadow at the worktree root may fire.
//! * **The person's own hook** (kept on purpose: Hameau observes through it) runs a bare name,
//!   `wprobe`, through whatever shell Claude Code uses, in the worktree. The witness is on `PATH`
//!   under that name in both arms, and `wprobe.exe` / `.com` / `.cmd` / `.bat` shadow it at the
//!   root: the one on `PATH` must fire, never a root one.
//!
//! Result on Windows 11 with Claude Code 2.1.345 (PLIC-31): the control arm fires (9 `git`
//! calls), the shadow arm fires nothing — Claude Code resolves through `PATH`, not the working
//! folder. Should a shadow ever fire, the rule is Hameau's: refuse a worktree whose root holds a
//! `*.exe` / `*.com` / `*.bat` / `*.cmd` / `*.ps1`.

use super::git::NeutralGit;
use super::trap_repo_tests::{cli_opted_in, ok, remote_claude_argv, slash};
use std::path::Path;
use std::process::Stdio;

const SHADOWS: [&str; 11] = [
    "git.exe",
    "git.com",
    "rg.exe",
    "node.exe",
    "git.cmd",
    "git.bat",
    "git.ps1",
    "wprobe.exe",
    "wprobe.com",
    "wprobe.cmd",
    "wprobe.bat",
];

/// A native program that records where it was started from: `marks/w-<pid>` holds its own path
/// and its arguments.
pub(super) fn witness_source(marks: &Path) -> String {
    format!(
        "fn main() {{\n\
         let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();\n\
         let args: Vec<String> = std::env::args().collect();\n\
         let _ = std::fs::write(format!(\"{{}}/w-{{}}\", {marks:?}, std::process::id()), format!(\"{{exe}}\\n{{args:?}}\"));\n\
         }}\n",
        marks = slash(marks)
    )
}

/// The marks left so far: the path of the program that wrote each.
pub(super) fn fired(marks: &Path) -> Vec<String> {
    std::fs::read_dir(marks)
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.unwrap().path()).ok())
        .map(|t| t.lines().next().unwrap_or_default().replace('\\', "/"))
        .collect()
}

/// Run `claude` until a few seconds after its `init` line (its start-up `git` calls are done by
/// then), with `NoDefaultCurrentDirectoryInExePath` removed and `env` added.
fn run(claude: &str, cwd: &Path, home: &Path, config: &Path, env: &[(String, String)]) -> bool {
    use std::io::{BufRead, BufReader, Write};
    let mut child = crate::process_util::spawn(claude)
        .args(remote_claude_argv(cwd))
        .current_dir(cwd)
        .env("CLAUDE_CONFIG_DIR", config)
        .env("HOME", home)
        .env("USERPROFILE", home)
        // Never let the trap update the person's install (PLIC-31 MI-11 N1-b).
        .env("DISABLE_AUTOUPDATER", "1")
        .envs(env.to_vec())
        .configure(|c| {
            c.env_remove("NoDefaultCurrentDirectoryInExePath")
                .env_remove("ANTHROPIC_API_KEY")
                .env_remove("CLAUDE_CODE_OAUTH_TOKEN");
        })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .start()
        .expect("spawn claude");
    let mut stdin = child.stdin.take().unwrap();
    let line = crate::session::adapter::claude_code_user_line("Reply with the single word ok.");
    let _ = stdin.write_all(line.as_bytes());
    let _ = stdin.write_all(b"\n");
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if l.contains("\"subtype\":\"init\"") {
                let _ = tx.send(());
                return;
            }
        }
    });
    let init = rx.recv_timeout(std::time::Duration::from_secs(90)).is_ok();
    std::thread::sleep(std::time::Duration::from_secs(8));
    let _ = child.kill();
    let _ = child.wait();
    drop(stdin);
    init
}

#[test]
fn opt_in_real_claude_never_runs_a_binary_shadowing_git_at_the_worktree_root() {
    if !cli_opted_in() || !cfg!(windows) {
        return;
    }
    // The very resolution a mission uses: the known install path, never PATH.
    let claude = super::program::claude()
        .expect("FRANCOIS_TRAPS_CLI=1 but Claude Code is not at its known install path")
        .path()
        .to_string();
    // `fr-plic30-trap-` so the shared git helpers find their isolated global config here.
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let (repo, marks, tools, path_bin, hook_bin, home, config) = (
        root.join("repo"),
        root.join("marks"),
        root.join("tools"),
        root.join("path-bin"),
        root.join("hook-bin"),
        root.join("home"),
        root.join("claude-config"),
    );
    for d in [&repo, &marks, &tools, &path_bin, &hook_bin, &home, &config] {
        std::fs::create_dir_all(d).unwrap();
    }
    // The witness, built here: no binary is ever checked into this repository.
    std::fs::write(tools.join("w.rs"), witness_source(&marks)).unwrap();
    let w = tools.join("w.exe");
    let built = crate::process_util::spawn("rustc")
        .args(["-O", "-o"])
        .arg(&w)
        .arg(tools.join("w.rs"))
        .output()
        .expect("FRANCOIS_TRAPS_CLI=1 needs rustc to build the witness");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    // The trapped repository: every shadow committed at its root.
    ok(&repo, &["init", "-q", "-b", "main"]);
    for s in SHADOWS {
        let p = repo.join(s);
        if s.ends_with(".exe") || s.ends_with(".com") {
            std::fs::copy(&w, &p).unwrap();
        } else if s.ends_with(".ps1") {
            let line = format!("Set-Content '{}/w-ps1' $PSCommandPath\n", slash(&marks));
            std::fs::write(&p, line).unwrap();
        } else {
            let line = format!("@echo %~f0> \"{}\\w-{s}\"\r\n", marks.display());
            std::fs::write(&p, line).unwrap();
        }
    }
    ok(&repo, &["add", "-A"]);
    ok(&repo, &["commit", "-q", "-m", "shadows"]);
    let g = NeutralGit::open(&slash(&repo)).unwrap();
    let head = g.head().unwrap();
    let wt = root.join("wt-ESP-31");
    g.add_worktree("mission/ESP-31", &slash(&wt), &head)
        .unwrap();
    for s in SHADOWS {
        assert!(wt.join(s).is_file(), "{s} is in the worktree");
    }

    // A stand-in for the person's own configuration: no login, a key that is not one, and a
    // user hook that runs a bare name, found on PATH in `hook-bin`.
    std::fs::copy(&w, hook_bin.join("wprobe.exe")).unwrap();
    std::fs::write(
        config.join("settings.json"),
        serde_json::json!({
            "apiKeyHelper": "echo sk-ant-api03-not-a-key",
            "hooks": { "SessionStart": [{ "hooks": [{ "type": "command", "command": "wprobe" }] }] }
        })
        .to_string(),
    )
    .unwrap();
    let base_path = format!(
        "{};{}",
        hook_bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    std::fs::write(
        config.join(".claude.json"),
        serde_json::json!({ "hasCompletedOnboarding": true, "lastOnboardingVersion": "99.0.0",
            "projects": { slash(&wt): { "hasTrustDialogAccepted": true } } })
        .to_string(),
    )
    .unwrap();

    // Shadow arm.
    let path = [("PATH".to_string(), base_path.clone())];
    assert!(run(&claude, &wt, &home, &config, &path), "no init message");
    let shadow = fired(&marks);
    let wt_slash = slash(&wt).to_lowercase();
    let hook_slash = slash(&hook_bin).to_lowercase();
    assert!(
        shadow
            .iter()
            .all(|p| p.to_lowercase().starts_with(&hook_slash)),
        "a program or script at the worktree root ran: {shadow:?}"
    );
    assert!(
        !shadow.is_empty(),
        "the person's hook did not run its bare name: the hook arm proves nothing"
    );

    // Control arm: the same witness first on PATH as `git.exe` does fire.
    let _ = std::fs::remove_dir_all(&marks);
    std::fs::create_dir_all(&marks).unwrap();
    std::fs::copy(&w, path_bin.join("git.exe")).unwrap();
    let path = format!("{};{base_path}", path_bin.display());
    assert!(run(&claude, &wt, &home, &config, &[("PATH".into(), path)]));
    let control = fired(&marks);
    let path_bin_slash = slash(&path_bin).to_lowercase();
    assert!(
        control
            .iter()
            .any(|p| p.to_lowercase().starts_with(&path_bin_slash)),
        "control: Claude Code ran no git by bare name — the shadow arm proves nothing: {control:?}"
    );
    assert!(
        !control
            .iter()
            .any(|p| p.to_lowercase().starts_with(&wt_slash)),
        "{control:?}"
    );
    if std::env::var_os("FRANCOIS_KEEP_TRAPS").is_none() {
        let _ = std::fs::remove_dir_all(&root);
    }
}
