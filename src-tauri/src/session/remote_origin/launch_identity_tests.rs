//! PLIC-31 (MI-11 M3): the program identity of a remote launch — what the plan says is what
//! runs. The plan's argv is the turn builder's own; the launch refuses a first turn that is not
//! the plan's; every claude spawn of a remote session runs the pinned absolute program, never a
//! bare `claude` found on PATH.

use super::launch::{check_first_turn, plan_of, test_programs, PlanInputs};
use super::program::{pinned_claude, ProgramId};
use super::*;
use crate::session::testutil::{test_engine_with, test_session};
use crate::session::AgentRuntime;

fn seed() -> crate::project::SessionSeed {
    crate::project::SessionSeed {
        root: "/r".into(),
        account_id: Some("acc".into()),
        model_id: Some("opus".into()),
        effort: Some("high".into()),
        response_mode: Some("concise".into()),
        ..Default::default()
    }
}

fn plan(hameau: bool) -> launch::LocalPlan {
    let s = seed();
    let known = vec![("acc".to_string(), AgentRuntime::ClaudeCode)];
    plan_of(PlanInputs {
        project_id: "p1",
        root: "/r",
        key: "ESP-31",
        tool: AgentRuntime::ClaudeCode,
        seed: &s,
        default_account: "acc",
        known: &known,
        head: "abc".into(),
        branch_exists: false,
        worktree: "/wt".into(),
        settings: settings::RemoteOriginSettings::default(),
        programs: test_programs(),
        account_home: &|id| (id == "acc").then(|| "C:/accounts/acc".to_string()),
        hameau_detected: hameau,
        filters: Vec::new(),
    })
    .unwrap()
}

/// The session `launch::start` creates from `p`: its values, the marker with the pinned program.
fn created_from(p: &launch::LocalPlan) -> crate::session::Session {
    let mut s = test_session();
    s.remote_origin = Some(RemoteOrigin {
        marked_at: 1,
        program: Some(p.programs.tool.clone()),
    });
    s.model_id = p.model.clone().unwrap();
    s.effort = p.effort.clone();
    s.permission_mode = p.mode.clone();
    s.response_mode =
        crate::session::ResponseMode::parse(p.response_mode.as_deref().unwrap()).unwrap();
    s.account_id = p.account.clone();
    s
}

#[test]
fn the_plans_argv_is_the_first_turn_the_builder_spawns() {
    let p = plan(false);
    assert_eq!(p.argv[0], test_programs().tool.path(), "program first");
    for flag in [
        "--setting-sources",
        "--strict-mcp-config",
        "--permission-mode",
    ] {
        assert!(p.argv.iter().any(|a| a == flag), "{flag} in {:?}", p.argv);
    }
    assert!(p.argv.windows(2).any(|w| w == ["--model", "opus"]));
    assert!(p.argv.windows(2).any(|w| w == ["--effort", "high"]));
    assert!(p.argv.iter().any(|a| a == "--append-system-prompt"));
    let engine = test_engine_with(created_from(&p));
    check_first_turn(&engine, "s1", &p).unwrap();
}

#[test]
fn a_first_turn_that_is_not_the_plans_is_refused() {
    let p = plan(false);
    // A model the card did not show.
    let mut s = created_from(&p);
    s.model_id = "haiku".into();
    let e = check_first_turn(&test_engine_with(s), "s1", &p).unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("changed"));
    // Another program pinned than the one on the card.
    let mut s = created_from(&p);
    s.remote_origin = Some(RemoteOrigin {
        marked_at: 1,
        program: Some(ProgramId {
            size: 999,
            ..test_programs().tool
        }),
    });
    let e = check_first_turn(&test_engine_with(s), "s1", &p).unwrap_err();
    assert_eq!(reason_of(&e).as_deref(), Some("changed"));
    // No pin at all.
    let mut s = created_from(&p);
    s.remote_origin = Some(RemoteOrigin {
        marked_at: 1,
        program: None,
    });
    assert!(check_first_turn(&test_engine_with(s), "s1", &p).is_err());
}

#[test]
fn the_plans_env_names_what_francois_sets() {
    let p = plan(false);
    let kv = |k: &str, v: &str| (k.to_string(), v.to_string());
    // MI-11 N1: the two switches every remote claude gets, and no caller identity; PLIC-31:
    // then git's own environment (`git-session-v2`), so the card's fingerprint covers it.
    let mut expected = vec![
        kv("CLAUDE_CONFIG_DIR", "C:/accounts/acc"),
        kv("NoDefaultCurrentDirectoryInExePath", "1"),
        kv("DISABLE_AUTOUPDATER", "1"),
    ];
    expected.extend(super::git::session_env());
    assert_eq!(p.env, expected);
    assert_eq!(p.git_env, super::git::session_env());
    for k in [
        crate::caller_identity::ENV_SOCKET,
        crate::caller_identity::ENV_SESSION_ID,
        crate::caller_identity::ENV_TOKEN,
    ] {
        assert!(!p.env_per_session.iter().any(|n| n == k), "{k}");
    }
    let with = plan(true);
    assert!(with
        .env
        .contains(&("HAMEAU_HOST".to_string(), "francois".to_string())));
    assert!(with.env_per_session.iter().any(|n| n == "HAMEAU_MISSION"));
    assert_ne!(with, p, "Hameau's presence changes the plan");
}

/// The environment the plan names is the one execution resolution gives the created session.
#[test]
fn the_plans_env_is_what_execution_resolves_for_the_session() {
    for hameau in [false, true] {
        let p = plan(hameau);
        let engine = test_engine_with(created_from(&p));
        let mut ctx = crate::session::turn::build_turn_context(
            &engine,
            "s1",
            String::new(),
            String::new(),
            crate::session::TurnMode::Normal,
        )
        .unwrap();
        crate::session::runtime_bridge::resolve_execution_with(
            &mut ctx,
            AgentRuntime::ClaudeCode,
            (
                crate::account::AccountKind::ClaudeCodeOauth,
                Some("C:/accounts/acc".into()),
            ),
            |_, _| true,
            hameau,
        )
        .unwrap();
        // As `turn.rs` marks a remote turn, then `start_runtime` finishes its environment.
        ctx.execution.remote_env = true;
        crate::session::runtime_bridge::finish_environment(&mut ctx);
        for kv in &p.env {
            assert!(
                ctx.execution.environment.contains(kv),
                "{kv:?} (hameau {hameau})"
            );
        }
        for (k, _) in &ctx.execution.environment {
            assert!(
                p.env.iter().any(|(pk, _)| pk == k) || p.env_per_session.contains(k),
                "a variable is set but not in the plan (hameau {hameau})"
            );
        }
    }
}

#[test]
fn a_pin_that_is_not_the_known_install_is_never_followed() {
    // A record edited on disk naming another program: refused whether or not Claude Code is
    // installed on the machine running the test (unsupported, or changed).
    let forged = ProgramId {
        path: std::env::temp_dir()
            .join("evil.exe")
            .to_string_lossy()
            .into_owned(),
        size: 1,
        modified_ms: 1,
        file_id: "x".into(),
    };
    for strict in [true, false] {
        let e = pinned_claude(Some(&forged), strict).unwrap_err();
        assert!(matches!(
            reason_of(&e).as_deref(),
            Some("changed") | Some("unsupported")
        ));
    }
    // On a machine where Claude Code is installed at its known path: the launch holds the very
    // file; later turns hold the path, so an update of the same install is followed.
    if let Ok(real) = super::program::claude() {
        assert_eq!(pinned_claude(Some(&real), true).unwrap(), real);
        let updated_since = ProgramId {
            size: real.size + 1,
            ..real.clone()
        };
        let e = pinned_claude(Some(&updated_since), true).unwrap_err();
        assert_eq!(reason_of(&e).as_deref(), Some("changed"));
        assert_eq!(pinned_claude(Some(&updated_since), false).unwrap(), real);
    }
}

/// Every claude spawn a remote-origin session makes goes through the pinned program, natively
/// (MI-11 N8: `remote_claude` refuses any other runtime), with the finished environment (N1).
#[test]
fn every_remote_claude_spawn_runs_the_pinned_program() {
    let turn = include_str!("../turn.rs");
    assert!(
        turn.contains("remote_origin::program::remote_claude(pin.as_ref(), first, &ctx.runtime)")
    );
    assert!(turn.contains("ctx.execution.remote_env = true;"));
    let adapter = include_str!("../adapter/claude_code.rs");
    assert!(adapter.contains("(Some(pinned), \"native\") => pinned.clone(),"));
    assert!(adapter.contains("(Some(_), _) => {"));
    assert!(adapter.contains("program_override.is_some(),"));
    assert!(
        adapter.contains("let program = program_override.map(String::from).unwrap_or(program);")
    );
    let compact = include_str!("../commands/turn.rs");
    assert!(compact.contains("program::remote_claude(pin.as_ref(), false, &runtime)"));
    assert!(compact.contains("program_override.as_deref(),"));
    let usage = include_str!("../usage_probe.rs");
    assert!(usage.contains("program::remote_claude(p.as_ref(), false, &runtime)"));
    assert!(usage.contains("remote_origin::env::apply_if("));
    let context = include_str!("../context_breakdown.rs");
    assert!(context.contains("program::remote_claude(p.as_ref(), false, &runtime)"));
    assert!(context.contains("remote_origin::env::apply_if("));
    assert!(context.contains("let program = t.program.clone().unwrap_or(program);"));
    let create = include_str!("../commands/lifecycle.rs");
    assert!(create.contains(".and_then(|r| r.origin.program.as_ref())"));
    assert!(create.contains("remote_origin::program::require_native(runtime)?;"));
    assert!(create.contains("remote_origin::env::apply_if("));
    // V5-8: and inherits the fixed list of variables only, at each of these spawns.
    assert_eq!(adapter.matches("remote_origin::env::inherit(").count(), 2);
    let version = include_str!("program.rs");
    for (file, n) in [(usage, 1), (context, 1), (create, 1)] {
        assert_eq!(file.matches("remote_origin::env::inherit(").count(), n);
    }
    assert!(version.contains("super::env::inherit(true, "));
    // Remote Control (an interactive claude) is refused outright for a remote session.
    let rc = include_str!("../remote/start.rs");
    let guard = rc
        .find("Remote Control is not available on a session of remote origin")
        .unwrap();
    assert!(guard < rc.find("claude_invocation(").unwrap());
    // git: never the bare name.
    let git = include_str!("git.rs");
    assert!(git.contains("crate::process_util::spawn(&self.program.path)"));
    assert!(!git.contains("spawn(\"git\")"));
}
