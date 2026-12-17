//! **The one place, per tool, where a remote session cuts the repository's settings, hooks and
//! MCP servers** (invariant 6). MI-6 (PLIC-26) establishes the exact list per tool and OS; this
//! file is what it adjusts.
//!
//! A tool whose neutralisation is not established (`verified: false`) is refused `unsupported` at
//! launch ([`super::launch`]) — the spec's rule "a tool for which MI-6 found no reliable way on
//! this OS is refused". The turn-time ceiling ([`super::policy`]) still applies to every tool.

use crate::session::AgentRuntime;

/// What a remote turn adds for one tool.
pub(crate) struct Neutralization {
    /// Claude Code: appended to the turn argv (`claude -p …`). Unused by the other tools, whose
    /// argv is not built from `extraArgs`.
    pub claude_args: &'static [&'static str],
    /// `true` once the list is known to stop the repository's settings, hooks and MCP servers.
    pub verified: bool,
}

/// Claude Code, checked against the CLI's own `--help` (2.1.345):
/// * `--setting-sources user` — the project's `.claude/settings.json` and
///   `.claude/settings.local.json` are not loaded: no repository hooks, `allow` rules,
///   `enabledMcpjsonServers`, plugins or `env`. The person's own `~/.claude` still applies (R4).
/// * `--strict-mcp-config` with no `--mcp-config` — no MCP server at all, `.mcp.json` included
///   (a `-p` run otherwise starts the repository's undecided servers).
///
/// `CLAUDE.md` is still read as text (R1). Candidates for MI-6 to weigh: `--restricted` (also
/// ignores the user's settings and refuses `bypassPermissions`, but removes Bash even after a
/// local widening) and `--safe-mode`.
const CLAUDE: Neutralization = Neutralization {
    claude_args: &["--setting-sources", "user", "--strict-mcp-config"],
    verified: true,
};

/// Codex: the repository's `.codex/` configuration and hooks — **pending MI-6**. The read-only
/// sandbox and the user-reviewed approval policy come from the mode ceiling.
const CODEX: Neutralization = Neutralization {
    claude_args: &[],
    verified: false,
};

/// Grok: the repository's `.grok/` configuration, hooks and MCP servers — **pending MI-6**.
const GROK: Neutralization = Neutralization {
    claude_args: &[],
    verified: false,
};

const NONE: Neutralization = Neutralization {
    claude_args: &[],
    verified: false,
};

pub(crate) fn for_tool(runtime: AgentRuntime) -> Neutralization {
    match runtime {
        AgentRuntime::ClaudeCode => CLAUDE,
        AgentRuntime::Codex => CODEX,
        AgentRuntime::Grok => GROK,
        _ => NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_cuts_project_settings_and_every_mcp_server() {
        let n = for_tool(AgentRuntime::ClaudeCode);
        assert!(n.verified);
        assert!(n
            .claude_args
            .windows(2)
            .any(|w| w == ["--setting-sources", "user"]));
        assert!(n.claude_args.contains(&"--strict-mcp-config"));
        assert!(!n.claude_args.contains(&"--mcp-config"));
    }

    #[test]
    fn tools_mi6_has_not_settled_are_not_verified() {
        for rt in [
            AgentRuntime::Codex,
            AgentRuntime::Grok,
            AgentRuntime::Francois,
            AgentRuntime::Gemini,
        ] {
            assert!(!for_tool(rt).verified, "{rt:?}");
        }
    }
}
