//! PLIC-31: [`super::session_git_trap_tests`]'s repository under **the real Claude Code**. The
//! loopback stand-in for the API ([`super::fake_api`], a key that is not one) has the model call
//! `Grep`, `Glob` and one `Bash` probe that runs `git status`, `git diff`, `git log -p`,
//! `git show`, `git blame`, `git grep`, then the transport commands and `git add -p` and
//! `git -C evil log -p`, each followed by its exit code.
//!
//! Opt-in (`FRANCOIS_TRAPS_CLI=1`, Windows; the real `claude.exe` at its known path): Francois's
//! remote argv, a temporary `CLAUDE_CONFIG_DIR` / `HOME` / `USERPROFILE` / `HOMEDRIVE` /
//! `HOMEPATH`, `GIT_CONFIG_GLOBAL` at a temporary file and `GIT_CONFIG_NOSYSTEM=1`,
//! `DISABLE_AUTOUPDATER=1` in **every** arm, nothing inherited from the launching shell's
//! Claude, Anthropic, Francois, Hameau or git variables.
//!
//! * **Control arm** — without git's session environment: the witnesses the probe reaches fire
//!   (the trap has teeth through Claude Code, not only in plain git).
//! * **Real arm** — [`super::env::apply`]: no witness fires, and the six reads exit 0 with
//!   output in the `Bash` tool's result.
//!
//! Result on Windows 11, Claude Code 2.1.345, Git for Windows 2.51.2 (PLIC-31, 2026-12-18), the same
//! with Claude Code 2.1.357 (2026-12-23; the Bash calls now ask and are approved, S1):
//!
//! * control: 16 witnesses fire through Claude Code — `fsmonitor` and husky's
//!   `post-index-change` already from Claude Code's own start-up `git`, then `filter-clean`,
//!   `filter-smudge`, `wdiff-command`, `wdiff-textconv`, `attributesfile-textconv`,
//!   `include-gpg`, `onbranch-include-askpass`, `credential-helper`, `credential-url-helper`,
//!   `ssh-command`, `git-proxy`, `ext-transport`, `interactive-difffilter`,
//!   `bare-textconv`. The six reads exit 0.
//! * real: no witness; `status`, `diff`, `log -p`, `show`, `blame`, `grep` exit 0 with output;
//!   the transports exit 128 (no protocol allowed), `git -C evil log -p` 128
//!   (`safe.bareRepository=explicit`), `git add -p` 1 (its colour filter is empty).
//!
//! Seen on the way: Claude Code's `Bash` tool hands its children `GIT_EDITOR=true`, so a
//! repository's `core.editor` cannot fire through it; Francois overrides it all the same.

use super::fake_api::{script, FakeApi};
use super::session_git_trap_tests::{build, scrub_git, GitTrap, MUST_FIRE, READS};
use super::trap_repo_tests::{cli_opted_in, remote_claude_argv, slash};
use serde_json::{json, Value};
use std::process::Stdio;

/// Witnesses only a write reaches (the probe makes none), or that Claude Code's Bash tool cannot
/// reach: it hands its children `GIT_EDITOR=true`.
const WRITE_ONLY: [&str; 4] = [
    "editor",
    "sequence-editor",
    "husky-pre-commit",
    "filter-smudge",
];

fn claude_env(t: &GitTrap, api: &FakeApi, config: &std::path::Path) -> Vec<(String, String)> {
    let home = t.home.to_string_lossy().to_string();
    let (drive, rest) = home.split_at(2);
    let mut env = t.base_env();
    env.extend([
        ("CLAUDE_CONFIG_DIR".into(), config.to_string_lossy().into()),
        ("HOMEDRIVE".into(), drive.into()),
        ("HOMEPATH".into(), rest.into()),
        ("ANTHROPIC_BASE_URL".into(), api.url.clone()),
        ("DISABLE_AUTOUPDATER".into(), "1".into()),
    ]);
    env
}

/// The real claude in the worktree until its `result`; every control request approved.
fn run(claude: &str, t: &GitTrap, env: Vec<(String, String)>) -> bool {
    use std::io::{BufRead, BufReader, Write};
    t.clear();
    let mut child = super::env::inherit(true, crate::process_util::spawn(claude))
        .args(remote_claude_argv(&t.wt))
        .current_dir(&t.wt)
        .configure(super::trap_repo_tests::scrub_harness)
        .configure(scrub_git)
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .start()
        .expect("spawn claude");
    let mut stdin = child.stdin.take().unwrap();
    let line = crate::session::adapter::claude_code_user_line("Run the probe.");
    let _ = stdin.write_all(line.as_bytes());
    let _ = stdin.flush();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&l) else {
                continue;
            };
            if v["type"] == "control_request" {
                let id = v["request_id"].as_str().unwrap_or_default();
                let reply = if v["request"]["subtype"] == "can_use_tool" {
                    crate::session::control::allow_tool_response(id, &v["request"]["input"])
                } else {
                    crate::session::control::error_response(id)
                };
                let _ = stdin.write_all(format!("{reply}\n").as_bytes());
                let _ = stdin.flush();
            }
            if v["type"] == "result" {
                let _ = tx.send(());
                return;
            }
        }
    });
    let done = rx.recv_timeout(std::time::Duration::from_secs(240)).is_ok();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    done
}

/// The `Bash` probe's result text, after checking every scripted tool came back without error.
fn bash_result(arm: &str, api: &FakeApi, probe: &str) -> String {
    let seen = api.seen.lock().unwrap().clone();
    for (id, _, _) in script(probe) {
        let got = seen.results.iter().find(|(i, _, _)| i == id);
        assert!(
            got.is_some_and(|(_, err, _)| !err),
            "{arm}: {id} did not return a non-error result: {got:?}; seen {seen:?}"
        );
    }
    seen.results
        .iter()
        .find(|(i, _, _)| i == "toolu_trap_bash")
        .map(|(_, _, t)| t.clone())
        .unwrap_or_default()
}

#[test]
fn opt_in_real_claude_s_git_runs_none_of_the_repository_s_programs_during_the_session() {
    if !cli_opted_in() || !cfg!(windows) {
        return;
    }
    let claude = super::program::claude()
        .expect("FRANCOIS_TRAPS_CLI=1 but Claude Code is not at its known install path")
        .path()
        .to_string();
    let t = build("ESP-44");
    let config = t.root.join("claude-config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("settings.json"),
        json!({ "apiKeyHelper": "echo sk-ant-api03-not-a-key" }).to_string(),
    )
    .unwrap();
    std::fs::write(
        config.join(".claude.json"),
        json!({ "hasCompletedOnboarding": true, "lastOnboardingVersion": "99.0.0",
            "projects": { slash(&t.wt): { "hasTrustDialogAccepted": true } } })
        .to_string(),
    )
    .unwrap();
    let probe = t.bash_probe();
    let version = crate::process_util::spawn(&claude)
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    eprintln!("claude: {version}");

    // Control arm: no git environment from Francois.
    let api = FakeApi::start(probe.clone());
    assert!(
        run(&claude, &t, claude_env(&t, &api, &config)),
        "control: no result"
    );
    let control = t.marks();
    let out = bash_result("control", &api, &probe);
    eprintln!("control: marks {control:?}\ncontrol: probe {out}");
    let missing: Vec<&str> = MUST_FIRE
        .iter()
        .copied()
        .filter(|w| !WRITE_ONLY.contains(w) && !control.iter().any(|m| m == w))
        .collect();
    assert!(
        missing.is_empty(),
        "control: through Claude Code, no teeth for {missing:?}; fired {control:?}"
    );

    // Real arm: the environment a remote session gets from Francois.
    let api = FakeApi::start(probe.clone());
    let env = super::env::apply(claude_env(&t, &api, &config));
    assert!(run(&claude, &t, env), "real: no result");
    let real = t.marks();
    let out = bash_result("real", &api, &probe);
    eprintln!("real: marks {real:?}\nreal: probe {out}");
    assert_eq!(
        real,
        Vec::<String>::new(),
        "real: a repository program ran: {out}"
    );
    for (n, _) in READS {
        let line = out
            .lines()
            .find(|l| l.starts_with(&format!("{n}=")))
            .unwrap_or_else(|| panic!("real: {n} did not run: {out}"));
        let rest = line.strip_prefix(&format!("{n}=0 ")).unwrap_or_else(|| {
            panic!("real: {n} failed: {line}");
        });
        assert!(!rest.trim().is_empty(), "real: {n} printed nothing: {line}");
    }
}
