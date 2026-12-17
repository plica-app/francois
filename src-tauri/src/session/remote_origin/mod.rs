//! PLIC-29 (MI-9, epic PLIC-19 « Missions »): the policy of a session of **remote origin** — one
//! started because a request came from a team server (through Hameau's `mission.offer`, MI-8),
//! not because the person in front of the machine asked for it here.
//!
//! The reference is Hameau's `docs/spec/missions.md` (MI-0): invariants 6, 7, 14 and 15, the
//! *Launching* section and *What Francois must do with an offer*.
//!
//! * **The marker** ([`RemoteOrigin`]) is stamped by the core and nowhere else: only
//!   [`launch::start`] builds the `CreatePreset` that carries it, no IPC input or pipe verb has a
//!   field for it, and no verb removes it. It is persisted with the session and shown read-only on
//!   `SessionMeta.remoteOrigin`.
//! * **The mode** ([`policy`]): read-only ceiling at creation, whatever the project or profile
//!   says; widening is a local action in the session, inside a per-tool allow-list that never
//!   reaches `auto`, `acceptEdits` or `bypassPermissions` (so never `DangerFullAccess`, a Grok
//!   sandbox `off` or `--always-approve`). Enforced again on every turn and `/compact`.
//! * **The repository runs nothing** ([`neutralize`] per tool, [`git`] for the worktree): the
//!   repository's settings, hooks and MCP servers are cut; git runs with hooks, filters, LFS,
//!   fsmonitor and submodules off, never fetches, starts from the commit shown, refuses a branch
//!   that exists. Profile `extraArgs` and system prompt are ignored.
//! * **The brief** ([`brief`]) is the ticket fenced as untrusted data, comments left out unless a
//!   local setting ([`settings`]) lets them in.
//! * **No Jira write** at start unless a local setting allows it.
//!
//! Every choice an open question of the spec could change sits in one constant or one function,
//! named in its doc comment (`OPEN QUESTION`).

// reason (the four `allow(dead_code)` below and the one on `Refusal`): `launch::start` is the
// entry MI-8 (PLIC-28) calls once its card is accepted; MI-8 is not built yet, so only tests reach
// the launch path and what it alone uses (git, brief, local settings). Remove them with MI-8.
#[allow(dead_code)]
pub(crate) mod brief;
#[allow(dead_code)]
pub(crate) mod git;
#[allow(dead_code)]
pub(crate) mod launch;
pub(crate) mod neutralize;
pub(crate) mod policy;
#[allow(dead_code)]
pub(crate) mod settings;

#[cfg(test)]
pub(crate) mod acceptance_tests;

use crate::ipc::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};

/// The marker. Present ⇔ the session is of remote origin. Set at creation by the core
/// ([`launch::start`]), never edited, never removed. `markedAt` is when the core stamped it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteOrigin {
    pub(crate) marked_at: u64,
}

/// Why a remote-origin launch or change was refused — `REMOTE_ORIGIN_REFUSED`'s
/// `detail.reason`. The names follow the spec's refusal codes where it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // reason: see the module declarations above (MI-8)
pub enum Refusal {
    /// `mission/<KEY>` already exists (spec: `branch_exists`).
    BranchExists,
    /// The repository's HEAD is not the commit the card showed (spec: `head`).
    Head,
    /// The tool, its account or this OS/runtime has no proven neutralisation (spec:
    /// `unsupported`).
    Unsupported,
    /// The ticket key does not match the missions pattern.
    TicketKey,
    /// A permission mode above the tool's remote ceiling.
    Mode,
    /// `allowGit` (an approval bypass) on a remote session.
    AllowGit,
    /// The neutralised git sequence itself failed (spec: `failed`).
    Git,
}

impl Refusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::BranchExists => "branchExists",
            Refusal::Head => "head",
            Refusal::Unsupported => "unsupported",
            Refusal::TicketKey => "ticketKey",
            Refusal::Mode => "mode",
            Refusal::AllowGit => "allowGit",
            Refusal::Git => "git",
        }
    }

    pub fn error(self, message: impl Into<String>) -> AppError {
        AppError::with_detail(
            ErrorCode::RemoteOriginRefused,
            message.into(),
            serde_json::json!({ "reason": self.as_str() }),
        )
    }
}

/// The reason of a `REMOTE_ORIGIN_REFUSED` error, for tests and callers.
#[cfg(test)]
pub(crate) fn reason_of(e: &AppError) -> Option<String> {
    (e.code == ErrorCode::RemoteOriginRefused)
        .then(|| e.detail.as_ref()?.get("reason")?.as_str().map(String::from))
        .flatten()
}
