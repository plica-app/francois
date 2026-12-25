// Typed wrappers over the MCP manager's commands and events (contract/mcp-manager.ts).
//
// Subscribe with `onMcpEvent`, then `mcpWatch`, and keep the highest `revision` of each `contextId`.

import type {
  McpAddServerInput,
  McpAddServerResponse,
  McpDecideServerInput,
  McpDecideServerResponse,
  McpEditFormResponse,
  McpEvent,
  McpProbeAddressInput,
  McpProbeAddressResponse,
  McpReconnectServerResponse,
  McpRefreshResponse,
  McpRemoveServerResponse,
  McpServerInput,
  McpServerPageResponse,
  McpSetEnabledInput,
  McpSetEnabledResponse,
  McpSignInCancelInput,
  McpSignInCancelResponse,
  McpSignInCopyLinkResponse,
  McpSignInFinishInput,
  McpSignInFinishResponse,
  McpSignInOpenResponse,
  McpSignInRef,
  McpSignInResponse,
  McpSignOutResponse,
  McpTargetInput,
  McpTrustFolderResponse,
  McpUnwatchInput,
  McpUnwatchResponse,
  McpUpdateServerInput,
  McpUpdateServerResponse,
  McpWatchInput,
  McpWatchResponse,
} from '../../contract/mcp-manager';
import { ipc, stream } from './api';

// ---------- the list ----------
export const mcpWatch = (input: McpWatchInput) => ipc<McpWatchResponse>('mcp_watch', { input });
export const mcpUnwatch = (input: McpUnwatchInput) => ipc<McpUnwatchResponse>('mcp_unwatch', { input });
export const mcpRefresh = (input: McpTargetInput) => ipc<McpRefreshResponse>('mcp_refresh', { input });
export const mcpServerPage = (input: McpServerInput) => ipc<McpServerPageResponse>('mcp_server_page', { input });
export const mcpReconnectServer = (input: McpServerInput) =>
  ipc<McpReconnectServerResponse>('mcp_reconnect_server', { input });
export const mcpSetEnabled = (input: McpSetEnabledInput) => ipc<McpSetEnabledResponse>('mcp_set_enabled', { input });
export const mcpDecideServer = (input: McpDecideServerInput) =>
  ipc<McpDecideServerResponse>('mcp_decide_server', { input });
export const mcpTrustFolder = (input: McpTargetInput) => ipc<McpTrustFolderResponse>('mcp_trust_folder', { input });

// ---------- signing in ----------
export const mcpSignIn = (input: McpServerInput) => ipc<McpSignInResponse>('mcp_sign_in', { input });
/** "Open again" */
export const mcpSignInOpen = (input: McpSignInRef) => ipc<McpSignInOpenResponse>('mcp_sign_in_open', { input });
/** The core writes the clipboard: the link never comes here. */
export const mcpSignInCopyLink = (input: McpSignInRef) =>
  ipc<McpSignInCopyLinkResponse>('mcp_sign_in_copy_link', { input });
export const mcpSignInFinish = (input: McpSignInFinishInput) =>
  ipc<McpSignInFinishResponse>('mcp_sign_in_finish', { input });
export const mcpSignInCancel = (input: McpSignInCancelInput) =>
  ipc<McpSignInCancelResponse>('mcp_sign_in_cancel', { input });
export const mcpSignOut = (input: McpServerInput) => ipc<McpSignOutResponse>('mcp_sign_out', { input });

// ---------- changing servers ----------
export const mcpProbeAddress = (input: McpProbeAddressInput) =>
  ipc<McpProbeAddressResponse>('mcp_probe_address', { input });
export const mcpAddServer = (input: McpAddServerInput) => ipc<McpAddServerResponse>('mcp_add_server', { input });
export const mcpEditForm = (input: McpServerInput) => ipc<McpEditFormResponse>('mcp_edit_form', { input });
export const mcpUpdateServer = (input: McpUpdateServerInput) =>
  ipc<McpUpdateServerResponse>('mcp_update_server', { input });
export const mcpRemoveServer = (input: McpServerInput) => ipc<McpRemoveServerResponse>('mcp_remove_server', { input });

// ---------- events ----------
export const onMcpEvent = (cb: (e: McpEvent) => void) => stream<McpEvent>('francois://mcp/event', cb);
