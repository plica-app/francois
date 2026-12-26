// Settings › MCP servers (mcp-manager screen 80) — the pure derivations behind the table.

import { describe, expect, it } from 'vitest';
import type { SessionMeta } from '../../../contract/common';
import type { McpActions, McpManagedServer, McpNotice } from '../../../contract/mcp-manager';
import type { Account } from '../../../contract/multi-account';
import {
  filterMcpServers,
  mcpAnnouncements,
  mcpCheckedLabel,
  mcpFilterTabs,
  mcpNoticeView,
  mcpPageAccount,
  mcpPageTarget,
  mcpReferenceSessionId,
  mcpRowView,
  mcpSummary,
  mcpSwitchView,
  type McpSpokenRow,
} from './mcp-settings';

const NONE: McpActions = { signIn: false, signOut: false, toggle: false, reconnect: false, edit: false, remove: false, decide: false };
const s = (id: string, status: McpManagedServer['status'], extra: Partial<McpManagedServer> = {}, actions: Partial<McpActions> = {}): McpManagedServer => ({
  id,
  name: id,
  scope: 'project',
  transport: 'http',
  launch: null,
  status,
  auth: 'unknown',
  ...extra,
  actions: { ...NONE, ...actions },
});
const quiet = { waiting: false, pending: undefined, lastSignIn: undefined };
const nobody = new Set<string>();

describe('the account of the page', () => {
  const account = (id: string, kind: Account['kind'], isDefault = false) => ({ id, label: id, kind, isDefault }) as Account;
  const accounts = [account('default', 'claude-code-oauth', true), account('work', 'claude-code-oauth'), account('api', 'openai-compatible')];
  const project = (accountId?: string) => ({ id: 'p', defaults: { accountId } });

  it("opens on the project's default account, if it is a Claude one", () => {
    expect(mcpPageAccount(accounts, project('work'), null)?.id).toBe('work');
    expect(mcpPageAccount(accounts, project('api'), null)?.id).toBe('default');
    expect(mcpPageAccount(accounts, project(), null)?.id).toBe('default');
  });
  it('follows the choice made for this project only, while that account exists', () => {
    expect(mcpPageAccount(accounts, project('work'), { projectId: 'p', accountId: 'default' })?.id).toBe('default');
    expect(mcpPageAccount(accounts, project('work'), { projectId: 'q', accountId: 'default' })?.id).toBe('work');
    expect(mcpPageAccount(accounts, project('work'), { projectId: 'p', accountId: 'gone' })?.id).toBe('work');
  });
  it('takes a Claude account when the default one is not, and none when there is none', () => {
    const codexFirst = [account('api', 'openai-compatible', true), account('work', 'claude-code-oauth')];
    expect(mcpPageAccount(codexFirst, project(), null)?.id).toBe('work');
    expect(mcpPageAccount([account('api', 'openai-compatible', true)], project(), null)).toBeNull();
  });
  it('makes a target without any session', () => {
    expect(mcpPageTarget({ id: 'p' }, accounts[1])).toEqual({ kind: 'project', projectId: 'p', accountId: 'work' });
    expect(mcpPageTarget(null, accounts[1])).toBeNull();
    expect(mcpPageTarget({ id: 'p' }, null)).toBeNull();
  });
});

describe('mcpRowView', () => {
  it.each([
    ['checking', {}, {}, 'Checking…', 'default', null],
    ['connected', {}, {}, 'Connected', 'default', null],
    ['connected', { auth: 'signedIn' }, {}, 'Connected · signed in', 'default', null],
    ['needsSignIn', { auth: 'signedOut' }, { signIn: true }, 'Needs sign-in', 'attention', 'signIn'],
    ['needsSignIn', { auth: 'expired' }, { signIn: true }, 'Sign-in expired', 'attention', 'signIn'],
    ['needsClientId', {}, { edit: true }, 'Needs a client ID', 'attention', 'setUp'],
    ['needsApproval', {}, { decide: true }, 'Needs approval', 'attention', 'approve'],
    ['refused', {}, { decide: true }, 'Not approved', 'faint', 'approve'],
    ['failed', { errorMessage: 'Could not reach x.' }, { reconnect: true }, 'Could not reach x.', 'danger', 'retry'],
    ['off', {}, { toggle: true }, 'Off in this project', 'faint', null],
    ['notChecked', {}, {}, 'Not checked', 'faint', null],
  ] as const)('%s %o', (status, extra, actions, text, tone, action) => {
    expect(mcpRowView(s('a', status, extra, actions), quiet)).toMatchObject({ text, tone, action, opensSignIn: false });
  });

  it('offers nothing the core would refuse', () => {
    for (const status of ['needsSignIn', 'needsClientId', 'needsApproval', 'refused', 'failed'] as const) {
      expect(mcpRowView(s('a', status), quiet).action).toBeNull();
    }
  });
  it('waits for the browser, and opens the window again', () => {
    const view = mcpRowView(s('a', 'needsSignIn', {}, { signIn: true }), { ...quiet, waiting: true });
    expect(view).toMatchObject({ kind: 'running', text: 'Waiting for your browser…', action: 'cancel', opensSignIn: true });
  });
  it('keeps why the last sign-in ended, only while one is still needed', () => {
    const facts = { ...quiet, lastSignIn: 'No answer from the browser' };
    expect(mcpRowView(s('a', 'needsSignIn'), facts)).toMatchObject({ text: 'Needs sign-in', title: facts.lastSignIn, opensSignIn: true });
    expect(mcpRowView(s('a', 'off'), facts)).toMatchObject({ title: undefined, opensSignIn: false });
  });
  it('a retry reads as a check; a connector is managed on claude.ai', () => {
    expect(mcpRowView(s('a', 'failed'), { ...quiet, pending: { kind: 'reconnect' } })).toMatchObject({ text: 'Checking…', action: null });
    expect(mcpRowView(s('a', 'needsSignIn', { scope: 'claudeai' }), quiet).action).toBe('connector');
  });
});

describe('mcpSwitchView', () => {
  it('shows only what can be switched, and what was asked at once', () => {
    expect(mcpSwitchView(s('a', 'connected', {}, { toggle: true }), undefined)).toEqual({ on: true, disabled: false });
    expect(mcpSwitchView(s('a', 'off', {}, { toggle: true }), undefined)).toEqual({ on: false, disabled: false });
    expect(mcpSwitchView(s('a', 'off', {}, { toggle: true }), { kind: 'toggle', enabled: true })).toEqual({ on: true, disabled: true });
    expect(mcpSwitchView(s('a', 'needsApproval'), undefined)).toBeNull();
    expect(mcpSwitchView(s('a', 'connected', { scope: 'claudeai' }), undefined)).toBeNull();
  });
  it('keeps its place while the server is checked', () => {
    expect(mcpSwitchView(s('a', 'checking'), undefined)).toEqual({ on: true, disabled: true });
    expect(mcpSwitchView(s('a', 'checking', { scope: 'claudeai' }), undefined)).toBeNull();
  });
});

describe('filters', () => {
  const servers = [
    s('linear', 'needsSignIn', { scope: 'plugin' }),
    s('notion', 'needsSignIn', { scope: 'plugin' }),
    s('crm', 'needsClientId', { scope: 'user' }),
    s('repo', 'needsApproval'),
    s('jira', 'failed'),
    s('me', 'connected', { scope: 'local' }),
  ];
  it('needs you: a sign-in, a client ID or an approval, not what already waits for a browser', () => {
    expect(filterMcpServers(servers, 'needsYou', new Set(['notion'])).map((x) => x.id)).toEqual(['linear', 'crm', 'repo']);
  });
  it('plugin and the scopes', () => {
    expect(filterMcpServers(servers, 'plugin', nobody).map((x) => x.id)).toEqual(['linear', 'notion']);
    expect(filterMcpServers(servers, 'project', nobody).map((x) => x.id)).toEqual(['repo', 'jira']);
    expect(filterMcpServers(servers, 'all', nobody)).toHaveLength(6);
  });
  it('shows Local, Plugin and claude.ai only when they hold something', () => {
    expect(mcpFilterTabs(servers, nobody).map((t) => `${t.label} ${t.count}`)).toEqual([
      'All 6', 'Needs you 4', 'Project 2', 'User 1', 'Local 1', 'Plugin 2',
    ]);
    expect(mcpFilterTabs([], nobody).map((t) => t.id)).toEqual(['all', 'needsYou', 'project', 'user']);
  });
});

describe('mcpSummary', () => {
  const list = (servers: McpManagedServer[], settling = false) => ({ servers, settling, checkedAt: 0 });
  it('counts only what is present', () => {
    const servers = [s('a', 'connected'), s('b', 'connected'), s('c', 'needsSignIn'), s('d', 'needsSignIn'), s('e', 'failed')];
    expect(mcpSummary(list(servers), nobody, 0)).toEqual({ kind: 'failed', text: '2 connected · 2 need sign-in · 1 failing · checked just now' });
    expect(mcpSummary(list([s('c', 'needsSignIn')]), nobody, 0).text).toBe('1 needs sign-in · checked just now');
  });
  it('does not ask twice for a server that waits for a browser', () => {
    expect(mcpSummary(list([s('c', 'needsSignIn')]), new Set(['c']), 0).text).toBe('checked just now');
  });
  it('ends with checking… while it settles', () => {
    expect(mcpSummary(list([s('a', 'connected'), s('b', 'checking')], true), nobody, 0)).toEqual({ kind: 'running', text: '1 connected · checking…' });
  });
  it('is quiet about an empty list', () => {
    expect(mcpSummary(list([]), nobody, 0)).toEqual({ kind: 'idle', text: 'checked just now' });
  });
});

it('mcpCheckedLabel reads just now under a minute, then minutes, then hours', () => {
  expect(mcpCheckedLabel(1000, 30_000)).toBe('checked just now');
  expect(mcpCheckedLabel(0, 2 * 60_000 + 5)).toBe('checked 2m ago');
  expect(mcpCheckedLabel(0, 3 * 3_600_000)).toBe('checked 3h ago');
});

it('each notice has one line and at most one action', () => {
  const cases: [McpNotice, string, string | null][] = [
    [{ kind: 'cliTooOld', found: '2.1.14', minimum: '2.1.63' }, '2.1.14', 'update'],
    [{ kind: 'cliUnsupported' }, 'does not let Francois', null],
    [{ kind: 'cliMissing' }, 'not installed', null],
    [{ kind: 'noAnswer' }, 'did not answer', 'retry'],
    [{ kind: 'folderNotTrusted' }, 'not trusted', 'trust'],
    [{ kind: 'projectFileUnreadable', file: '/x/.mcp.json' }, '/x/.mcp.json', null],
  ];
  for (const [notice, text, action] of cases) {
    const view = mcpNoticeView(notice);
    expect(view.text).toContain(text);
    expect(view.detail).toContain('without plugins');
    expect(view.action).toBe(action);
  }
  expect(mcpNoticeView({ kind: 'runtimeLimited', message: 'as given' })).toEqual({ text: 'as given', action: null });
});

describe('mcpAnnouncements', () => {
  const row = (text: string, extra: Partial<McpSpokenRow> = {}): McpSpokenRow => ({
    id: 'linear',
    name: 'linear',
    view: { text, tone: 'default' },
    settled: true,
    asked: false,
    ...extra,
  });
  it('says nothing when the page opens, then says each change', () => {
    const opening = mcpAnnouncements({}, [row('Checking…', { settled: false })]);
    const first = mcpAnnouncements(opening.after, [row('Needs sign-in')]);
    expect([opening.say, first.say]).toEqual([[], []]);
    const waiting = mcpAnnouncements(first.after, [row('Waiting for your browser…')]);
    expect(waiting.say).toEqual(['linear: waiting for your browser…']);
    expect(mcpAnnouncements(waiting.after, [row('Connected · signed in')]).say).toEqual(['linear: connected · signed in']);
  });
  it('skips the check in between, and keeps an error as it is', () => {
    const before = { linear: 'Connected' };
    const checking = mcpAnnouncements(before, [row('Checking…', { settled: false })]);
    expect(checking).toEqual({ after: before, say: [] });
    expect(mcpAnnouncements(before, [row('Could not reach x.', { view: { text: 'Could not reach x.', tone: 'danger' } })]).say).toEqual([
      'linear: Could not reach x.',
    ]);
    expect(mcpAnnouncements(before, [row('Connected')]).say).toEqual([]);
  });
  it('says how a sign-in ended, not only that one is needed again', () => {
    const view = { text: 'Sign-in expired', tone: 'attention', title: 'Linear refused the sign-in' } as const;
    expect(mcpAnnouncements({ linear: 'Waiting for your browser…' }, [row('', { view })]).say).toEqual(['Linear refused the sign-in']);
  });
  it('answers a retry even when nothing changed', () => {
    const retrying = mcpAnnouncements({ linear: 'Failed' }, [row('Checking…', { settled: false, asked: true })]);
    expect(mcpAnnouncements(retrying.after, [row('Failed')]).say).toEqual(['linear: failed']);
  });
});

describe('mcpReferenceSessionId', () => {
  const meta = (id: string, projectId: string | undefined, lastActivityAt: number) =>
    ({ id, projectId, lastActivityAt }) as unknown as SessionMeta;
  const sessions = [meta('a', 'p1', 10), meta('b', 'p1', 30), meta('c', 'p2', 50), meta('d', undefined, 99)];

  it('prefers the focused session when it belongs to the project', () => {
    expect(mcpReferenceSessionId(sessions, 'p1', 'a')).toBe('a');
  });
  it('else the project session active most recently', () => {
    expect(mcpReferenceSessionId(sessions, 'p1', 'c')).toBe('b');
    expect(mcpReferenceSessionId(sessions, 'p1', null)).toBe('b');
  });
  it('null when the project has no session, or no project is picked', () => {
    expect(mcpReferenceSessionId(sessions, 'p3', 'a')).toBeNull();
    expect(mcpReferenceSessionId(sessions, null, 'a')).toBeNull();
  });
});
