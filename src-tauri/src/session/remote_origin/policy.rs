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

/// The tools a remote session may run on (spec: "an agent among three"). Every other runtime —
/// an OpenAI-compatible endpoint, Gemini, a retired Pi — is refused `unsupported`.
pub(crate) fn supported(runtime: AgentRuntime) -> bool {
    matches!(
        runtime,
        AgentRuntime::ClaudeCode | AgentRuntime::Codex | AgentRuntime::Grok
    )
}

/// The modes a person may widen a remote session to, locally, per tool. Never `auto`,
/// `acceptEdits` or `bypassPermissions` (invariant 7).
///
/// * Claude: `default` asks before every edit and every command — the card is the gate.
/// * Codex: `default` is still the `read-only` sandbox (`codex::args::sandbox_for`).
/// * Grok: `default` is the `workspace` sandbox. **OPEN (R3)**: write mode stays forbidden for a
///   remote session until MI-6 proves Grok's sandbox is enforced on this OS, so Grok keeps
///   `plan` only. Change it here once MI-6 has delivered.
pub(crate) fn allowed_modes(runtime: AgentRuntime) -> &'static [&'static str] {
    match runtime {
        AgentRuntime::ClaudeCode | AgentRuntime::Codex => &["plan", "default"],
        AgentRuntime::Grok => &["plan"],
        _ => &[],
    }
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
    let mut args: Vec<String> = neutralize::for_tool(runtime)
        .claude_args
        .iter()
        .map(|a| a.to_string())
        .collect();
    args.extend(allowlisted_extra_args(extra_args));
    *extra_args = args;
}

/// [`enforce_fields`] on a turn's snapshot, plus `allowGit` off.
pub(crate) fn enforce_turn(ctx: &mut TurnContext, runtime: AgentRuntime) {
    enforce_fields(
        runtime,
        &mut ctx.permission_mode,
        &mut ctx.system_prompt,
        &mut ctx.extra_args,
    );
    ctx.allow_git = false;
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
}
