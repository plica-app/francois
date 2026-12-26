// Every MCP manager command takes one named argument, `input`, as its core command does.

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { McpEvent, McpTarget } from '../../contract/mcp-manager';
import * as api from './mcp-api';

const calls: Array<{ cmd: string; args: unknown }> = [];
const listeners: Array<{ channel: string; handler: (e: { payload: unknown }) => void }> = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: unknown) => {
    calls.push({ cmd, args });
    return Promise.resolve({ ok: true, data: null });
  },
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (channel: string, handler: (e: { payload: unknown }) => void) => {
    listeners.push({ channel, handler });
    return Promise.resolve(() => {});
  },
}));

beforeEach(() => {
  calls.length = 0;
  listeners.length = 0;
});

const target: McpTarget = { kind: 'project', projectId: 'p', accountId: 'a' };
const server = { target, serverId: 's' };
const ref = { signInId: 'i' };

const cases: Array<[string, (input: never) => Promise<unknown>, object]> = [
  ['mcp_watch', api.mcpWatch, { target }],
  ['mcp_unwatch', api.mcpUnwatch, { watchId: 'w' }],
  ['mcp_refresh', api.mcpRefresh, { target }],
  ['mcp_server_page', api.mcpServerPage, server],
  ['mcp_reconnect_server', api.mcpReconnectServer, server],
  ['mcp_set_enabled', api.mcpSetEnabled, { ...server, enabled: false }],
  ['mcp_decide_server', api.mcpDecideServer, { ...server, decision: 'approve' }],
  ['mcp_trust_folder', api.mcpTrustFolder, { target }],
  ['mcp_sign_in', api.mcpSignIn, server],
  ['mcp_sign_in_open', api.mcpSignInOpen, ref],
  ['mcp_sign_in_copy_link', api.mcpSignInCopyLink, ref],
  ['mcp_sign_in_finish', api.mcpSignInFinish, { ...ref, callbackUrl: 'http://localhost/callback' }],
  ['mcp_sign_in_cancel', api.mcpSignInCancel, { ...ref, reason: 'user' }],
  ['mcp_sign_out', api.mcpSignOut, server],
  ['mcp_probe_address', api.mcpProbeAddress, { target, url: 'https://h.io/mcp' }],
  ['mcp_add_server', api.mcpAddServer, { target, name: 'n', scope: 'user', definition: { transport: 'stdio', command: 'x', env: [] } }],
  ['mcp_edit_form', api.mcpEditForm, server],
  ['mcp_update_server', api.mcpUpdateServer, { ...server, patch: {} }],
  ['mcp_remove_server', api.mcpRemoveServer, server],
];

describe('MCP manager wrappers', () => {
  it.each(cases)('%s wraps its payload as { input }', async (cmd, call, input) => {
    await call(input as never);
    expect(calls).toEqual([{ cmd, args: { input } }]);
  });

  it('covers every command', () => {
    const wrappers = Object.keys(api).filter((name) => name !== 'onMcpEvent');
    expect(cases).toHaveLength(wrappers.length);
  });

  it('hands over the payload of an event', async () => {
    const seen: McpEvent[] = [];
    await api.onMcpEvent((e) => seen.push(e));
    expect(listeners[0].channel).toBe('francois://mcp/event');
    const event = { type: 'signIn', signIn: { id: 'i' } };
    listeners[0].handler({ payload: event });
    expect(seen).toEqual([event]);
  });
});
