// contract/mcp-manager.ts — MCP servers for a project and a Claude account, with no session open:
// list, sign in, sign out, turn on or off, add, edit, remove. Authored from specs/mcp-manager.md §5.
// It sits beside contract/mcp-panel.ts, whose session-bound commands stay (spec §10).
//
// Physical binding: `francois:mcp:<verb>` → command `mcp_<verb>`, one `input` argument;
// `francois:mcp:event` → Tauri event `francois://mcp/event`, payload `McpEvent`.
//
// WHAT NEVER CROSSES THIS BOUNDARY (spec §4.9)
//  - No type here carries a token. Claude Code does the OAuth exchange and keeps the token.
//  - The sign-in link ("Copy link", "Open again") stays in the core: the core opens it, and the core
//    puts it on the clipboard. The frontend only ever names the sign-in, by id.
//  - The address pasted back goes frontend → core ONCE, in McpSignInFinishInput. It is never echoed
//    in a response, an event, an error or a log.
//  - A secret the user types goes frontend → core ONCE, in a `secret` McpFieldValue or in
//    McpOAuthInput.clientSecret. Core → frontend only says that a value is stored.

import type { AccountId, McpScope, ProjectId, Result, SessionId } from './common';

// ---------- what is being managed ----------

/**
 * `project` needs no session: the project's root, under the chosen account.
 * `session` is the session's own cwd, account and runtime (screen 84, the MCP tab).
 */
export type McpTarget =
  | { kind: 'project'; projectId: ProjectId; accountId: AccountId }
  | { kind: 'session'; sessionId: SessionId };

/** Opaque, minted by the core: one (folder, account, native or WSL). Two targets may share one. */
export type McpContextId = string;

/** The config scopes of common.ts, plus the ones Francois can only read. */
export type McpManagerScope =
  | McpScope
  | 'plugin'
  | 'claudeai' // a claude.ai connector: managed on claude.ai
  | 'other'; // anything a later CLI reports (managed policy, --mcp-config): read-only

// ---------- one server ----------

/**
 * Not `McpStatus`: there `pending` means "to approve", while the CLI's own `pending` is a check in
 * progress. The mapping is spec §4.2 FR-13.
 */
export type McpManagerStatus =
  | 'checking' // the CLI is still connecting it
  | 'connected'
  | 'needsSignIn'
  | 'needsClientId' // the server does not register apps by itself (screen 82c)
  | 'failed'
  | 'off' // turned off for this project
  | 'needsApproval' // .mcp.json, no decision on record: never started by the manager
  | 'refused' // .mcp.json, refused by the user
  | 'notChecked'; // read from the files only (McpSnapshot.source === 'files')

/**
 * What Francois knows about the sign-in. The CLI does not report it, so `signedIn` and `expired`
 * come from the core's own record of past sign-ins (spec FR-15), and `unknown` is an honest answer.
 */
export type McpAuth = 'none' | 'signedOut' | 'signedIn' | 'expired' | 'unknown';

/** What the scope AND the current state allow. The UI shows an action only when its flag is true. */
export interface McpActions {
  signIn: boolean;
  signOut: boolean;
  toggle: boolean;
  reconnect: boolean;
  edit: boolean;
  remove: boolean;
  decide: boolean; // approve or refuse a .mcp.json server
}

export interface McpManagedServer {
  /** The full name the CLI knows, e.g. 'linear' or 'plugin:demo:srv'. Unique in a snapshot. */
  id: string;
  /** What the UI shows: 'srv' for 'plugin:demo:srv'. */
  name: string;
  pluginName?: string; // scope === 'plugin'
  scope: McpManagerScope;
  transport: 'http' | 'sse' | 'stdio' | 'claudeai' | 'unknown';
  /** Address or command line, masked by the core (spec FR-17). Display only. */
  launch: string | null;
  /** Host of the address, for "Waiting for mcp.notion.com". */
  host?: string;
  status: McpManagerStatus;
  /** status === 'failed': one line of plain text, masked and capped at 300 characters. */
  errorMessage?: string;
  auth: McpAuth;
  toolCount?: number; // status === 'connected'
  actions: McpActions;
}

export interface McpTool {
  name: string;
  /** Claude Code does not report descriptions; another runtime may. */
  description?: string;
  readOnly?: boolean;
}

/** Screen 81. */
export interface McpServerPage {
  server: McpManagedServer;
  tools: McpTool[];
  /** Where the entry lives, for "Defined in": a path for the user's eyes, never parsed. */
  definedIn: string | null;
}

// ---------- the list ----------

/** Why the list is not the live one, or why some actions are missing. */
export type McpNotice =
  | { kind: 'cliTooOld'; found: string; minimum: string }
  | { kind: 'cliUnsupported' } // recent enough, but it refused the request
  | { kind: 'cliMissing' }
  | { kind: 'noAnswer' } // no reply before the deadline, or the process died
  | { kind: 'folderNotTrusted' }
  | { kind: 'projectFileUnreadable'; file: string } // a .mcp.json that cannot be parsed: nothing is started
  | { kind: 'runtimeLimited'; message: string }; // not a Claude account; `message` is ready to show

export interface McpSnapshot {
  contextId: McpContextId;
  /** Grows with every snapshot of one context: drop an older one that arrives late. */
  revision: number;
  /** 'files': read from the config files, without plugins, connectors or live states. */
  source: 'live' | 'files';
  notice?: McpNotice;
  /** True while at least one server is still 'checking'. */
  settling: boolean;
  checkedAt: number; // epoch ms
  /** CLI order for 'live', local > project > user for 'files'. */
  servers: McpManagedServer[];
  /** The sign-ins in progress in this context; finished ones are not listed. */
  signIns: McpSignIn[];
}

export interface McpWatchInput {
  target: McpTarget;
}
export interface McpWatch {
  watchId: string;
  snapshot: McpSnapshot;
}
export interface McpUnwatchInput {
  watchId: string;
}

export interface McpTargetInput {
  target: McpTarget;
}
export interface McpServerInput {
  target: McpTarget;
  serverId: string;
}
export interface McpSetEnabledInput extends McpServerInput {
  enabled: boolean;
}
export interface McpDecideServerInput extends McpServerInput {
  decision: 'approve' | 'refuse';
}

// ---------- sign-in ----------

export type McpSignInId = string; // uuid v4

export type McpSignInPhase =
  | 'starting' // asking Claude Code for the link
  | 'waiting' // the browser is open
  | 'finishing' // an answer arrived, or an address was pasted: waiting for `connected`
  | 'connected' // final
  | 'ended'; // final, see `reason`

export type McpSignInEndReason =
  | 'cancelled' // by the user
  | 'refused' // 82a: declined in the browser, or the server rejected the answer (not told apart)
  | 'timedOut' // 82b: 5 minutes without an answer
  | 'clientIdRequired' // 82c
  | 'accountChanged' // 82d
  | 'linkBlocked' // neither https nor http to this machine: never opened
  | 'stopped'; // ended before its time and the CLI did not say why, or the process died

/** Holds no link, no `state` and no port. */
export interface McpSignIn {
  id: McpSignInId;
  contextId: McpContextId;
  serverId: string;
  serverName: string;
  host?: string;
  accountId: AccountId;
  phase: McpSignInPhase;
  reason?: McpSignInEndReason; // phase === 'ended'
  startedAt: number; // epoch ms
  deadlineAt: number; // epoch ms; startedAt + 5 minutes
}

export interface McpSignInRef {
  signInId: McpSignInId;
}
export interface McpSignInCancelInput extends McpSignInRef {
  reason: 'user' | 'accountChanged';
}
/** SENSITIVE, write-only: the address holds the code and the state. */
export interface McpSignInFinishInput extends McpSignInRef {
  callbackUrl: string;
}

// ---------- add and edit ----------

/**
 * One header or environment value, frontend → core.
 * With scope 'project', the core refuses `secret`: .mcp.json is shared (spec FR-46).
 */
export type McpFieldValue =
  | { kind: 'secret'; value: string } // write-only
  | { kind: 'plain'; value: string } // the user said it is not a secret
  | { kind: 'variable'; variable: string } // written as ${VARIABLE}
  | { kind: 'keep' }; // edit only: leave what is stored

export interface McpField {
  name: string;
  value: McpFieldValue;
}

export interface McpOAuthInput {
  clientId?: string;
  /** Write-only. Handed to Claude Code, which stores it; never written to a config file. */
  clientSecret?: string;
  callbackPort?: number; // 1024..65535
}

export type McpServerDefinition =
  | { transport: 'http' | 'sse'; url: string; headers: McpField[]; oauth?: McpOAuthInput }
  | { transport: 'stdio'; command: string; env: McpField[] }; // `command` is the whole line, quotes kept

export interface McpAddServerInput {
  target: McpTarget;
  name: string; // letters, digits, '-' and '_'
  scope: McpScope;
  definition: McpServerDefinition;
}
export interface McpAddServerResult {
  serverId: string;
}

/** A stored value is never returned: only that there is one, or which variable it names. */
export interface McpStoredField {
  name: string;
  value: { kind: 'stored' } | { kind: 'variable'; variable: string };
}

/** What the form is filled with. `url` and `command` are masked like McpManagedServer.launch. */
export interface McpEditForm {
  serverId: string;
  scope: McpScope;
  transport: 'http' | 'sse' | 'stdio';
  url?: string;
  command?: string;
  /** True when `url` or `command` holds a mask: changing that field means typing it again in full. */
  masked: boolean;
  headers: McpStoredField[];
  env: McpStoredField[];
  hasClientId: boolean;
  callbackPort?: number;
}

/**
 * An omitted field is unchanged. `headers` and `env` are the whole new list: a name left out is
 * removed, `keep` leaves its value. Name, scope and transport do not change (spec FR-50).
 */
export interface McpServerPatch {
  url?: string;
  command?: string;
  headers?: McpField[];
  env?: McpField[];
  oauth?: McpOAuthInput;
}
export interface McpUpdateServerInput extends McpServerInput {
  patch: McpServerPatch;
}
export interface McpUpdateServerResult {
  /** The address or the headers changed, so Claude Code no longer recognises the old sign-in. */
  signInLost: boolean;
}

export interface McpProbeAddressInput {
  target: McpTarget;
  url: string;
}
export interface McpProbeAddressResult {
  signIn: 'required' | 'notRequired' | 'unknown';
}

// ---------- errors ----------

/** `error.detail` of an INVALID_INPUT, so that the message lands under its field. */
export interface McpInputErrorDetail {
  field: 'name' | 'url' | 'command' | 'headers' | 'env' | 'clientId' | 'clientSecret' | 'callbackPort' | 'callbackUrl';
  problem:
    | 'required'
    | 'invalid'
    | 'taken' // name
    | 'masked' // url, command: still holds a mask
    | 'secretInProject' // headers, env: offer a variable or the local scope
    | 'noCode' // callbackUrl: the address holds no code
    | 'otherSignIn'; // callbackUrl: it belongs to another attempt; this one still waits
  /** The header or variable at fault. Its name, never its value. */
  item?: string;
}

/** `error.detail` of an MCP_ERROR. */
export type McpErrorDetail =
  | { reason: 'unavailable'; notice: McpNotice }
  | { reason: 'notAllowed' } // the scope or the state forbids the action
  | { reason: 'serverNotFound' }
  | { reason: 'alreadyConnected' } // a sign-in would erase the working token
  | { reason: 'signInEnded' }
  | { reason: 'unreadableFile'; file: string } // the file was left as it is
  | { reason: 'writeFailed'; file: string }
  | { reason: 'cliFailed' };

// ---------- event stream: francois://mcp/event ----------

export type McpEvent =
  | { type: 'snapshot'; snapshot: McpSnapshot }
  | { type: 'signIn'; signIn: McpSignIn }; // every phase change, the final one included

// ---------- IPC ----------
// Every call may also fail with PROJECT_NOT_FOUND, SESSION_NOT_FOUND, ACCOUNT_NOT_FOUND or INTERNAL.
//
// invoke('mcp_watch',             { input: McpWatchInput })
// invoke('mcp_unwatch',           { input: McpUnwatchInput })
// invoke('mcp_refresh',           { input: McpTargetInput })
// invoke('mcp_server_page',       { input: McpServerInput })
// invoke('mcp_reconnect_server',  { input: McpServerInput })
// invoke('mcp_set_enabled',       { input: McpSetEnabledInput })
// invoke('mcp_decide_server',     { input: McpDecideServerInput })
// invoke('mcp_trust_folder',      { input: McpTargetInput })
// invoke('mcp_sign_in',           { input: McpServerInput })
// invoke('mcp_sign_in_open',      { input: McpSignInRef })          "Open again"
// invoke('mcp_sign_in_copy_link', { input: McpSignInRef })          "Copy link": the core writes the clipboard
// invoke('mcp_sign_in_finish',    { input: McpSignInFinishInput })
// invoke('mcp_sign_in_cancel',    { input: McpSignInCancelInput })
// invoke('mcp_sign_out',          { input: McpServerInput })
// invoke('mcp_probe_address',     { input: McpProbeAddressInput })
// invoke('mcp_add_server',        { input: McpAddServerInput })
// invoke('mcp_edit_form',         { input: McpServerInput })
// invoke('mcp_update_server',     { input: McpUpdateServerInput })
// invoke('mcp_remove_server',     { input: McpServerInput })

export type McpWatchResponse = Result<McpWatch>;
export type McpUnwatchResponse = Result<null>;
export type McpRefreshResponse = Result<McpSnapshot>;
export type McpServerPageResponse = Result<McpServerPage>;
export type McpReconnectServerResponse = Result<McpSnapshot>;
export type McpSetEnabledResponse = Result<McpSnapshot>;
export type McpDecideServerResponse = Result<McpSnapshot>;
export type McpTrustFolderResponse = Result<McpSnapshot>;
export type McpSignInResponse = Result<McpSignIn>;
export type McpSignInOpenResponse = Result<null>;
export type McpSignInCopyLinkResponse = Result<null>;
export type McpSignInFinishResponse = Result<McpSignIn>;
export type McpSignInCancelResponse = Result<null>;
export type McpSignOutResponse = Result<McpSnapshot>;
export type McpProbeAddressResponse = Result<McpProbeAddressResult>;
export type McpAddServerResponse = Result<McpAddServerResult>;
export type McpEditFormResponse = Result<McpEditForm>;
export type McpUpdateServerResponse = Result<McpUpdateServerResult>;
export type McpRemoveServerResponse = Result<McpSnapshot>;
