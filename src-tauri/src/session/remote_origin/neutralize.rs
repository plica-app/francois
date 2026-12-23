//! **The one place, per tool, that says what a remote-origin session may do**: its permission
//! ceiling and how the repository's settings, hooks and MCP servers are cut (invariants 6 and 7).
//! MI-6 (PLIC-26) establishes the exact neutralisation per tool and OS; these statics are what it
//! adjusts. Each runtime's `ProviderDescriptor.remote_origin` points at one of them, so nothing
//! outside the descriptor names a runtime (the repo's native-boundary rule).
//!
//! A tool whose neutralisation is not established (`verified: false`) is refused `unsupported` at
//! launch ([`super::launch`]) — the spec's rule "a tool for which MI-6 found no reliable way on
//! this OS is refused". The turn-time ceiling ([`super::policy`]) still applies to every tool.

use crate::session::AgentRuntime;

pub(crate) struct RemoteOriginProfile {
    /// MI-6's neutralisation profile id (`claude-code-v1`, `codex-v1`), part of a mission's
    /// fingerprint (PLIC-28) so a change of profile between the card and the launch refuses it.
    pub id: &'static str,
    /// The tool's name on the mission card.
    pub label: &'static str,
    /// Its name in a mission request (`provider`: `claude`, `codex`, `grok`); `None` for a
    /// runtime no mission may name.
    pub mission_provider: Option<&'static str>,
    /// Lines the mission card (PLIC-28) adds under the tool, verbatim — what this tool's
    /// read-only mode does **not** stop.
    pub card_notes: &'static [&'static str],
    /// One of the spec's three tools (Claude Code, Codex, Grok). Any other runtime — an
    /// OpenAI-compatible endpoint, Gemini, a retired Pi — never runs a remote session.
    pub supported: bool,
    /// The modes a person may widen a remote session to, locally. The first is the one it
    /// starts in. Never `auto`, `acceptEdits` or `bypassPermissions` (invariant 7).
    pub allowed_modes: &'static [&'static str],
    /// Claude Code: appended to the turn argv (`claude -p …`). Unused by the other tools, whose
    /// argv is not built from `extraArgs`.
    pub claude_args: &'static [&'static str],
    /// Claude Code: argv that states a mode the turn builder leaves implicit — `default` adds no
    /// `--permission-mode`, so the turn would inherit the person's `permissions.defaultMode`
    /// (possibly `bypassPermissions`).
    pub explicit_mode: &'static [(&'static str, &'static [&'static str])],
    /// `true` once the list is known to stop the repository's settings, hooks and MCP servers.
    pub verified: bool,
}

/// PLIC-31 (S1, decision delegated by Antoine): in a session of remote origin **no command runs
/// without the person's approval**. The Claude Code tools that start a command, inventoried on
/// 2.1.357 (`init` tools list and each tool's own schema): `Bash` (foreground and
/// `run_in_background`), `PowerShell` (present when the person's environment sets
/// `CLAUDE_CODE_USE_POWERSHELL_TOOL`), `Monitor` (a watched command), `Skill` (a skill's
/// `` !`…` `` lines run at load), `Agent` / `Task` (a subagent; `isolation: "worktree"` makes
/// Claude Code itself run git), `Workflow` (subagents again) and `SendMessage` (hands text to
/// another Claude session on this machine, which may run anything). Each is named **whole** —
/// a pattern like `Bash(git *)` is bypassed by `cmd /c git`, `env git`, a variable, an absolute
/// path or a script. A subagent's or a workflow's own Bash asks too (proved), so asking for the
/// spawn is a second gate, not the only one.
///
/// The edit tools (`Edit`, `Write`, `NotebookEdit`) ask too: in `plan`, Claude Code 2.1.357
/// hands a write to a "sensitive" file — the worktree's own `.git` pointer among them — to its
/// classifier instead of refusing it, and a `.git` the agent rewrote would point the next git
/// (Claude Code's own at start-up, Francois's Changes panel) at a git directory of its choice.
/// In `default` the person's own `allow` rules would otherwise skip the question for edits.
///
/// Proved with the real CLI against a fake API whose classifier answers "allow"
/// ([`super::ask_trap_tests`]): the ask reaches the control channel in `plan` and `default`,
/// beats the person's `allow` rules (`Bash`, `Bash(*)`, `Bash(git:*)`), a skill's
/// `allowed-tools`, a user agent's `permissionMode: bypassPermissions` and a user `PreToolUse`
/// hook answering `allow` (the hook still runs); a refusal or no answer runs nothing.
///
/// The lists are the tests' reading of [`CLAUDE_SETTINGS`], which is the value that ships.
#[cfg(test)]
pub(crate) const CLAUDE_ASK: &[&str] = &[
    "Bash",
    "PowerShell",
    "Monitor",
    "Skill",
    "SendMessage",
    "Agent",
    "Task",
    "Workflow",
    "Edit",
    "Write",
    "NotebookEdit",
];

/// Refused outright: `EnterWorktree` creates another worktree (Claude Code runs git) or moves the
/// session into one listed by `git worktree list` — the person's own checkout included, a tree
/// no check of the launch has seen. The mission already has its worktree.
#[cfg(test)]
pub(crate) const CLAUDE_DENY: &[&str] = &["EnterWorktree", "ExitWorktree"];

/// The `--settings` value: `ask` on `CLAUDE_ASK`, `deny` on `CLAUDE_DENY`, nothing else. Supplied by the
/// launcher, never by the repository (`--setting-sources user` keeps the project's files out).
pub(crate) const CLAUDE_SETTINGS: &str = r#"{"permissions":{"ask":["Bash","PowerShell","Monitor","Skill","SendMessage","Agent","Task","Workflow","Edit","Write","NotebookEdit"],"deny":["EnterWorktree","ExitWorktree"]}}"#;

/// The card's line for S1.
const CARD_ASKS: &str = "Every command the agent wants to run, and every file edit, asks for your \
approval first (Bash, PowerShell, monitors, skills, subagents). What you approve runs with your \
rights.";

/// Claude Code, flags checked against the CLI's own `--help` (2.1.345, again 2.1.357):
/// * `--setting-sources user` — the project's `.claude/settings.json` and
///   `.claude/settings.local.json` are not loaded: no repository hooks, `allow` rules,
///   `enabledMcpjsonServers`, plugins or `env`. The person's own `~/.claude` still applies (R4).
/// * `--strict-mcp-config` with no `--mcp-config` — no MCP server at all, `.mcp.json` included
///   (a `-p` run otherwise starts the repository's undecided servers).
///
/// `CLAUDE.md` is still read as text (R1). Candidates for MI-6 to weigh: `--restricted` (also
/// ignores the user's settings and refuses `bypassPermissions`, but removes Bash even after a
/// local widening) and `--safe-mode`.
///
/// * `--settings` [`CLAUDE_SETTINGS`] (PLIC-31, S1) — **every command asks the person**, in
///   `plan` as in `default`. Without it, Claude Code 2.1.357 in `plan` hands a Bash call to its
///   own permission classifier and never asks through the control channel.
///
/// Widening: `default` asks before every edit; commands ask in both modes (S1).
pub(crate) static CLAUDE: RemoteOriginProfile = RemoteOriginProfile {
    id: "claude-code-v2",
    label: "Claude Code",
    mission_provider: Some("claude"),
    card_notes: &[CARD_ASKS],
    supported: true,
    allowed_modes: &["plan", "default"],
    claude_args: &[
        "--setting-sources",
        "user",
        "--strict-mcp-config",
        "--settings",
        CLAUDE_SETTINGS,
    ],
    // `default` is accepted by 2.1.345 (a hidden alias of `manual`) and by older CLIs.
    explicit_mode: &[("default", &["--permission-mode", "default"])],
    verified: true,
};

/// Codex: `plan` and `default` are both the `read-only` sandbox with user-reviewed approvals
/// (`codex::args::sandbox_for`, `native::startup`). The repository's `.codex/` configuration and
/// hooks — **pending MI-6**.
pub(crate) static CODEX: RemoteOriginProfile = RemoteOriginProfile {
    id: "codex-v1",
    label: "Codex",
    mission_provider: Some("codex"),
    // MI-6 matrix: Codex's read-only sandbox is proved for writes, network is not enforced.
    card_notes: &["Network access is not blocked: Codex's read-only sandbox stops writes only."],
    supported: true,
    allowed_modes: &["plan", "default"],
    claude_args: &[],
    explicit_mode: &[],
    verified: false,
};

/// Grok: `plan` is the `read-only` sandbox; `default` would be `workspace`. **OPEN (R3)**: write
/// mode stays forbidden for a remote session until MI-6 proves Grok's sandbox is enforced on this
/// OS, so Grok keeps `plan` only. The repository's `.grok/` configuration, hooks and MCP servers —
/// **pending MI-6**.
pub(crate) static GROK: RemoteOriginProfile = RemoteOriginProfile {
    id: "grok-none",
    label: "Grok",
    mission_provider: Some("grok"),
    card_notes: &[],
    supported: true,
    allowed_modes: &["plan"],
    claude_args: &[],
    explicit_mode: &[],
    verified: false,
};

/// Every other runtime.
pub(crate) static UNSUPPORTED: RemoteOriginProfile = RemoteOriginProfile {
    id: "none",
    label: "",
    mission_provider: None,
    card_notes: &[],
    supported: false,
    allowed_modes: &["plan"],
    claude_args: &[],
    explicit_mode: &[],
    verified: false,
};

/// The runtime a mission request's `provider` names (`mission_provider` above), if any.
pub(crate) fn runtime_for_mission_provider(provider: &str) -> Option<AgentRuntime> {
    crate::session::adapter::descriptor::runtime_for_mission_provider(provider)
}

/// The profile of `runtime`, read off its descriptor.
pub(crate) fn for_tool(runtime: AgentRuntime) -> &'static RemoteOriginProfile {
    crate::session::adapter::descriptor::descriptor(runtime).remote_origin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_cuts_project_settings_and_every_mcp_server() {
        let n = for_tool(AgentRuntime::ClaudeCode);
        assert!(n.verified && n.supported);
        assert!(n
            .claude_args
            .windows(2)
            .any(|w| w == ["--setting-sources", "user"]));
        assert!(n.claude_args.contains(&"--strict-mcp-config"));
        assert!(!n.claude_args.contains(&"--mcp-config"));
    }

    /// PLIC-31 (S1): the launcher's own settings — `ask` on every Claude Code tool that runs a
    /// command (inventory of 2.1.357), `deny` on the worktree switchers, nothing for Read / Grep
    /// / Glob — reach every Claude turn's argv.
    #[test]
    fn claude_asks_before_every_tool_that_runs_a_command() {
        let v: serde_json::Value = serde_json::from_str(CLAUDE_SETTINGS).unwrap();
        let list = |k: &str| -> Vec<String> {
            v["permissions"][k]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(list("ask"), CLAUDE_ASK);
        assert_eq!(list("deny"), CLAUDE_DENY);
        for t in [
            "Bash",
            "PowerShell",
            "Monitor",
            "Skill",
            "Agent",
            "Task",
            "Workflow",
            "SendMessage",
            "Edit",
            "Write",
            "NotebookEdit",
        ] {
            assert!(CLAUDE_ASK.contains(&t), "{t}");
        }
        for t in ["Read", "Grep", "Glob"] {
            assert!(!CLAUDE_ASK.contains(&t) && !CLAUDE_DENY.contains(&t), "{t}");
        }
        assert_eq!(v.as_object().unwrap().len(), 1, "permissions only");
        let n = for_tool(AgentRuntime::ClaudeCode);
        assert!(n
            .claude_args
            .windows(2)
            .any(|w| w == ["--settings", CLAUDE_SETTINGS]));
        assert_eq!(n.id, "claude-code-v2");
        assert!(n.card_notes.iter().any(|l| l.contains("approval")));
    }

    #[test]
    fn tools_mi6_has_not_settled_are_not_verified() {
        for rt in [
            AgentRuntime::Codex,
            AgentRuntime::Grok,
            AgentRuntime::Francois,
            AgentRuntime::Gemini,
            AgentRuntime::Pi,
        ] {
            assert!(!for_tool(rt).verified, "{rt:?}");
        }
    }

    #[test]
    fn every_profile_starts_in_plan_and_never_lists_a_forbidden_mode() {
        for p in [&CLAUDE, &CODEX, &GROK, &UNSUPPORTED] {
            assert_eq!(p.allowed_modes.first(), Some(&"plan"));
            for m in ["auto", "acceptEdits", "bypassPermissions"] {
                assert!(!p.allowed_modes.contains(&m));
            }
        }
    }
}
