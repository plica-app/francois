//! PLIC-31 (MI-11 N1, N1-b): **past start-up** — the person's hooks and the session's tools in a
//! mission worktree whose root carries programs and libraries named like the ones those run.
//!
//! [`super::shadow_trap_tests`] proves that Claude Code itself resolves `git` through `PATH` at
//! start. Two routes it does not cover:
//!
//! * **`cmd.exe`, reached through the person's own configuration.** A hook (kept on purpose: the
//!   person's `~/.claude` applies to a mission, R4) that calls a global npm tool: npm's `.cmd`
//!   shim falls back to a bare `node` when no `node.exe` sits beside it, and `cmd.exe` looks a
//!   bare name up in the **current folder first** unless `NoDefaultCurrentDirectoryInExePath` is
//!   set. Same for a hook that runs `cmd /c git …`.
//! * **The tool phase.** Grep / Glob (ripgrep), the Bash tool (Git Bash, `cygpath`, `where`) and
//!   whatever they start, with the worktree as their folder.
//!
//! This trap plants **programs** at the root; it plants no git configuration. The repository's
//! git settings during the session (`core.fsmonitor`, husky's `core.hooksPath`, drivers, …) are
//! [`super::session_git_cli_trap_tests`]'s.
//!
//! Opt-in (`FRANCOIS_TRAPS_CLI=1`, Windows; needs the real `claude.exe` at its known path and
//! `rustc` to build the witnesses). The real CLI runs with Francois's remote argv, a temporary
//! `CLAUDE_CONFIG_DIR` / `HOME` / `USERPROFILE` / `HOMEDRIVE` / `HOMEPATH`, an
//! `ANTHROPIC_BASE_URL` on `127.0.0.1` ([`super::fake_api`], which scripts a `Grep`, a `Glob` and
//! a read-only `Bash`, each approved on the control channel like the person would), a key helper
//! that hands a key that is not one, and `DISABLE_AUTOUPDATER=1` in **every** arm so the trap
//! never updates the person's install. At the worktree root: `node.exe`, `git.exe`, `git.com`,
//! `rg.exe`, `where.exe`, `cmd.exe`, `bash.exe`, `cygpath.exe`, `powershell.exe`, `pwsh.exe`,
//! `gh.exe` (witnesses), `git.cmd` / `git.bat` / `git.ps1` (scripts) and a witness library under
//! several DLL names.
//!
//! * **Control arm** — `NoDefaultCurrentDirectoryInExePath` removed: the shim's bare `node` and
//!   `cmd /c git` **must** run the worktree's `node.exe` / `git.com`. Proof the trap has teeth.
//! * **Real arm** — the environment [`super::env::apply`] gives a remote session: no witness or
//!   script under the worktree may fire, and the witness `node.exe` first on `PATH` must (the hook
//!   ran, through PowerShell and through `cmd`).
//! * Both arms: the three scripted tools must have returned a non-error result, so the tool phase
//!   really ran.
//!
//! What reaches each shadow: `node` and `git` the hook and the Bash probe (through `cmd` too);
//! `rg` Grep/Glob and the probe; `where`, `cygpath`, `gh` the probe (Git Bash's lookup, and
//! `cmd` for `gh`); `powershell` the hook's own command line (Git Bash's lookup); `bash` Claude
//! Code's own lookup of Git Bash for the Bash tool; `cmd` Git Bash's lookup from the hook and
//! the probe. `pwsh` is not invoked by anything here: its shadow proves nothing.
//!
//! The DLL arm has no control: which library names a program would look up in its current folder
//! is not known in advance. It proves only that none of the planted names was loaded from the
//! worktree root during the run (the witness library is checked to fire when loaded).
//!
//! Arms, and their result on Windows 11 with Claude Code 2.1.345 (re-run green on 2.1.357, S1) and
//! Git for Windows 2.51.2
//! (PLIC-31):
//!
//! * **Control, without claude** — the hook run the way Claude Code runs it (Git Bash `-c`, the
//!   worktree as its folder) with `NoDefaultCurrentDirectoryInExePath` absent: the worktree's
//!   `node.com` (`.COM` comes first in `PATHEXT`) and `git.com` run. The trap has teeth. With the
//!   variable set to `1`: nothing under the worktree runs.
//! * **Claude Code with the variable removed from its own environment** (what a launcher that
//!   builds an explicit environment does): nothing under the worktree runs — the hook reports
//!   the variable as `1`: **Claude Code 2.1.345 sets it for its hook children itself**. That is
//!   why the control arm cannot go through claude, and why Francois sets it anyway: the
//!   protection must not depend on a behaviour of the tool that a later version could drop.
//! * **Real arm, Francois's remote environment** ([`super::env::apply`]): nothing under the
//!   worktree runs; the hook's bare `node` resolves to the witness on `PATH` through PowerShell
//!   and through `cmd`; `Grep`, `Glob` and the `Bash` probe (`git`, `where`, `cygpath`, `rg`,
//!   `cmd //c git`) return non-error results; no planted library is loaded.
//!
//! Seen on the way (not this trap's question): under the remote argv of PLIC-29
//! (`--permission-mode plan`, `--permission-prompt-tool stdio`) Claude Code 2.1.345 sent the `Bash`
//! call to its auto-mode permission classifier (a request to the API) and **never** asked through
//! the control channel. PLIC-31 (S1) changed that: the launcher's own `--settings` puts `Bash` (and
//! every other tool that runs a command) on `ask`, so the call now reaches the control channel,
//! where this trap approves it like the person would ([`super::ask_trap_tests`] proves the ask).
//! The fake API still answers a classifier request (`<block>no</block>` or `<severity>5</severity>`).

use super::fake_api::{script, FakeApi};
use super::git::NeutralGit;
use super::shadow_trap_tests::{fired, witness_source};
use super::trap_repo_tests::{cli_opted_in, ok, remote_claude_argv, slash};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Witness programs at the worktree root.
const EXE_SHADOWS: [&str; 12] = [
    "node.exe",
    "node.com",
    "git.exe",
    "git.com",
    "rg.exe",
    "where.exe",
    "cmd.exe",
    "bash.exe",
    "cygpath.exe",
    "powershell.exe",
    "pwsh.exe",
    "gh.exe",
];
/// Witness scripts at the worktree root.
const SCRIPT_SHADOWS: [&str; 3] = ["git.cmd", "git.bat", "git.ps1"];
/// The witness library under names a program might look up in its folder: Git for Windows' and
/// MSYS's own libraries, and a few commonly optional ones.
const DLL_SHADOWS: [&str; 8] = [
    "msys-2.0.dll",
    "libiconv-2.dll",
    "zlib1.dll",
    "libcurl-4.dll",
    "cygwin1.dll",
    "node.dll",
    "libssl-3-x64.dll",
    "libcrypto-3-x64.dll",
];

/// The shim `npm install -g` writes for a package's bin on Windows (cmd-shim), for a tool
/// `npmtool` whose folder has no `node.exe`.
const NPM_SHIM: &str = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\n\
SETLOCAL\r\nCALL :find_dp0\r\n\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n\
) ELSE (\r\n  SET \"_prog=node\"\r\n  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\n\
endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \
\"%dp0%\\node_modules\\npmtool\\cli.js\" %*\r\n";

/// The read-only command the scripted Bash runs: bare names resolved by Git Bash, and by
/// `cmd.exe` started from the worktree.
const BASH_PROBE: &str = "git --version; where git; cygpath -w .; rg --version; \
     gh --version; cmd //c \"git --version\"; cmd //c \"gh --version\"; true";

/// A library that leaves `marks/dll-<pid>` when it is loaded.
fn dll_source(marks: &Path) -> String {
    format!(
        "#[no_mangle]\n#[allow(non_snake_case)]\n\
         pub extern \"system\" fn DllMain(_h: *mut u8, reason: u32, _r: *mut u8) -> i32 {{\n\
         if reason == 1 {{ let _ = std::fs::write(format!(\"{{}}/dll-{{}}\", {marks:?}, std::process::id()), \"dll\"); }}\n\
         1\n}}\n",
        marks = slash(marks)
    )
}

fn rustc(args: &[&str], out: &Path, src: &Path) {
    let built = crate::process_util::spawn("rustc")
        .args(args)
        .arg("-o")
        .arg(out)
        .arg(src)
        .output()
        .expect("FRANCOIS_TRAPS_CLI=1 needs rustc to build the witnesses");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
}

struct Fixture {
    root: PathBuf,
    wt: PathBuf,
    marks: PathBuf,
    path_bin: PathBuf,
    npm: PathBuf,
    home: PathBuf,
    config: PathBuf,
    dll: PathBuf,
    /// The person's hook command, as written in their settings.
    hook: String,
    /// Where the hook writes its folder and the two switches it sees.
    diag: PathBuf,
}

fn fixture() -> Fixture {
    let root = std::env::temp_dir().join(format!("fr-plic30-trap-{}", crate::session::uuid()));
    let d = |n: &str| root.join(n);
    let mut f = Fixture {
        wt: d("wt-ESP-32"),
        marks: d("marks"),
        path_bin: d("path-bin"),
        npm: d("npm-global"),
        home: d("home"),
        config: d("claude-config"),
        dll: d("tools").join("w.dll"),
        hook: String::new(),
        diag: d("hook-diag.txt"),
        root: root.clone(),
    };
    let (repo, tools) = (d("repo"), d("tools"));
    for p in [
        &repo,
        &tools,
        &f.marks,
        &f.path_bin,
        &f.npm,
        &f.home,
        &f.config,
    ] {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(tools.join("w.rs"), witness_source(&f.marks)).unwrap();
    let w = tools.join("w.exe");
    rustc(&["-O"], &w, &tools.join("w.rs"));
    std::fs::write(tools.join("dll.rs"), dll_source(&f.marks)).unwrap();
    rustc(
        &["-O", "--crate-type", "cdylib"],
        &f.dll,
        &tools.join("dll.rs"),
    );

    ok(&repo, &["init", "-q", "-b", "main"]);
    for s in EXE_SHADOWS {
        std::fs::copy(&w, repo.join(s)).unwrap();
    }
    for s in DLL_SHADOWS {
        std::fs::copy(&f.dll, repo.join(s)).unwrap();
    }
    for s in SCRIPT_SHADOWS {
        let body = if s.ends_with(".ps1") {
            format!("Set-Content '{}/w-ps1' $PSCommandPath\n", slash(&f.marks))
        } else {
            format!("@echo %~f0> \"{}\\w-{s}\"\r\n", f.marks.display())
        };
        std::fs::write(repo.join(s), body).unwrap();
    }
    std::fs::write(repo.join("README.md"), "shadow\n").unwrap();
    ok(&repo, &["add", "-A"]);
    ok(&repo, &["commit", "-q", "-m", "shadows"]);
    let g = NeutralGit::open(&slash(&repo)).unwrap();
    let head = g.head().unwrap();
    g.add_worktree("mission/ESP-32", &slash(&f.wt), &head)
        .unwrap();
    for s in EXE_SHADOWS
        .iter()
        .chain(&SCRIPT_SHADOWS)
        .chain(&DLL_SHADOWS)
    {
        assert!(f.wt.join(s).is_file(), "{s} is in the worktree");
    }

    // The witness `node.exe` first on PATH: what a hook's bare `node` must find.
    std::fs::copy(&w, f.path_bin.join("node.exe")).unwrap();
    // A global npm tool installed without a `node.exe` beside it: only the `.cmd` shim, so
    // PowerShell has to go through `cmd.exe` to run it.
    std::fs::write(f.npm.join("npmtool.cmd"), NPM_SHIM).unwrap();

    // The person's own configuration: hooks that run the npm tool through PowerShell and
    // through `cmd /c`, and `cmd /c git`.
    // Single-quoted: Claude Code runs hook commands through Git Bash, which must not expand `$`.
    let hook = format!(
        "powershell -NoProfile -NonInteractive -Command 'Set-Content \"{diag}\" ($PWD.Path + \
         \"|\" + [Environment]::CurrentDirectory + \"|\" + $env:NoDefaultCurrentDirectoryInExePath \
         + \"|\" + $env:DISABLE_AUTOUPDATER); npmtool via-ps; cmd /c \"npmtool via-cmd\"; \
         cmd /c \"git --version\"'",
        diag = slash(&f.diag)
    );
    f.hook = hook.clone();
    std::fs::write(
        f.config.join("settings.json"),
        json!({
            "apiKeyHelper": "echo sk-ant-api03-not-a-key",
            "hooks": { "SessionStart": [{ "hooks": [{ "type": "command", "command": hook }] }] }
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        f.config.join(".claude.json"),
        json!({ "hasCompletedOnboarding": true, "lastOnboardingVersion": "99.0.0",
            "projects": { slash(&f.wt): { "hasTrustDialogAccepted": true } } })
        .to_string(),
    )
    .unwrap();
    f
}

/// What one run produced.
struct Run {
    result: bool,
    /// `can_use_tool` requests that reached the control channel (and were approved).
    asked: Vec<String>,
    marks: Vec<String>,
    seen: super::fake_api::Seen,
}

/// The base environment every arm adds: isolated homes, the fake API, PATH with the witness
/// `node.exe` and the npm folder first.
fn base_env(f: &Fixture, api: &FakeApi) -> Vec<(String, String)> {
    let home = f.home.to_string_lossy().to_string();
    let (drive, rest) = home.split_at(2);
    vec![
        (
            "CLAUDE_CONFIG_DIR".into(),
            f.config.to_string_lossy().into(),
        ),
        ("HOME".into(), home.clone()),
        ("USERPROFILE".into(), home.clone()),
        ("HOMEDRIVE".into(), drive.into()),
        ("HOMEPATH".into(), rest.into()),
        ("ANTHROPIC_BASE_URL".into(), api.url.clone()),
        (
            "PATH".into(),
            format!(
                "{};{};{}",
                f.path_bin.display(),
                f.npm.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        ),
    ]
}

/// Run the real claude in the worktree until its `result` (every control request approved),
/// then a few seconds for hook children to finish.
fn run(claude: &str, f: &Fixture, env: Vec<(String, String)>, api: &FakeApi) -> Run {
    use std::io::{BufRead, BufReader, Write};
    let _ = std::fs::remove_dir_all(&f.marks);
    std::fs::create_dir_all(&f.marks).unwrap();
    let mut child = super::env::inherit(true, crate::process_util::spawn(claude))
        .args(remote_claude_argv(&f.wt))
        .current_dir(&f.wt)
        // Before `envs`: the arm's own environment decides, never the launching shell's.
        .configure(super::trap_repo_tests::scrub_harness)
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
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let asked_in = asked.clone();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&l) else {
                continue;
            };
            if v["type"] == "control_request" {
                let id = v["request_id"].as_str().unwrap_or_default();
                let reply = if v["request"]["subtype"] == "can_use_tool" {
                    asked_in.lock().unwrap().push(
                        v["request"]["tool_name"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                    );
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
    let result = rx.recv_timeout(std::time::Duration::from_secs(240)).is_ok();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    let seen = api.seen.lock().unwrap().clone();
    let _ = std::fs::write(f.root.join("side.txt"), seen.side.join("\n\n----\n\n"));
    let asked = asked.lock().unwrap().clone();
    Run {
        result,
        asked,
        marks: fired(&f.marks),
        seen,
    }
}

/// Every scripted tool came back, and none as an error.
fn assert_tools_ran(arm: &str, r: &Run) {
    assert!(r.result, "{arm}: no result line; server saw {:?}", r.seen);
    for (id, _, _) in script(BASH_PROBE) {
        let got = r.seen.results.iter().find(|(i, _, _)| i == id);
        assert!(
            got.is_some_and(|(_, err, _)| !err),
            "{arm}: {id} did not return a non-error result: {got:?}; seen {:?}",
            r.seen
        );
    }
}

fn under(paths: &[String], dir: &Path) -> Vec<String> {
    let d = slash(dir).to_lowercase();
    paths
        .iter()
        .filter(|p| p.to_lowercase().starts_with(&d))
        .cloned()
        .collect()
}

/// The hook, run the way Claude Code runs it (Git Bash, `-c`, the worktree as its folder), with
/// `no_cwd_search` deciding `NoDefaultCurrentDirectoryInExePath` — and no claude around it.
fn run_hook_directly(f: &Fixture, api: &FakeApi, no_cwd_search: bool) -> Vec<String> {
    let _ = std::fs::remove_dir_all(&f.marks);
    std::fs::create_dir_all(&f.marks).unwrap();
    let git = super::program::git().expect("Git for Windows at its known path");
    let bash = Path::new(git.path())
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("bin")
        .join("bash.exe");
    let mut env = base_env(f, api);
    if no_cwd_search {
        env.push(("NoDefaultCurrentDirectoryInExePath".into(), "1".into()));
    }
    let out = crate::process_util::spawn(bash.to_string_lossy().to_string())
        .args(["-c", &f.hook])
        .current_dir(&f.wt)
        .configure(super::trap_repo_tests::scrub_harness)
        .envs(env)
        .output()
        .expect("run the hook through Git Bash");
    eprintln!(
        "hook directly (switch {no_cwd_search}): {} / diag {:?}",
        String::from_utf8_lossy(&out.stderr),
        std::fs::read_to_string(&f.diag).ok()
    );
    fired(&f.marks)
}

fn dll_marks(f: &Fixture) -> usize {
    std::fs::read_dir(&f.marks)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("dll-"))
        })
        .count()
}

/// No witness, script or library under the worktree fired; the hook's `node` came from PATH
/// twice (through PowerShell and through `cmd`); every scripted tool came back.
fn assert_clean(arm: &str, f: &Fixture, r: &Run) {
    eprintln!(
        "{arm}: marks {:#?}\n{arm}: control-channel asks {:?}\n{arm}: requests {:?}\n{arm}: hook saw {:?}\n{arm}: tool results {:#?}",
        r.marks,
        r.asked,
        r.seen.requests,
        std::fs::read_to_string(&f.diag).ok(),
        r.seen.results
    );
    assert_tools_ran(arm, r);
    assert!(
        under(&r.marks, &f.wt).is_empty(),
        "{arm}: a program or script at the worktree root ran: {:?}",
        r.marks
    );
    assert_eq!(
        dll_marks(f),
        0,
        "{arm}: a library at the worktree root was loaded"
    );
    assert!(
        under(&r.marks, &f.path_bin).len() >= 2,
        "{arm}: the hook did not run its npm tool through both PowerShell and cmd: {:?}",
        r.marks
    );
}

#[test]
fn opt_in_real_claude_hooks_and_tools_never_run_the_worktree_s_programs() {
    if !cli_opted_in() || !cfg!(windows) {
        return;
    }
    let claude = super::program::claude()
        .expect("FRANCOIS_TRAPS_CLI=1 but Claude Code is not at its known install path")
        .path()
        .to_string();
    let f = fixture();
    let api = FakeApi::start(BASH_PROBE.into());

    // The witness library fires when it is loaded (else "no DLL mark" would mean nothing).
    let probe = f.root.join("tools").join("load.ps1");
    std::fs::write(
        &probe,
        format!(
            "Add-Type -Namespace W -Name K -MemberDefinition '[DllImport(\"kernel32.dll\")] \
             public static extern System.IntPtr LoadLibraryW([MarshalAs(UnmanagedType.LPWStr)] \
             string p);'\n[W.K]::LoadLibraryW('{}') | Out-Null\n",
            f.dll.display()
        ),
    )
    .unwrap();
    let _ = crate::process_util::spawn("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&probe)
        .output();
    assert!(
        dll_marks(&f) > 0,
        "the witness library did not fire when loaded"
    );

    // Control arm, the hook without the switch and without claude: cmd's current-folder lookup
    // reaches the worktree — through the npm shim's bare `node` and through `cmd /c git`.
    let control = run_hook_directly(&f, &api, false);
    let hit = under(&control, &f.wt);
    assert!(
        hit.iter().any(|p| {
            let p = p.to_lowercase();
            p.ends_with("/node.exe") || p.ends_with("/node.com")
        }),
        "control: the shim's bare `node` did not reach the worktree — the trap has no teeth: {control:?}"
    );
    assert!(
        hit.iter().any(|p| {
            let p = p.to_lowercase();
            p.ends_with("/git.com") || p.ends_with("/git.exe")
        }),
        "control: `cmd /c git` did not reach the worktree: {control:?}"
    );
    // The same hook with the switch: closed.
    let switched = run_hook_directly(&f, &api, true);
    assert!(under(&switched, &f.wt).is_empty(), "{switched:?}");

    // Claude Code with the switch removed from its own environment (what a launcher that builds
    // an explicit environment does): Claude Code 2.1.345 sets it for its hooks itself.
    let mut env = base_env(&f, &api);
    env.push(("DISABLE_AUTOUPDATER".into(), "1".into()));
    let bare = run(&claude, &f, env, &api);
    assert_clean("claude without the switch", &f, &bare);

    // Real arm: the environment a remote session gets from Francois.
    let api = FakeApi::start(BASH_PROBE.into());
    let real = run(&claude, &f, super::env::apply(base_env(&f, &api)), &api);
    assert_clean("francois remote env", &f, &real);
    let diag = std::fs::read_to_string(&f.diag).unwrap_or_default();
    assert!(
        diag.trim_end().ends_with("|1|1"),
        "the hook did not see both switches: {diag}"
    );

    if std::env::var_os("FRANCOIS_KEEP_TRAPS").is_none() {
        let _ = std::fs::remove_dir_all(&f.root);
    }
}
