//! The permission ceiling and the argv a remote-origin session may carry (invariant 7).
//!
//! Three layers, so that no single missed path widens a session:
//! 1. **creation** — [`clamp_create`] rewrites what the project/profile seed would set;
//! 2. **every change** — [`check_change`] refuses a mode above the ceiling or `allowGit`;
//! 3. **every spawn** — [`enforce_turn`] / [`enforce_fields`] clamp what reaches the adapter,
//!    whatever the stored session says (a record edited on disk included).

use super::{neutralize, Refusal};
use crate::ipc::AppError;
use crate::session::application::TurnContext;
use crate::session::AgentRuntime;

/// The mode every remote session starts in: Claude `plan`, and a read-only sandbox for Codex
/// (`sandbox_for("plan")`) and Grok (`Sandbox::ReadOnly`).
pub(crate) const INITIAL_MODE: &str = "plan";

/// One of the spec's three tools ([`neutralize::RemoteOriginProfile::supported`]).
pub(crate) fn supported(runtime: AgentRuntime) -> bool {
    neutralize::for_tool(runtime).supported
}

/// The modes a person may widen a remote session to, locally, per tool — the table in
/// [`neutralize`]. Never `auto`, `acceptEdits` or `bypassPermissions` (invariant 7).
pub(crate) fn allowed_modes(runtime: AgentRuntime) -> &'static [&'static str] {
    neutralize::for_tool(runtime).allowed_modes
}

/// `mode` when the tool's remote ceiling allows it, [`INITIAL_MODE`] otherwise.
pub(crate) fn clamp_mode(runtime: AgentRuntime, mode: &str) -> &'static str {
    allowed_modes(runtime)
        .iter()
        .copied()
        .find(|m| *m == mode)
        .unwrap_or(INITIAL_MODE)
}

/// **Allow-list** of profile `extraArgs` tokens a remote session keeps (the ticket's "liste
/// blanche, au moins pour les sessions distantes"). Empty: the spec says profile `extraArgs` are
/// ignored. A `--flag=value` token matches on its flag. Only the policy's own neutralisation
/// arguments ([`neutralize::for_tool`]) ride a remote turn.
///
/// Ordinary sessions keep the deny-list of `profiles::parse` — switching them to an allow-list
/// is left for discussion (ticket: « À discuter pour les autres »).
pub(crate) const EXTRA_ARGS_ALLOWLIST: &[&str] = &[];

/// The tokens of `extra_args` the allow-list keeps, in order.
pub(crate) fn allowlisted_extra_args(extra_args: &[String]) -> Vec<String> {
    extra_args
        .iter()
        .filter(|t| {
            let flag = t.split('=').next().unwrap_or(t);
            EXTRA_ARGS_ALLOWLIST.contains(&flag)
        })
        .cloned()
        .collect()
}

/// What `create_session_impl` would otherwise take from the project seed or the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CreateKnobs {
    pub permission_mode: Option<String>,
    pub allow_git: Option<bool>,
    pub system_prompt: Option<String>,
    pub extra_args: Option<Vec<String>>,
    pub profile_id: Option<String>,
}

/// Creation: read-only mode, no `allowGit`, no profile (its system prompt and `extraArgs` go
/// with it), whatever was asked.
pub(crate) fn clamp_create(_asked: CreateKnobs) -> CreateKnobs {
    CreateKnobs {
        permission_mode: Some(INITIAL_MODE.to_string()),
        allow_git: Some(false),
        system_prompt: None,
        extra_args: Some(Vec::new()),
        profile_id: None,
    }
}

/// A change on a remote session: a mode outside [`allowed_modes`] or `allowGit: true` is refused.
/// `allowGit: false` and every other key pass.
pub(crate) fn check_change(
    runtime: AgentRuntime,
    permission_mode: Option<&str>,
    allow_git: Option<bool>,
) -> Result<(), AppError> {
    if let Some(mode) = permission_mode {
        if !allowed_modes(runtime).contains(&mode) {
            return Err(Refusal::Mode.error(format!(
                "a session of remote origin cannot use the {mode} permission mode"
            )));
        }
    }
    if allow_git == Some(true) {
        return Err(
            Refusal::AllowGit.error("a session of remote origin cannot auto-approve git commands")
        );
    }
    Ok(())
}

/// The spawn-time clamp over the four values every runtime reads: the mode, the profile system
/// prompt, the extra argv (replaced by the tool's neutralisation plus the allow-listed tokens)
/// and `allowGit`. Idempotent: the neutralisation tokens are not on the allow-list, so a second
/// pass rebuilds the same argv.
pub(crate) fn enforce_fields(
    runtime: AgentRuntime,
    permission_mode: &mut String,
    system_prompt: &mut Option<String>,
    extra_args: &mut Vec<String>,
) {
    *permission_mode = clamp_mode(runtime, permission_mode).to_string();
    *system_prompt = None;
    let profile = neutralize::for_tool(runtime);
    let mut args: Vec<String> = profile.claude_args.iter().map(|a| a.to_string()).collect();
    // A mode the argv builder leaves implicit (Claude's `default`) would inherit the person's
    // `permissions.defaultMode` — which may be `bypassPermissions`. State it.
    if let Some(pin) = profile
        .explicit_mode
        .iter()
        .find(|(mode, _)| *mode == permission_mode.as_str())
    {
        args.extend(pin.1.iter().map(|a| a.to_string()));
    }
    args.extend(allowlisted_extra_args(extra_args));
    *extra_args = args;
}

/// Extra argv for a Claude side-spawn of a session in its cwd (the context-breakdown and usage
/// probes): the ceiling and the neutralisation when the session is of remote origin, nothing
/// otherwise.
pub(crate) fn claude_side_args(remote: bool) -> Vec<String> {
    if !remote {
        return Vec::new();
    }
    let mut args = vec!["--permission-mode".to_string(), INITIAL_MODE.to_string()];
    args.extend(
        neutralize::for_tool(AgentRuntime::ClaudeCode)
            .claude_args
            .iter()
            .map(|a| a.to_string()),
    );
    args
}

/// PLIC-30 (MI-10), MI-6 *What MI-9 must apply*: a remote-origin session never records folder
/// trust (`hasTrustDialogAccepted` in `.claude.json` — keyed on the **main** repository root for a
/// linked worktree, so it would outlive the mission and widen every later session there) nor an
/// MCP approval (`.claude.json`, `.claude/settings.local.json`). Every writer of those stores that
/// takes a session id asks this first; an unknown session passes (the caller answers
/// `SESSION_NOT_FOUND` itself).
pub(crate) fn consent_guard(
    engine: &crate::session::Engine,
    session_id: &str,
) -> Result<(), AppError> {
    match engine.with_session(session_id, |s| s.remote_origin.is_some()) {
        Some(true) => Err(Refusal::Consent
            .error("a session of remote origin never records folder trust or an MCP approval")),
        _ => Ok(()),
    }
}

/// PLIC-31 (S1): a remote-origin session never records a permission rule (*Always allow* /
/// *Always deny*): every command asks, one decision at a time. An unknown session passes.
pub(crate) fn rule_guard(
    engine: &crate::session::Engine,
    session_id: &str,
) -> Result<(), AppError> {
    match engine.with_session(session_id, |s| s.remote_origin.is_some()) {
        Some(true) => {
            Err(Refusal::Consent
                .error("a session of remote origin never records a permission rule"))
        }
        _ => Ok(()),
    }
}

/// `true` for a session of remote origin. Readers that would otherwise offer a consent the
/// guard above refuses (the trust banner, the MCP approval row) show nothing for it.
pub(crate) fn is_remote(engine: &crate::session::Engine, session_id: &str) -> bool {
    engine
        .with_session(session_id, |s| s.remote_origin.is_some())
        .unwrap_or(false)
}

/// [`enforce_fields`] on a turn's snapshot, plus `allowGit` and the orchestrator grammar off,
/// and the snapshot flagged remote (its environment, and no automatic answer on its control
/// channel — PLIC-31 S1).
pub(crate) fn enforce_turn(ctx: &mut TurnContext, runtime: AgentRuntime) {
    enforce_fields(
        runtime,
        &mut ctx.permission_mode,
        &mut ctx.system_prompt,
        &mut ctx.extra_args,
    );
    ctx.allow_git = false;
    ctx.orchestrator = false;
    ctx.execution.remote_env = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::remote_origin::reason_of;

    const ALL_MODES: [&str; 5] = [
        "default",
        "plan",
        "acceptEdits",
        "auto",
        "bypassPermissions",
    ];
    const TOOLS: [AgentRuntime; 3] = [
        AgentRuntime::ClaudeCode,
        AgentRuntime::Codex,
        AgentRuntime::Grok,
    ];

    #[test]
    fn the_ceiling_never_includes_a_forbidden_mode() {
        for rt in TOOLS {
            for m in ["auto", "acceptEdits", "bypassPermissions"] {
                assert!(!allowed_modes(rt).contains(&m), "{rt:?} {m}");
                assert_eq!(clamp_mode(rt, m), "plan");
            }
            assert!(allowed_modes(rt).contains(&INITIAL_MODE));
        }
    }

    #[test]
    fn grok_cannot_be_widened_to_its_workspace_sandbox() {
        assert_eq!(clamp_mode(AgentRuntime::Grok, "default"), "plan");
        assert_eq!(clamp_mode(AgentRuntime::ClaudeCode, "default"), "default");
        assert_eq!(clamp_mode(AgentRuntime::Codex, "default"), "default");
    }

    #[test]
    fn an_unknown_mode_clamps_to_plan() {
        for rt in TOOLS {
            assert_eq!(clamp_mode(rt, "yolo"), "plan");
            assert_eq!(clamp_mode(rt, ""), "plan");
            assert_eq!(clamp_mode(rt, "BYPASSPERMISSIONS"), "plan");
        }
    }

    #[test]
    fn only_the_three_tools_are_supported() {
        for rt in TOOLS {
            assert!(supported(rt));
        }
        for rt in [
            AgentRuntime::Francois,
            AgentRuntime::Gemini,
            AgentRuntime::Pi,
        ] {
            assert!(!supported(rt), "{rt:?}");
            for m in ALL_MODES {
                assert_eq!(clamp_mode(rt, m), "plan");
            }
        }
    }

    #[test]
    fn creation_drops_the_seed_whatever_it_asked() {
        let asked = CreateKnobs {
            permission_mode: Some("bypassPermissions".into()),
            allow_git: Some(true),
            system_prompt: Some("you are root".into()),
            extra_args: Some(vec!["--add-dir".into(), "/".into()]),
            profile_id: Some("p1".into()),
        };
        assert_eq!(
            clamp_create(asked),
            CreateKnobs {
                permission_mode: Some("plan".into()),
                allow_git: Some(false),
                system_prompt: None,
                extra_args: Some(vec![]),
                profile_id: None,
            }
        );
    }

    #[test]
    fn a_change_above_the_ceiling_is_refused() {
        for rt in TOOLS {
            for m in ["auto", "acceptEdits", "bypassPermissions", "nonsense"] {
                let e = check_change(rt, Some(m), None).unwrap_err();
                assert_eq!(reason_of(&e).as_deref(), Some("mode"), "{rt:?} {m}");
            }
            assert!(check_change(rt, Some("plan"), None).is_ok());
        }
        assert!(check_change(AgentRuntime::ClaudeCode, Some("default"), None).is_ok());
        assert!(check_change(AgentRuntime::Grok, Some("default"), None).is_err());
    }

    #[test]
    fn allow_git_on_is_refused_and_off_passes() {
        let e = check_change(AgentRuntime::ClaudeCode, None, Some(true)).unwrap_err();
        assert_eq!(reason_of(&e).as_deref(), Some("allowGit"));
        assert!(check_change(AgentRuntime::ClaudeCode, None, Some(false)).is_ok());
        assert!(check_change(AgentRuntime::ClaudeCode, None, None).is_ok());
    }

    #[test]
    fn the_allowlist_keeps_nothing_today() {
        let args: Vec<String> = [
            "--settings",
            "{}",
            "--mcp-config",
            "x.json",
            "--add-dir=/",
            "--dangerously-skip-permissions",
            "--verbose",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert!(allowlisted_extra_args(&args).is_empty());
    }

    #[test]
    fn enforce_fields_replaces_the_argv_with_the_neutralisation_and_is_idempotent() {
        let mut mode = "bypassPermissions".to_string();
        let mut sp = Some("evil".to_string());
        let mut args = vec!["--settings".to_string(), "{\"hooks\":{}}".to_string()];
        enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
        assert_eq!(mode, "plan");
        assert_eq!(sp, None);
        let once = args.clone();
        assert_eq!(
            once,
            neutralize::for_tool(AgentRuntime::ClaudeCode)
                .claude_args
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        );
        enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
        assert_eq!(args, once);
    }

    #[test]
    fn claudes_default_is_stated_never_inherited() {
        let (mut mode, mut sp, mut args) = ("default".to_string(), None, Vec::new());
        enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
        assert!(args
            .windows(2)
            .any(|w| w == ["--permission-mode", "default"]));
        let once = args.clone();
        enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
        assert_eq!(args, once);
        let (mut mode, mut args) = ("plan".to_string(), Vec::new());
        enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
        assert!(!args.iter().any(|a| a == "--permission-mode"));
    }

    #[test]
    fn side_spawns_get_the_ceiling_only_when_remote() {
        assert!(claude_side_args(false).is_empty());
        let a = claude_side_args(true);
        assert!(a.windows(2).any(|w| w == ["--permission-mode", "plan"]));
        assert!(a.windows(2).any(|w| w == ["--setting-sources", "user"]));
        assert!(a.iter().any(|x| x == "--strict-mcp-config"));
        // PLIC-31 (S1): the probes carry the same "every command asks" settings as the turns.
        assert!(a
            .windows(2)
            .any(|w| w == ["--settings", neutralize::CLAUDE_SETTINGS]));
    }

    /// PLIC-31 (S1): every remote turn of Claude Code carries the launcher's own `--settings` —
    /// `ask` on every tool that runs a command, `deny` on the worktree switchers — exactly once
    /// (the CLI keeps only the last `--settings`), in both allowed modes.
    #[test]
    fn every_remote_claude_turn_asks_before_any_command() {
        for start in ["plan", "default", "bypassPermissions", "auto"] {
            let (mut mode, mut sp, mut args) = (
                start.to_string(),
                None,
                vec!["--settings".to_string(), "{}".to_string()],
            );
            enforce_fields(AgentRuntime::ClaudeCode, &mut mode, &mut sp, &mut args);
            let at: Vec<usize> = (0..args.len())
                .filter(|i| args[*i] == "--settings")
                .collect();
            assert_eq!(at.len(), 1, "{start}: {args:?}");
            assert_eq!(args[at[0] + 1], neutralize::CLAUDE_SETTINGS, "{start}");
        }
    }

    /// PLIC-31 (S1): the turn snapshot of a remote session can answer nothing by itself — no
    /// `allowGit`, no orchestrator grammar — and it is flagged remote for the control channel.
    #[test]
    fn a_remote_turn_snapshot_carries_no_automatic_answer() {
        let mut s = crate::session::remote_origin::acceptance_tests::tampered_remote(
            AgentRuntime::ClaudeCode,
        );
        s.allow_git = true;
        s.orchestrator = Some(crate::orchestrator::OrchestratorMarker { scope: vec![] });
        let engine = crate::session::testutil::test_engine_with(s);
        let ctx = crate::session::turn::build_turn_context(
            &engine,
            "s1",
            "b".into(),
            "t".into(),
            crate::session::TurnMode::Normal,
        )
        .unwrap();
        assert!(!ctx.allow_git);
        assert!(!ctx.orchestrator);
        assert!(ctx.execution.remote_env);
    }

    /// PLIC-31 (S1): a resumed turn (`--resume`, a session reopened after a restart) carries the
    /// launcher's settings exactly like the first.
    #[test]
    fn a_resumed_remote_turn_still_asks_before_any_command() {
        let mut s = crate::session::remote_origin::acceptance_tests::tampered_remote(
            AgentRuntime::ClaudeCode,
        );
        s.claude_session_id = Some("thread-1".into());
        let engine = crate::session::testutil::test_engine_with(s);
        let ctx = crate::session::turn::build_turn_context(
            &engine,
            "s1",
            "b".into(),
            "t".into(),
            crate::session::TurnMode::Normal,
        )
        .unwrap();
        let args = crate::session::adapter::native_turn_args(&ctx);
        assert!(args.windows(2).any(|w| w == ["--resume", "thread-1"]));
        let settings: Vec<&String> = args
            .windows(2)
            .filter(|w| w[0] == "--settings")
            .map(|w| &w[1])
            .collect();
        assert_eq!(settings, [neutralize::CLAUDE_SETTINGS]);
    }
}
