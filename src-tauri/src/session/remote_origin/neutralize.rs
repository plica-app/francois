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

/// PLIC-31: in a session of remote origin the list is **closed**. What is named is what is free,
/// not what is dangerous: every tool of Claude Code 2.1.357 is free, asked or refused, and a tool
/// on no list does not exist for the session ([`CLAUDE_TOOLS`]).
///
/// **Free** — sends nothing off the machine, writes nothing of the person's, starts nothing, and
/// reads nothing outside the worktree: `Read`, `Grep`, `Glob` (held inside it by
/// `blockReadsOutsideWorkingDirectories`), the two questions to the person (`AskUserQuestion`,
/// `ExitPlanMode` wait for them by nature), and the session's own state: its task list, its plan
/// mode, stopping its own background task, its findings, loading a tool of this very list.
#[cfg(test)]
pub(crate) const CLAUDE_FREE: &[&str] = &[
    "Read",
    "Grep",
    "Glob",
    "AskUserQuestion",
    "EnterPlanMode",
    "ExitPlanMode",
    "TaskCreate",
    "TaskGet",
    "TaskList",
    "TaskUpdate",
    "TaskStop",
    "TodoWrite",
    "ReportFindings",
    "ToolSearch",
];

/// **Asked** — S1 (decision delegated by Antoine): no command runs without the person's approval.
/// The tools that start one, from the `init` list and each tool's own schema: `Bash` (foreground
/// and `run_in_background`), `PowerShell` (when `CLAUDE_CODE_USE_POWERSHELL_TOOL` is set),
/// `Monitor` (a watched command), `Skill` (a skill's `` !`…` `` lines run at load), `Agent` /
/// `Task` (a subagent; `isolation: "worktree"` makes Claude Code run git), `Workflow` (subagents
/// again), `LSP` (starts a language server; named from the documentation, never seen offered). Each is named **whole** — a pattern like
/// `Bash(git *)` is bypassed by `cmd /c git`, `env git`, a variable, an absolute path or a script.
/// A subagent's own calls ask too (proved): asking for the spawn is a second gate.
///
/// The edit tools: in `plan`, Claude Code 2.1.357 hands a write to a "sensitive" file — the
/// worktree's own `.git` pointer among them — to its classifier instead of refusing it, and in
/// `default` the person's own `allow` rules would skip the question.
///
/// `WebFetch` / `WebSearch` (N-3): an address or a query is enough to carry a secret out.
///
/// Proved with the real CLI against a fake API whose classifier answers "allow"
/// ([`super::ask_trap_tests`], [`super::closed_list_trap_tests`]): the ask reaches the control
/// channel in `plan` and `default`, beats the person's `allow` rules, a skill's `allowed-tools`,
/// a user agent's `permissionMode: bypassPermissions` and a user `PreToolUse` hook answering
/// `allow` (the hook still runs); a refusal or no answer runs nothing.
///
/// The lists are the tests' reading of [`CLAUDE_SETTINGS`], which is the value that ships.
#[cfg(test)]
pub(crate) const CLAUDE_ASK: &[&str] = &[
    "Bash",
    "PowerShell",
    "Monitor",
    "Skill",
    "Agent",
    "Task",
    "Workflow",
    "Edit",
    "Write",
    "NotebookEdit",
    "WebFetch",
    "WebSearch",
    "LSP",
];

/// **Refused** outright, no question asked:
/// * another session: `SendMessage` hands text to another Claude session of the person, which acts
///   on it under its own rules — approving the text would approve commands nobody saw (N-B5) — and
///   `ListAgents` names those sessions. `SendMessage` is also how a *finished or background*
///   subagent is continued, and how a background one writes to the main loop: a mission cannot do
///   either. A subagent's own report still comes back, background ones included (proved).
/// * another tree: `EnterWorktree` / `ExitWorktree` run git and may move the session into the
///   person's own checkout, a tree no check of the launch has seen.
/// * a later turn nobody started: `CronCreate`, `ScheduleWakeup` and their kin.
/// * a service: notifications, claude.ai (artifacts, files, projects, plugins, skills,
///   connectors, cloud tasks), a code host, any MCP server (`mcp__*`).
/// * `REPL`, which runs code, and `EndConversation`, which would end the person's session.
///
/// The tools tied to a claude.ai account or a feature flag are named from Claude Code's
/// documentation and program: no trap could see them offered.
#[cfg(test)]
pub(crate) const CLAUDE_DENY: &[&str] = &[
    "SendMessage",
    "ListAgents",
    "EnterWorktree",
    "ExitWorktree",
    "CronCreate",
    "CronDelete",
    "CronList",
    "ScheduleWakeup",
    "RemoteTrigger",
    "PushNotification",
    "SendUserFile",
    "SendFeedback",
    "ShareOnboardingGuide",
    "Artifact",
    "ArtifactComments",
    "ArtifactData",
    "ArtifactCheck",
    "SendToProject",
    "SendToProjectContext",
    "SavePlugin",
    "CodeHost",
    "DesignSync",
    "REPL",
    "McpEvents",
    "ReadNotifications",
    "McpTaskCheck",
    "WaitForMcpServers",
    "ListMcpResourcesTool",
    "ReadMcpResourceTool",
    "ReadMcpResourceDirTool",
    "ListConnectors",
    "SuggestConnectors",
    "SearchMcpRegistry",
    "ListPlugins",
    "SearchPlugins",
    "SuggestPluginInstall",
    "ListSkills",
    "SearchSkills",
    "SuggestSkills",
    "propose_skills",
    "EndConversation",
    "mcp__*",
];

/// Refused too, last of the `deny` list: Claude Code's notes on a project
/// (`<config>/projects/<project>/memory/`, shared by every worktree of a repository), which
/// `blockReadsOutsideWorkingDirectories` leaves readable. A static pattern, so the same argv holds
/// whatever account folder is used: a project's folder is named after its path, `C--…`, hence
/// `*--*`, which keeps a repository's own `projects/x/memory/` free.
#[cfg(test)]
pub(crate) const CLAUDE_DENY_MEMORY: &str = "Read(//**/projects/*--*/memory/**)";

/// Refused too, last of all (PLIC-31 V6-7, V7-3; the same four as Hameau): of the person's
/// `plugins/` folder, what plugins store (`data/`, `store/`, where one may keep a token), the
/// marketplaces' own copies (repositories, with their `.git/config`) and the `.json` files at its
/// root. An installed plugin runs from `cache/`, which stays readable: its skills keep working, the
/// files they point to included. Static, for the same reason as above; the same four places of any
/// folder named `plugins`, a repository's own included, are refused with them.
#[cfg(test)]
pub(crate) const CLAUDE_DENY_PLUGINS: [&str; 4] = [
    "Read(//**/plugins/data/**)",
    "Read(//**/plugins/store/**)",
    "Read(//**/plugins/marketplaces/**)",
    "Read(//**/plugins/*.json)",
];

/// The `--tools` value: free then asked, nothing else. The lock that does not depend on knowing
/// a tool's name: one that a later CLI or the person's account adds is not offered, to subagents
/// either. It does not cover MCP tools, hence `mcp__*` in the refused list.
pub(crate) const CLAUDE_TOOLS: &str = "Read,Grep,Glob,AskUserQuestion,EnterPlanMode,ExitPlanMode,TaskCreate,TaskGet,TaskList,TaskUpdate,TaskStop,TodoWrite,ReportFindings,ToolSearch,Bash,PowerShell,Monitor,Skill,Agent,Task,Workflow,Edit,Write,NotebookEdit,WebFetch,WebSearch,LSP";

/// The `--settings` value: `ask` on `CLAUDE_ASK`, `deny` on `CLAUDE_DENY`, `CLAUDE_DENY_MEMORY`
/// and `CLAUDE_DENY_PLUGINS`, no file read outside the worktree, no auto memory. Supplied by the
/// launcher, never by the repository (`--setting-sources user` keeps the project's files out).
///
/// `blockReadsOutsideWorkingDirectories` (Claude Code 2.1.257 and later; an older one ignores it
/// silently, so [`super::program::CLAUDE_MIN_VERSION`] refuses it) refuses `Read` / `Grep` /
/// `Glob`, and the `@path` mentions of a message, outside the session's folder: absolute paths,
/// `..`, `~`, UNC, junctions, in subagents, in `plan` and `default`, whatever the person's `allow`
/// rules say. `true` holds from any scope. `blockFileToolReadsOutsideWorkingDirectories` (V5-7)
/// closes what it leaves open: the folders of the person's own `additionalDirectories`.
/// `autoMemoryEnabled: false` (V5-2) keeps `MEMORY.md` out of the first request, against the
/// person's own `true`, and the `env` entry (V6-5) against their own
/// `CLAUDE_CODE_DISABLE_AUTO_MEMORY=0`, which would win over it. Neither stops a
/// read: `CLAUDE_DENY_MEMORY` does ([`super::memory_trap_tests`]).
/// Still readable without a question: Claude Code's own files of the session, the transcripts it
/// filed under the worktree's folder, and of the person's configuration `CLAUDE.md`, `skills/`, `rules/`,
/// `commands/`, `agents/` and the rest of `plugins/` ([`super::config_trap_tests`]).
/// None of this holds a command the person approved.
pub(crate) const CLAUDE_SETTINGS: &str = r#"{"permissions":{"ask":["Bash","PowerShell","Monitor","Skill","Agent","Task","Workflow","Edit","Write","NotebookEdit","WebFetch","WebSearch","LSP"],"deny":["SendMessage","ListAgents","EnterWorktree","ExitWorktree","CronCreate","CronDelete","CronList","ScheduleWakeup","RemoteTrigger","PushNotification","SendUserFile","SendFeedback","ShareOnboardingGuide","Artifact","ArtifactComments","ArtifactData","ArtifactCheck","SendToProject","SendToProjectContext","SavePlugin","CodeHost","DesignSync","REPL","McpEvents","ReadNotifications","McpTaskCheck","WaitForMcpServers","ListMcpResourcesTool","ReadMcpResourceTool","ReadMcpResourceDirTool","ListConnectors","SuggestConnectors","SearchMcpRegistry","ListPlugins","SearchPlugins","SuggestPluginInstall","ListSkills","SearchSkills","SuggestSkills","propose_skills","EndConversation","mcp__*","Read(//**/projects/*--*/memory/**)","Read(//**/plugins/data/**)","Read(//**/plugins/store/**)","Read(//**/plugins/marketplaces/**)","Read(//**/plugins/*.json)"],"blockReadsOutsideWorkingDirectories":true,"blockFileToolReadsOutsideWorkingDirectories":true},"autoMemoryEnabled":false,"env":{"CLAUDE_CODE_DISABLE_AUTO_MEMORY":"1"}}"#;

/// The card's lines: S1, then what the closed list adds.
const CARD_ASKS: &str = "Every command the agent wants to run, every file edit and every web \
request asks for your approval first (Bash, PowerShell, monitors, skills, subagents, WebFetch, \
WebSearch). What you approve runs with your rights. An approved subagent may ask for its own \
worktree of your repository, which the checks of this launch have not seen; an approved edit may \
start a language server from your own plugins.";
const CARD_CLOSED: &str =
    "The agent's file tools read the mission's folder without asking and are refused elsewhere, \
but for some of Claude Code's own files: your CLAUDE.md, skills, rules, commands, agents and \
installed plugins, and its transcripts for this folder. What your plugins store is refused, and its \
memory of your project is not given to the agent. The agent cannot message your other sessions, send notifications or \
schedule work. A command you approve can still read and send anything you can.";

/// Claude Code, flags checked against the CLI's own `--help` (2.1.345, again 2.1.357):
/// * `--setting-sources user` — the project's `.claude/settings.json` and
///   `.claude/settings.local.json` are not loaded: no repository hooks, `allow` rules,
///   `enabledMcpjsonServers`, plugins or `env`. The person's own `~/.claude` still applies (R4).
/// * `--strict-mcp-config` with no `--mcp-config` — no MCP server at all, `.mcp.json` included
///   (a `-p` run otherwise starts the repository's undecided servers).
///
/// The repository's `CLAUDE.md` is not loaded by itself either (V5-11, proved): the agent sees it only
/// if it opens it (R1). Candidates for MI-6 to weigh: `--restricted` (also
/// ignores the user's settings and refuses `bypassPermissions`, but removes Bash even after a
/// local widening) and `--safe-mode`.
///
/// * `--tools` [`CLAUDE_TOOLS`] (PLIC-31) — the closed list: a tool it does not name is not there.
/// * `--settings` [`CLAUDE_SETTINGS`] (PLIC-31, S1, N-3, N-B2) — **every command, edit and web
///   request asks the person**, no read outside the worktree, no other session or service, in
///   `plan` as in `default`. Without it, Claude Code 2.1.357 in `plan` hands a Bash call to its
///   own permission classifier and never asks through the control channel.
///
/// Widening: `default` asks before every edit; commands ask in both modes (S1).
pub(crate) static CLAUDE: RemoteOriginProfile = RemoteOriginProfile {
    id: "claude-code-v6",
    label: "Claude Code",
    mission_provider: Some("claude"),
    card_notes: &[CARD_ASKS, CARD_CLOSED],
    supported: true,
    allowed_modes: &["plan", "default"],
    claude_args: &[
        "--setting-sources",
        "user",
        "--strict-mcp-config",
        "--tools",
        CLAUDE_TOOLS,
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

    /// PLIC-31: the launcher's own rules reach every Claude turn's argv — `ask` on whatever runs
    /// a command, edits or goes out, `deny` on other sessions, services and later turns, reads
    /// held inside the worktree, and `--tools` closing the list on free + asked.
    #[test]
    fn claudes_tool_list_is_closed_and_every_way_out_asks_or_is_refused() {
        let v: serde_json::Value = serde_json::from_str(CLAUDE_SETTINGS).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 3);
        assert_eq!(v["autoMemoryEnabled"], false);
        assert_eq!(
            v["env"],
            serde_json::json!({ "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1" })
        );
        let permissions = v["permissions"].as_object().unwrap();
        assert_eq!(permissions.len(), 4);
        let list = |k: &str| -> Vec<&str> {
            permissions[k]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect()
        };
        assert_eq!(list("ask"), CLAUDE_ASK);
        assert_eq!(
            list("deny"),
            [CLAUDE_DENY, &[CLAUDE_DENY_MEMORY], &CLAUDE_DENY_PLUGINS].concat()
        );
        assert_eq!(permissions["blockReadsOutsideWorkingDirectories"], true);
        assert_eq!(
            permissions["blockFileToolReadsOutsideWorkingDirectories"],
            true
        );
        let offered: Vec<&str> = CLAUDE_TOOLS.split(',').collect();
        assert_eq!(offered, [CLAUDE_FREE, CLAUDE_ASK].concat());
        // Each tool on one list only.
        let mut all = [CLAUDE_FREE, CLAUDE_ASK, CLAUDE_DENY].concat();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
        for t in [
            "Bash",
            "PowerShell",
            "Agent",
            "Edit",
            "Write",
            "WebFetch",
            "WebSearch",
        ] {
            assert!(CLAUDE_ASK.contains(&t), "{t}");
        }
        for t in [
            "SendMessage",
            "ListAgents",
            "EnterWorktree",
            "PushNotification",
            "mcp__*",
        ] {
            assert!(CLAUDE_DENY.contains(&t), "{t}");
        }
        let n = for_tool(AgentRuntime::ClaudeCode);
        for pair in [["--settings", CLAUDE_SETTINGS], ["--tools", CLAUDE_TOOLS]] {
            assert!(n.claude_args.windows(2).any(|w| w == pair));
        }
        assert_eq!(n.id, "claude-code-v6");
        assert!(n.card_notes[0].contains("approval") && n.card_notes[0].contains("web request"));
        assert!(n.card_notes[1].contains("refused elsewhere"));
        for kept in [
            "CLAUDE.md",
            "skills",
            "rules",
            "commands",
            "agents",
            "plugins",
        ] {
            assert!(n.card_notes[1].contains(kept), "{kept}");
        }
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
