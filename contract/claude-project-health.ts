// contract/claude-project-health.ts — the `claude -p` precondition Francois
// checks before it bites a turn (core: src-tauri/src/session/project_health.rs).
//
// Folder trust as `-p` reads it: Claude Code ignores the project's
//    `.claude/settings.json` `permissions.allow` rules until
//    `projects[<key>].hasTrustDialogAccepted` is true in the account's
//    `.claude.json`, for EXACTLY the key — the git repo root of the cwd (the
//    MAIN repo root for a linked worktree), realpath, forward slashes; no
//    ancestor walk.
//
// A non-Claude runtime answers the neutral value (trusted, empty key, 0 rules) — nothing to report.

import type { Result, SessionId } from './common';

export interface ClaudeTrustHealth {
  /** `projects[key].hasTrustDialogAccepted === true` for the exact key. */
  trusted: boolean;
  /** The `projects` key a `claude -p` in this session's cwd reads trust from. */
  key: string;
  /** `permissions.allow` entries across `<cwd>/.claude/settings.json` + `settings.local.json`. */
  allowRuleCount: number;
}

export interface ClaudeProjectHealth {
  trust: ClaudeTrustHealth;
}

// Channels (physical Tauri binding per CONVENTIONS §Conventions):
// francois:session:projectHealth → invoke('session_project_health', { sessionId }) → Result<ClaudeProjectHealth>
// francois:session:trustFolder   → invoke('session_trust_folder',   { sessionId }) → Result<ClaudeProjectHealth>
//   Writes `hasTrustDialogAccepted: true` on the exact key; only ever from an explicit click.

export interface SessionProjectHealthRequest {
  sessionId: SessionId;
}
export type SessionProjectHealthResponse = Result<ClaudeProjectHealth>;
export type SessionTrustFolderResponse = Result<ClaudeProjectHealth>;
