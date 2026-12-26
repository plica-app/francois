// mcp-manager FR-16, FR-27, FR-29 to FR-33 — what a server's menu, page and removal offer and say.

import { describe, expect, it } from 'vitest';
import type { McpActions, McpManagedServer, McpTool } from '../../../contract/mcp-manager';
import {
  approvalText,
  definedInText,
  inheritedFile,
  managedByText,
  pageStatus,
  removeFailure,
  removeRowText,
  removeText,
  rowMenuItems,
  signInCard,
  toggleScopeText,
  toolList,
} from './server-page';

const NONE: McpActions = { signIn: false, signOut: false, toggle: false, reconnect: false, edit: false, remove: false, decide: false };
const srv = (over: Partial<McpManagedServer> = {}, actions: Partial<McpActions> = {}): McpManagedServer => ({
  id: 'sentry',
  name: 'sentry',
  scope: 'project',
  transport: 'http',
  launch: 'https://mcp.sentry.dev/mcp',
  status: 'connected',
  auth: 'signedIn',
  ...over,
  actions: { ...NONE, ...actions },
});
const plugin = srv({ id: 'plugin:tools:db', name: 'db', scope: 'plugin', pluginName: 'tools' }, { reconnect: true, signOut: true, toggle: true });
const labels = (s: McpManagedServer) => rowMenuItems(s).map((i) => i.label);

describe('the row menu (80a)', () => {
  it('offers everything a connected server of the project allows, in the order of the mock', () => {
    const items = rowMenuItems(srv({}, { reconnect: true, edit: true, signOut: true, remove: true }));
    expect(items.map((i) => i.label)).toEqual(['Open details', 'Reconnect', 'Edit…', 'Sign out', 'Remove…']);
    expect(items.filter((i) => i.danger).map((i) => i.action)).toEqual(['remove']);
  });
  it('has neither Edit nor Remove for a plugin server', () => {
    expect(labels(plugin)).toEqual(['Open details', 'Reconnect', 'Sign out']);
  });
  it('is never empty', () => {
    expect(labels(srv({ scope: 'claudeai', transport: 'claudeai' }))).toEqual(['Open details']);
  });
  it('shows each action by its own flag only', () => {
    const one = (flag: keyof McpActions, status: McpManagedServer['status'] = 'connected') => labels(srv({ status }, { [flag]: true })).slice(1);
    expect(one('reconnect')).toEqual(['Reconnect']);
    expect(one('edit')).toEqual(['Edit…']);
    expect(one('signOut')).toEqual(['Sign out']);
    expect(one('remove')).toEqual(['Remove…']);
    expect(one('signIn')).toEqual([]);
    expect(one('toggle')).toEqual([]);
    expect(one('decide', 'needsApproval')).toEqual(['Refuse']);
    expect(one('decide', 'refused')).toEqual([]);
  });
});

describe('the status under the name', () => {
  const view = { kind: 'done' as const, text: 'Connected · signed in' };
  it('counts the tools of a connected server', () => {
    expect(pageStatus(srv({ toolCount: 14 }), view)).toBe('Connected · 14 tools');
    expect(pageStatus(srv({ toolCount: 1 }), view)).toBe('Connected · 1 tool');
    expect(pageStatus(srv(), view)).toBe('Connected');
  });
  it('says what the row says otherwise, a check in progress included', () => {
    expect(pageStatus(srv({ status: 'off' }), { kind: 'idle', text: 'Off in this project' })).toBe('Off in this project');
    expect(pageStatus(srv({ toolCount: 14 }), { kind: 'running', text: 'Checking…' })).toBe('Checking…');
  });
});

describe('the sign-in card', () => {
  it('says what Francois knows, with the one action that fits', () => {
    const cards: [McpManagedServer, string, string | null][] = [
      [srv({}, { signOut: true }), 'Signed in. Renews by itself.', 'signOut'],
      [srv({ auth: 'unknown' }, { signOut: true }), 'Connected. Francois did not see a sign-in.', 'signOut'],
      [srv({ auth: 'unknown' }), 'Connected. Francois did not see a sign-in.', null],
      [srv({ auth: 'signedOut', status: 'needsSignIn' }, { signIn: true }), 'Not signed in.', 'signIn'],
      [srv({ auth: 'expired', status: 'needsSignIn' }, { signIn: true }), 'The sign-in expired.', 'signIn'],
      [srv({ auth: 'signedOut', status: 'needsClientId' }, { edit: true }), 'Not signed in. This server needs a client ID first.', 'setUp'],
    ];
    for (const [server, text, action] of cards) expect(signInCard(server, false)).toEqual({ text, action });
  });
  it('does not call a server connected when it is off or failing', () => {
    for (const status of ['off', 'failed', 'checking', 'notChecked', 'needsApproval', 'refused'] as const) {
      expect(signInCard(srv({ auth: 'unknown', status }), false)).toEqual({ text: 'Francois cannot tell until it is connected.', action: null });
    }
  });
  it('follows a sign-in in progress', () => {
    expect(signInCard(srv({ auth: 'signedOut', status: 'needsSignIn' }, { signIn: true }), true)?.action).toBe('waiting');
  });
  it('is absent for a local command and for a connector', () => {
    expect(signInCard(srv({ transport: 'stdio', auth: 'none' }), false)).toBeNull();
    expect(signInCard(srv({ scope: 'claudeai', transport: 'claudeai', auth: 'signedOut' }), false)).toBeNull();
  });
});

describe('where it is defined', () => {
  it('names the place by scope, and the plugin', () => {
    expect(definedInText(srv(), null)).toBe('.mcp.json, shared with everyone on the repo');
    expect(definedInText(srv({ scope: 'local' }), null)).toBe('your Claude config, for this project');
    expect(definedInText(srv({ scope: 'user' }), null)).toBe('your Claude config, for every project');
    expect(definedInText(plugin, null)).toBe('the tools plugin');
  });
  it("names a parent folder's file, not the project's own", () => {
    expect(inheritedFile('/work/orbit/.mcp.json', '/work/orbit')).toBeNull();
    expect(inheritedFile('C:\\work\\orbit\\.mcp.json', 'C:/work/orbit/')).toBeNull();
    expect(inheritedFile('/work/.mcp.json', '/work/orbit')).toBe('/work/.mcp.json');
    expect(inheritedFile('/work/.mcp.json', undefined)).toBe('/work/.mcp.json');
    expect(inheritedFile(null, '/work/orbit')).toBeNull();
    expect(definedInText(srv(), '/work/.mcp.json')).toBe('/work/.mcp.json, shared with everyone on the repo');
  });
  it('says who manages what Francois cannot change', () => {
    expect(managedByText(plugin)).toBe('Managed by the tools plugin.');
    expect(managedByText(srv({ scope: 'claudeai' }))).toBe('Managed on claude.ai.');
    expect(managedByText(srv())).toBeNull();
  });
});

describe('the approval', () => {
  it('says what Claude Code does, only for a server that can be decided', () => {
    expect(approvalText(srv({ status: 'needsApproval' }, { decide: true }))).toMatch(/until you approve it\. Your sessions start it unless you refuse it\.$/);
    expect(approvalText(srv({ status: 'refused' }, { decide: true }))).toMatch(/Neither Francois nor your sessions/);
    expect(approvalText(srv())).toBeNull();
  });
});

describe('the switch', () => {
  it('says that it holds for the project and from the next message', () => {
    expect(toggleScopeText('github', 'orbit', 'Work')).toBe(
      'Turning github on or off holds for all of orbit, worktrees included, for the Claude account Work. It applies from each session’s next message.',
    );
  });
});

describe('the tools', () => {
  const tools = (n: number): McpTool[] => Array.from({ length: n }, (_, i) => ({ name: `tool_${i + 1}` }));
  it('shows four, then how many are left', () => {
    expect(toolList(tools(14), false, '')).toMatchObject({ more: 10, filterable: false });
    expect(toolList(tools(14), false, '').shown).toHaveLength(4);
    expect(toolList(tools(4), false, '')).toMatchObject({ more: 0 });
  });
  it('opens in full, with a filter past twenty', () => {
    expect(toolList(tools(20), true, 'nothing')).toMatchObject({ more: 0, filterable: false });
    expect(toolList(tools(20), true, 'nothing').shown).toHaveLength(20);
    expect(toolList(tools(64), true, '')).toMatchObject({ more: 0, filterable: true });
    expect(toolList(tools(64), true, '').shown).toHaveLength(64);
  });
  it('filters by name and description, ignoring case', () => {
    const all = [...tools(30), { name: 'search', description: 'Find an Issue' }];
    expect(toolList(all, true, ' TOOL_30 ').shown.map((t) => t.name)).toEqual(['tool_30']);
    expect(toolList(all, true, 'issue').shown.map((t) => t.name)).toEqual(['search']);
    expect(toolList(all, true, 'zzz').shown).toEqual([]);
  });
});

describe('removing (81a)', () => {
  it('warns that the whole team loses a server of .mcp.json at the next commit', () => {
    expect(removeText(srv(), 'orbit', null)).toBe('It leaves .mcp.json, so everyone on orbit loses it once you commit. You are also signed out.');
    expect(removeText(srv({ transport: 'stdio' }), 'orbit', '/work/.mcp.json')).toBe('It leaves /work/.mcp.json, so everyone on orbit loses it once you commit.');
  });
  it('says who loses it in the other scopes, and signs out of http and sse only', () => {
    expect(removeText(srv({ scope: 'local', transport: 'stdio' }), 'orbit', null)).toBe('It leaves your Claude config for orbit.');
    expect(removeText(srv({ scope: 'user', transport: 'sse' }), 'orbit', null)).toBe(
      'It leaves your Claude config, so every project loses it. You are also signed out.',
    );
    expect(removeRowText(srv())).toBe('Deletes the entry from .mcp.json and signs out.');
    expect(removeRowText(srv({ scope: 'user', transport: 'stdio' }))).toBe('Deletes the entry from your Claude config.');
  });
  it('says so when it failed after the sign-out', () => {
    expect(removeFailure('No.', 'sentry', 'connected', 'connected')).toBe('No.');
    expect(removeFailure('No.', 'sentry', 'connected', 'needsSignIn')).toBe('No. sentry is still there, but you are signed out of it.');
  });
});
