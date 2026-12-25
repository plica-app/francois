//! MCP servers of a project and a Claude account, with no session open
//! (specs/mcp-manager.md, contract/mcp-manager.ts).
//!
//! `mod.rs` holds the hand-written mirror of the contract. Every child owns one concern:
//!
//!  * `context`: which folder, account and runtime; one list process per context; the snapshots.
//!  * `launch`, `app`: how `claude` is started; the hub in the running app.
//!  * `control`: one `claude` child spoken to with control requests, never with a user message.
//!  * `files`: the config files Claude Code reads, the decisions on record, what must not start.
//!  * `snapshot`: `mcp_status` or the files → the servers of the contract. Secrets stop there.
//!  * `mask`, `rights`: what may be shown, what may be done.
//!  * `sign_in_record`: which servers were signed in to, without a token or an address.
//!  * `notify`: telling the sessions and the other contexts that something changed.
//!  * `commands`: the commands that read, reconnect, decide and trust.
//!  * `sign_in`, `sign_out`, `browser`, `clipboard`: signing in.
//!  * `edit`, `write`, `command_line`, `client_secret`, `toggle`, `remove`, `probe`: changing servers.
//!
//! Direction: `mcp/` uses `session`, `account`, `project` and `permissions`. Only `main.rs` uses `mcp/`.
//!
//! LOCK ORDER: a context's `gate`, then its `state`. Neither is held while calling into `session`.

pub mod app;
pub mod browser;
pub mod client_secret;
pub mod clipboard;
pub mod command_line;
pub mod commands;
pub mod context;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod contract_tests;
pub mod control;
pub mod edit;
pub mod files;
pub mod launch;
pub mod mask;
pub mod notify;
pub mod probe;
pub mod remove;
pub mod rights;
pub mod sign_in;
pub mod sign_in_record;
#[cfg(test)]
mod sign_in_tests;
pub mod sign_out;
pub mod snapshot;
#[cfg(test)]
pub(crate) mod testutil;
pub mod toggle;
pub mod write;

use crate::ipc::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// francois:mcp:event → francois://mcp/event.
pub const EVENT_CHANNEL: &str = "francois://mcp/event";

// ---------- a value that must not be printed ----------

/// Something the user typed or pasted that may be a secret (FR-58, FR-59). It comes in once: there
/// is no `Serialize`, so it cannot go back out, and `Debug` prints no part of it.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Sensitive(String);

impl Sensitive {
    pub fn new(value: impl Into<String>) -> Self {
        Sensitive(value.into())
    }
    /// The value itself: for the child's stdin or the account's config, never for a message.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Sensitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

// ---------- what is being managed ----------

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum McpTarget {
    Project {
        project_id: String,
        account_id: String,
    },
    Session {
        session_id: String,
    },
}

/// contract/common.ts `McpScope`: the scopes Francois can write.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpScope {
    Project,
    Local,
    User,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpManagerScope {
    Project,
    Local,
    User,
    Plugin,
    Claudeai,
    Other,
}

impl From<McpScope> for McpManagerScope {
    fn from(scope: McpScope) -> Self {
        match scope {
            McpScope::Project => Self::Project,
            McpScope::Local => Self::Local,
            McpScope::User => Self::User,
        }
    }
}

impl McpManagerScope {
    /// The config scope, or `None` for a scope Francois can only read.
    pub fn writable(self) -> Option<McpScope> {
        match self {
            Self::Project => Some(McpScope::Project),
            Self::Local => Some(McpScope::Local),
            Self::User => Some(McpScope::User),
            Self::Plugin | Self::Claudeai | Self::Other => None,
        }
    }
}

// ---------- one server ----------

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpManagerStatus {
    Checking,
    Connected,
    NeedsSignIn,
    NeedsClientId,
    Failed,
    Off,
    NeedsApproval,
    Refused,
    NotChecked,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpAuth {
    None,
    SignedOut,
    SignedIn,
    Expired,
    Unknown,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpTransport {
    Http,
    Sse,
    Stdio,
    Claudeai,
    Unknown,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpActions {
    pub sign_in: bool,
    pub sign_out: bool,
    pub toggle: bool,
    pub reconnect: bool,
    pub edit: bool,
    pub remove: bool,
    pub decide: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpManagedServer {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_name: Option<String>,
    pub scope: McpManagerScope,
    pub transport: McpTransport,
    /// Already masked.
    pub launch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub status: McpManagerStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub auth: McpAuth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_count: Option<u32>,
    pub actions: McpActions,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpServerPage {
    pub server: McpManagedServer,
    pub tools: Vec<McpTool>,
    pub defined_in: Option<String>,
}

// ---------- the list ----------

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpNotice {
    CliTooOld { found: String, minimum: String },
    CliUnsupported,
    CliMissing,
    NoAnswer,
    FolderNotTrusted,
    ProjectFileUnreadable { file: String },
    RuntimeLimited { message: String },
}

impl McpNotice {
    /// One sentence for an error; the page words its own line from `kind` (FR-26).
    fn sentence(&self) -> String {
        match self {
            Self::CliTooOld { found, minimum } => format!(
                "Claude Code {found} is too old to manage MCP servers. Update to {minimum} or later."
            ),
            Self::CliUnsupported => {
                "This Claude Code version does not let Francois manage MCP servers.".into()
            }
            Self::CliMissing => "Claude Code is not installed.".into(),
            Self::NoAnswer => "Claude Code did not answer.".into(),
            Self::FolderNotTrusted => {
                "This folder is not trusted yet, so Francois only reads its files.".into()
            }
            Self::ProjectFileUnreadable { file } => {
                format!("Francois cannot read {file}, so it starts no server.")
            }
            Self::RuntimeLimited { message } => message.clone(),
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpSource {
    Live,
    Files,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSnapshot {
    pub context_id: String,
    pub revision: u64,
    pub source: McpSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<McpNotice>,
    pub settling: bool,
    pub checked_at: u64,
    pub servers: Vec<McpManagedServer>,
    pub sign_ins: Vec<McpSignIn>,
}

impl McpSnapshot {
    pub fn server(&self, id: &str) -> Option<&McpManagedServer> {
        self.servers.iter().find(|s| s.id == id)
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpWatchInput {
    pub target: McpTarget,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpWatch {
    pub watch_id: String,
    pub snapshot: McpSnapshot,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpUnwatchInput {
    pub watch_id: String,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpTargetInput {
    pub target: McpTarget,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpServerInput {
    pub target: McpTarget,
    pub server_id: String,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSetEnabledInput {
    pub target: McpTarget,
    pub server_id: String,
    pub enabled: bool,
}
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpDecision {
    Approve,
    Refuse,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpDecideServerInput {
    pub target: McpTarget,
    pub server_id: String,
    pub decision: McpDecision,
}

// ---------- sign-in ----------

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpSignInPhase {
    Starting,
    Waiting,
    Finishing,
    Connected,
    Ended,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpSignInEndReason {
    Cancelled,
    Refused,
    TimedOut,
    ClientIdRequired,
    AccountChanged,
    LinkBlocked,
    Stopped,
}

/// Holds no link, no `state` and no port.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSignIn {
    pub id: String,
    pub context_id: String,
    pub server_id: String,
    pub server_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub account_id: String,
    pub phase: McpSignInPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<McpSignInEndReason>,
    pub started_at: u64,
    pub deadline_at: u64,
}

impl McpSignIn {
    pub fn is_over(&self) -> bool {
        matches!(
            self.phase,
            McpSignInPhase::Connected | McpSignInPhase::Ended
        )
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSignInRef {
    pub sign_in_id: String,
}
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpSignInCancelReason {
    User,
    AccountChanged,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSignInCancelInput {
    pub sign_in_id: String,
    pub reason: McpSignInCancelReason,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpSignInFinishInput {
    pub sign_in_id: String,
    pub callback_url: Sensitive,
}

// ---------- add and edit ----------

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpFieldValue {
    Secret { value: Sensitive },
    Plain { value: Sensitive },
    Variable { variable: String },
    Keep,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpField {
    pub name: String,
    pub value: McpFieldValue,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpOAuthInput {
    #[serde(default)]
    pub client_id: Option<Sensitive>,
    #[serde(default)]
    pub client_secret: Option<Sensitive>,
    #[serde(default)]
    pub callback_port: Option<u32>,
}

/// `url` and `command` may hold a secret (a query value, a `--token`), hence `Sensitive`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "transport", rename_all = "camelCase")]
pub enum McpServerDefinition {
    Http {
        url: Sensitive,
        headers: Vec<McpField>,
        #[serde(default)]
        oauth: Option<McpOAuthInput>,
    },
    Sse {
        url: Sensitive,
        headers: Vec<McpField>,
        #[serde(default)]
        oauth: Option<McpOAuthInput>,
    },
    Stdio {
        command: Sensitive,
        env: Vec<McpField>,
    },
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpAddServerInput {
    pub target: McpTarget,
    pub name: String,
    pub scope: McpScope,
    pub definition: McpServerDefinition,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpAddServerResult {
    pub server_id: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpStoredValue {
    Stored,
    Variable { variable: String },
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpStoredField {
    pub name: String,
    pub value: McpStoredValue,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpEditForm {
    pub server_id: String,
    pub scope: McpScope,
    /// `http`, `sse` or `stdio`.
    pub transport: McpTransport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub masked: bool,
    pub headers: Vec<McpStoredField>,
    pub env: Vec<McpStoredField>,
    pub has_client_id: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_port: Option<u32>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpServerPatch {
    #[serde(default)]
    pub url: Option<Sensitive>,
    #[serde(default)]
    pub command: Option<Sensitive>,
    #[serde(default)]
    pub headers: Option<Vec<McpField>>,
    #[serde(default)]
    pub env: Option<Vec<McpField>>,
    #[serde(default)]
    pub oauth: Option<McpOAuthInput>,
}
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpUpdateServerInput {
    pub target: McpTarget,
    pub server_id: String,
    pub patch: McpServerPatch,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpUpdateServerResult {
    pub sign_in_lost: bool,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpProbeAddressInput {
    pub target: McpTarget,
    pub url: Sensitive,
}
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpProbeSignIn {
    Required,
    NotRequired,
    Unknown,
}
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpProbeAddressResult {
    pub sign_in: McpProbeSignIn,
}

// ---------- errors ----------

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpInputField {
    Name,
    Url,
    Command,
    Headers,
    Env,
    ClientId,
    ClientSecret,
    CallbackPort,
    CallbackUrl,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum McpInputProblem {
    Required,
    Invalid,
    Taken,
    Masked,
    SecretInProject,
    NoCode,
    OtherSignIn,
}

/// `error.detail` of an INVALID_INPUT. `item` is a header's or a variable's name, never its value.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpInputErrorDetail {
    pub field: McpInputField,
    pub problem: McpInputProblem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

impl McpInputErrorDetail {
    /// `message` must be Francois' own words: never what was typed.
    pub fn into_error(self, message: impl Into<String>) -> AppError {
        AppError::with_detail(ErrorCode::InvalidInput, message, json_of(&self))
    }
}

/// `error.detail` of an MCP_ERROR.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "reason", rename_all = "camelCase")]
pub enum McpErrorDetail {
    Unavailable { notice: McpNotice },
    NotAllowed,
    ServerNotFound,
    AlreadyConnected,
    SignInEnded,
    UnreadableFile { file: String },
    WriteFailed { file: String },
    CliFailed,
}

impl McpErrorDetail {
    /// The error in Francois' own words. The CLI's may quote an address or a value (FR-59).
    pub fn into_error(self) -> AppError {
        let message = match &self {
            Self::Unavailable { notice } => notice.sentence(),
            Self::NotAllowed => "This server does not allow that now.".into(),
            Self::ServerNotFound => "This MCP server is no longer in the list.".into(),
            Self::AlreadyConnected => "This server is already connected.".into(),
            Self::SignInEnded => "This sign-in has ended. Start a new one.".into(),
            Self::UnreadableFile { file } => {
                format!("Francois cannot read {file}, so it left the file as it is.")
            }
            Self::WriteFailed { file } => format!("Francois could not write {file}."),
            Self::CliFailed => "Claude Code could not do that.".into(),
        };
        AppError::with_detail(ErrorCode::McpError, message, json_of(&self))
    }
}

fn json_of(detail: &impl Serialize) -> Value {
    serde_json::to_value(detail).unwrap_or(Value::Null)
}

/// What a stub answers until its ticket lands.
pub fn not_built(ticket: &str) -> AppError {
    AppError::new(
        ErrorCode::McpError,
        format!("Not available yet ({ticket})."),
    )
}

// ---------- event stream ----------

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum McpEvent {
    Snapshot { snapshot: McpSnapshot },
    SignIn { sign_in: McpSignIn },
}
