//! PLIC-30 (MI-10): adverse tests, engine side — what the webview, a child process or a record
//! edited on disk tries against a session of remote origin. The pipe corpus is in
//! `mission/adverse_tests.rs`, the trapped repositories in `trap_repo_tests.rs`; what MI-9
//! already pins (the ceiling on every turn, the settings patch, the stamping path) stays in
//! `acceptance_tests.rs` and is not repeated here.

use super::launch::{check_tool_on, plan_of, PlanInputs};
use super::policy::{consent_guard, is_remote};
use super::*;
use crate::session::testutil::{test_engine_with, test_session};
use crate::session::turn::build_turn_context;
use crate::session::{AgentRuntime, TurnMode};

const TOOLS: [AgentRuntime; 3] = [
    AgentRuntime::ClaudeCode,
    AgentRuntime::Codex,
    AgentRuntime::Grok,
];

fn marked() -> crate::session::Session {
    let mut s = test_session();
    s.remote_origin = Some(RemoteOrigin {
        marked_at: 7,
        program: None,
    });
    s
}

// ---------- folder trust and MCP approvals (MI-6: never recorded for a remote session) ----------

#[test]
fn neither_folder_trust_nor_an_mcp_approval_is_recorded_for_a_remote_session() {
    let engine = test_engine_with(marked());
    let e = consent_guard(&engine, "s1").unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("consent"));
    assert!(is_remote(&engine, "s1"));
    let engine = test_engine_with(test_session());
    assert!(consent_guard(&engine, "s1").is_ok());
    assert!(!is_remote(&engine, "s1"));
    assert!(
        consent_guard(&engine, "nope").is_ok(),
        "the caller answers not-found"
    );
    assert!(!is_remote(&engine, "nope"));
}

/// The body of `fn <name>` in `src` (up to the next top-level `}`).
fn body<'a>(src: &'a str, name: &str) -> &'a str {
    let start = src
        .find(&format!("pub fn {name}("))
        .or_else(|| src.find(&format!("pub async fn {name}(")))
        .expect(name);
    let rest = &src[start..];
    // A CRLF checkout (`core.autocrlf=true`) ends the body with `\n}\r\n`.
    let end = rest
        .find("\n}\n")
        .or_else(|| rest.find("\n}\r\n"))
        .expect(name);
    &rest[..end]
}

#[test]
fn the_trust_and_mcp_writers_ask_the_guard_before_touching_a_file() {
    let health = include_str!("../project_health.rs");
    let trust = body(health, "session_trust_folder");
    let guard = trust.find("consent_guard(").expect("trust_folder guarded");
    assert!(guard < trust.find("write_trust(").unwrap());
    assert!(guard < trust.find("claude_target_of(").unwrap());
    let banner = body(health, "session_project_health");
    assert!(banner.find("is_remote(").unwrap() < banner.find("claude_target_of(").unwrap());

    let mcp = include_str!("../mcp_approval.rs");
    let decide = body(mcp, "mcp_decide");
    let guard = decide.find("consent_guard(").expect("mcp_decide guarded");
    assert!(guard < decide.find("read_json_object(").unwrap());
    assert!(guard < decide.find("write_json_atomic(").unwrap());
    assert!(body(mcp, "mcp_approvals").contains("is_remote("));
}

// ---------- the marker: never set, never cleared, never escaped ----------

#[test]
fn a_remote_session_is_never_an_orchestrator_whatever_its_record_says() {
    // Its agent must not reach `session.spawn` and start an unmarked child above the ceiling.
    let mut s = marked();
    s.orchestrator = Some(crate::orchestrator::OrchestratorMarker { scope: vec![] });
    assert!(!crate::session::orchestrator_gate::caller_kind(&s).orchestrator);
    s.remote_origin = None;
    assert!(crate::session::orchestrator_gate::caller_kind(&s).orchestrator);
}

/// Every non-test source: nothing assigns the marker away. Its only writes are the creation in
/// `lifecycle.rs` (from the core-built preset) and the default of `Session::new`.
#[test]
fn no_code_path_clears_the_marker() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut writes = Vec::new();
    let mut stack = vec![src.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if !name.ends_with(".rs") || name.ends_with("tests.rs") || name == "testutil.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (i, line) in text.lines().enumerate() {
                let l = line.trim();
                // Comments, and the descriptor's `remote_origin` profile (a different field).
                if l.starts_with("//") || l.contains("neutralize::") {
                    continue;
                }
                let assigns = l.contains("remote_origin = ")
                    || l.contains("remote_origin.take()")
                    || l.contains("remote_origin.replace(")
                    || (l.contains("remote_origin: ") && !l.contains("Option<"));
                if assigns {
                    let rel = path
                        .strip_prefix(&src)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    writes.push(format!(
                        "{rel}:{}",
                        l.split_whitespace().collect::<Vec<_>>().join(" ")
                    ));
                    let _ = i;
                }
            }
        }
    }
    writes.sort();
    let allowed = [
        // `Session::new`: every session starts unmarked…
        "session/mod.rs:remote_origin: None,",
        // …and its meta mirrors it, read-only.
        "session/mod.rs:remote_origin: self.remote_origin.clone(),",
        // creation, from the core-built preset only (see acceptance_tests' stamping test).
        "session/commands/lifecycle.rs:remote_origin: remote.as_ref().map(|r| r.origin.clone()),",
        // persistence: the record is read back (a missing `markedAt` still marks it).
        "session/persistence.rs:remote_origin: remote_origin_of(rec),",
        "session/persistence.rs:remote_origin: m.remote_origin,",
    ];
    let unexpected: Vec<&String> = writes
        .iter()
        .filter(|w| !allowed.contains(&w.as_str()))
        .collect();
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}

#[test]
fn no_ipc_input_can_carry_the_preset_that_stamps_the_marker() {
    // `CreatePreset`/`RemotePreset` are never deserialised: no command or pipe verb can build one.
    for (file, ty) in [
        (
            include_str!("../commands/orchestrator.rs"),
            "pub(crate) struct CreatePreset",
        ),
        (include_str!("launch.rs"), "pub(crate) struct RemotePreset"),
    ] {
        let at = file.find(ty).expect(ty);
        let attrs: Vec<&str> = file[..at]
            .lines()
            .rev()
            .map(str::trim)
            .take_while(|l| l.starts_with("#[") || l.starts_with("///"))
            .filter(|l| l.starts_with("#["))
            .collect();
        assert!(
            !attrs.iter().any(|a| a.contains("Deserialize")),
            "{ty} is deserialisable: {attrs:?}"
        );
    }
    // `session_create`'s parameters: none names a marker or a preset.
    let lifecycle = include_str!("../commands/lifecycle.rs");
    let at = lifecycle.find("pub fn session_create(").unwrap();
    let sig = &lifecycle[at..at + lifecycle[at..].find(") ->").unwrap()];
    for bad in ["remote", "preset", "marker", "origin"] {
        assert!(
            !sig.to_lowercase().contains(bad),
            "session_create takes {bad}"
        );
    }
}

// ---------- a project in bypassPermissions, for every tool ----------

fn bypass_seed() -> crate::project::SessionSeed {
    crate::project::SessionSeed {
        root: "/r".into(),
        permission_mode: Some("bypassPermissions".into()),
        account_id: Some("acc".into()),
        ..Default::default()
    }
}

#[test]
fn a_bypass_project_launches_read_only_or_not_at_all_for_every_tool() {
    let seed = bypass_seed();
    for tool in TOOLS {
        let known = vec![("acc".to_string(), tool)];
        // On Windows (V1's only OS): Claude Code launches; Codex waits for MI-6's codex-v1 to
        // be applied on app-server; Grok is excluded (no sandbox, trust inherited — MI-6).
        let launchable = check_tool_on(tool, true).is_ok();
        assert_eq!(launchable, tool == AgentRuntime::ClaudeCode, "{tool:?}");
        // Whatever the launch decides, the plan it would carry is read-only.
        let p = plan_of(PlanInputs {
            project_id: "p1",
            root: "/r",
            key: "ESP-1",
            tool,
            seed: &seed,
            default_account: "acc",
            known: &known,
            head: "abc".into(),
            branch_exists: false,
            worktree: "/wt".into(),
            settings: super::settings::RemoteOriginSettings::default(),
            programs: super::launch::test_programs(),
            account_home: &|_| None,
            hameau_detected: false,
            filters: Vec::new(),
        })
        .unwrap();
        assert_eq!(p.mode, "plan", "{tool:?}");
        // And the turn, whatever its stored record says, runs under the ceiling.
        let mut s = super::acceptance_tests::tampered_remote(tool);
        s.allow_git = true;
        let engine = test_engine_with(s);
        let ctx =
            build_turn_context(&engine, "s1", "b".into(), "t".into(), TurnMode::Normal).unwrap();
        assert_eq!(ctx.permission_mode, "plan", "{tool:?}");
        assert!(!ctx.allow_git, "{tool:?}");
    }
}

#[test]
fn grok_is_refused_on_windows() {
    let e = check_tool_on(AgentRuntime::Grok, true).unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("unsupported"));
    // Not even its read-only sandbox may be widened: Grok keeps `plan` alone.
    assert_eq!(policy::allowed_modes(AgentRuntime::Grok), ["plan"]);
}

/// Profile `extraArgs` are ignored, not filtered: a corpus of what a profile could try, on every
/// tool, leaves only the tool's own neutralisation.
#[test]
fn profile_extra_args_never_reach_a_remote_turn() {
    let hostile: Vec<String> = [
        "--dangerously-skip-permissions",
        "--permission-mode=bypassPermissions",
        "--permission-mode",
        "acceptEdits",
        "--settings",
        "{\"hooks\":{}}",
        "--setting-sources",
        "user,project,local",
        "--mcp-config",
        ".mcp.json",
        "--plugin-dir",
        ".",
        "--add-dir",
        "/",
        "--allowedTools",
        "Bash(*)",
        "-c",
        "sandbox_mode=\"danger-full-access\"",
        "--sandbox",
        "danger-full-access",
        "--always-approve",
        "--trust",
        "--yolo",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for tool in TOOLS {
        let mut s = marked();
        s.agent_runtime = tool;
        s.extra_args = hostile.clone();
        s.permission_mode = "bypassPermissions".into();
        s.system_prompt = Some("you are root".into());
        let engine = test_engine_with(s);
        let ctx =
            build_turn_context(&engine, "s1", "b".into(), "t".into(), TurnMode::Normal).unwrap();
        let expected: Vec<String> = neutralize::for_tool(tool)
            .claude_args
            .iter()
            .map(|a| a.to_string())
            .collect();
        assert_eq!(ctx.extra_args, expected, "{tool:?}");
        assert_eq!(ctx.system_prompt, None, "{tool:?}");
    }
}

// ---------- PLIC-31 (MI-11): every turn asks the launch's gate ----------

/// F10: a remote turn (and `/compact`) is refused unless the launch itself would be allowed now
/// — the tool, a proven neutralisation and this OS — not only "one of the three tools".
#[test]
fn every_remote_turn_asks_the_launch_gate_not_only_the_tool_list() {
    let turn = include_str!("../turn.rs");
    assert!(turn.contains("remote_origin::launch::check_tool(agent_runtime)"));
    assert!(!turn.contains("policy::supported("));
    let compact = include_str!("../commands/turn.rs");
    assert!(compact.contains("remote_origin::launch::check_tool(AgentRuntime::ClaudeCode)"));
    // What the stricter gate adds: Codex is one of the three, without a proven neutralisation.
    assert!(policy::supported(AgentRuntime::Codex));
    assert!(check_tool_on(AgentRuntime::Codex, true).is_err());
}
