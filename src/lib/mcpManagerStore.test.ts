// mcp-manager §6 — what the store keeps when events, answers and snapshots cross.

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { McpEvent, McpManagedServer, McpSignIn, McpSnapshot, McpTarget } from '../../contract/mcp-manager';

type Handler = (e: { payload: McpEvent }) => void;
const bus: { handler: Handler | null } = { handler: null };
const calls: Array<{ cmd: string; input: Record<string, unknown> }> = [];
/** What each command answers; a function may hold the answer back. */
const replies: Record<string, () => unknown> = {};

vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (cmd: string, args: { input: Record<string, unknown> }) => {
    calls.push({ cmd, input: args.input });
    return (replies[cmd] ?? (() => ({ ok: true, data: null })))();
  },
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (_channel: string, handler: Handler) => {
    bus.handler = handler;
    return Promise.resolve(() => {});
  },
}));

const target: McpTarget = { kind: 'project', projectId: 'p', accountId: 'a' };
const other: McpTarget = { kind: 'project', projectId: 'p', accountId: 'b' };

const server = (id: string, status: McpManagedServer['status'] = 'needsSignIn'): McpManagedServer =>
  ({ id, name: id, status, scope: 'user', transport: 'http', launch: null, auth: 'signedOut', actions: {} }) as unknown as McpManagedServer;
const snapshot = (revision: number, servers = [server('linear'), server('figma')], extra: Partial<McpSnapshot> = {}): McpSnapshot => ({
  contextId: 'c1',
  revision,
  source: 'live',
  settling: false,
  checkedAt: 1,
  servers,
  signIns: [],
  ...extra,
});
const signIn = (serverId: string, phase: McpSignIn['phase'], extra: Partial<McpSignIn> = {}): McpSignIn => ({
  id: `s-${serverId}`,
  contextId: 'c1',
  serverId,
  serverName: serverId,
  accountId: 'a',
  phase,
  startedAt: 100,
  deadlineAt: 300_100,
  ...extra,
});
const emit = (e: McpEvent) => bus.handler?.({ payload: e });
const ok = (data: unknown) => () => ({ ok: true, data });
const fails = (error: object) => () => ({ ok: false, error });
const flush = () => new Promise((r) => setTimeout(r, 0));

/** An answer that arrives when the test says so. */
function held(cmd: string) {
  let release!: (value: unknown) => void;
  const reply = new Promise((r) => (release = r));
  replies[cmd] = () => reply;
  return release;
}

let m: typeof import('./mcpManagerStore');
const state = () => m.useMcpManagerStore.getState();
const mine = (serverId: string) => m.signInsOf(state(), target)[serverId];

beforeEach(async () => {
  calls.length = 0;
  bus.handler = null;
  for (const k of Object.keys(replies)) delete replies[k];
  vi.resetModules();
  m = await import('./mcpManagerStore');
  replies.mcp_watch = ok({ watchId: 'w1', snapshot: snapshot(1) });
});

async function watching() {
  const stop = m.watchMcp(target, () => {});
  await flush();
  return stop;
}

describe('watching', () => {
  it('subscribes before it watches, and lets go of the watch', async () => {
    let subscribed = false;
    replies.mcp_watch = () => {
      subscribed = bus.handler !== null;
      return { ok: true, data: { watchId: 'w1', snapshot: snapshot(1) } };
    };
    const stop = await watching();
    expect(subscribed).toBe(true);
    expect(m.snapshotOf(state(), target)?.revision).toBe(1);
    stop();
    expect(calls[calls.length - 1]).toEqual({ cmd: 'mcp_unwatch', input: { watchId: 'w1' } });
  });

  it('lets go of a watch that answers after the page closed', async () => {
    const release = held('mcp_watch');
    const stop = await watching();
    stop();
    expect(calls.map((c) => c.cmd)).toEqual(['mcp_watch']);
    release({ ok: true, data: { watchId: 'late', snapshot: snapshot(1) } });
    await flush();
    expect(calls[calls.length - 1]).toEqual({ cmd: 'mcp_unwatch', input: { watchId: 'late' } });
  });

  it('reports a target that no longer exists, and a core that does not answer', async () => {
    const seen: string[] = [];
    replies.mcp_watch = fails({ code: 'PROJECT_NOT_FOUND', message: 'gone' });
    m.watchMcp(target, (e) => seen.push(e.code));
    replies.mcp_watch = () => Promise.reject(new Error('dead'));
    m.watchMcp(target, (e) => seen.push(e.code));
    await flush();
    expect(seen).toContain('INTERNAL');
  });

  it('keeps the highest revision, and never mixes two accounts', async () => {
    await watching();
    emit({ type: 'snapshot', snapshot: snapshot(5, [server('new')]) });
    emit({ type: 'snapshot', snapshot: snapshot(4, [server('old')]) });
    emit({ type: 'snapshot', snapshot: { ...snapshot(9, [server('theirs')]), contextId: 'c2' } });
    expect(m.snapshotOf(state(), target)?.servers.map((s) => s.id)).toEqual(['new']);
    expect(m.snapshotOf(state(), other)).toBeNull();
    expect(m.snapshotOf(state(), null)).toBeNull();
  });
});

describe('signing in', () => {
  it('is asked for at once, then follows the events', async () => {
    await watching();
    const release = held('mcp_sign_in');
    const started = m.startMcpSignIn(target, 'linear');
    expect(state().requests[m.serverKey(target, 'linear')]).toEqual({ state: 'asking' });
    await flush();
    emit({ type: 'signIn', signIn: signIn('linear', 'starting') });
    emit({ type: 'signIn', signIn: signIn('linear', 'waiting') });
    // The answer was written before those events were: it must not take the phase back.
    release({ ok: true, data: signIn('linear', 'starting') });
    await started;
    expect(mine('linear').phase).toBe('waiting');
    expect(state().requests).toEqual({});
    emit({ type: 'signIn', signIn: signIn('linear', 'connected') });
    expect(mine('linear').phase).toBe('connected');
  });

  it('keeps two sign-ins apart', async () => {
    await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'waiting') });
    emit({ type: 'signIn', signIn: signIn('figma', 'waiting') });
    emit({ type: 'signIn', signIn: signIn('linear', 'ended', { reason: 'refused' }) });
    expect(mine('linear')).toMatchObject({ phase: 'ended', reason: 'refused' });
    expect(mine('figma').phase).toBe('waiting');
  });

  it('does not start a second one for a server that is waiting', async () => {
    await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'waiting') });
    await m.startMcpSignIn(target, 'linear');
    expect(calls.some((c) => c.cmd === 'mcp_sign_in')).toBe(false);
  });

  it('keeps why the last one ended, until the next one or a connection', async () => {
    await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'ended', { reason: 'timedOut' }) });
    emit({ type: 'snapshot', snapshot: snapshot(2) });
    expect(mine('linear').reason).toBe('timedOut');
    // A list made while it was still waiting arrives late.
    emit({ type: 'snapshot', snapshot: snapshot(3, undefined, { signIns: [signIn('linear', 'waiting')] }) });
    expect(mine('linear').phase).toBe('ended');

    replies.mcp_sign_in = ok(signIn('linear', 'starting', { id: 'again', startedAt: 200 }));
    await m.startMcpSignIn(target, 'linear');
    expect(mine('linear')).toMatchObject({ id: 'again', phase: 'starting' });
    // The first attempt has nothing more to say.
    emit({ type: 'signIn', signIn: signIn('linear', 'ended', { reason: 'stopped' }) });
    expect(mine('linear').id).toBe('again');

    emit({ type: 'signIn', signIn: signIn('linear', 'ended', { id: 'again', startedAt: 200, reason: 'refused' }) });
    emit({ type: 'snapshot', snapshot: snapshot(4, [server('linear', 'connected')]) });
    expect(mine('linear')).toBeUndefined();
  });

  it('finds the sign-ins that were already in progress when the page opens', async () => {
    replies.mcp_watch = ok({ watchId: 'w1', snapshot: snapshot(1, undefined, { signIns: [signIn('figma', 'waiting')] }) });
    await watching();
    expect(mine('figma').phase).toBe('waiting');
  });

  it('says why it could not start', async () => {
    replies.mcp_sign_in = fails({ code: 'MCP_ERROR', message: 'no', detail: { reason: 'cliFailed' } });
    await m.startMcpSignIn(target, 'linear');
    expect(state().requests[m.serverKey(target, 'linear')]).toMatchObject({ state: 'failed', error: { message: 'no' } });
  });

  it('reads the list again when the server turns out to be connected', async () => {
    replies.mcp_sign_in = fails({ code: 'MCP_ERROR', message: 'x', detail: { reason: 'alreadyConnected' } });
    replies.mcp_refresh = ok(snapshot(7, [server('linear', 'connected')]));
    await m.startMcpSignIn(target, 'linear');
    expect(state().requests).toEqual({});
    expect(m.snapshotOf(state(), target)?.servers[0].status).toBe('connected');
  });
});

describe('cancelling', () => {
  it('names the sign-in and the reason, and leaves the others', async () => {
    await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'waiting') });
    emit({ type: 'signIn', signIn: signIn('figma', 'waiting') });
    await m.cancelMcpSignIn(target, 'linear', 'user');
    expect(calls.filter((c) => c.cmd === 'mcp_sign_in_cancel')).toEqual([
      { cmd: 'mcp_sign_in_cancel', input: { signInId: 's-linear', reason: 'user' } },
    ]);
  });

  it('waits for the id of one that has none yet', async () => {
    const release = held('mcp_sign_in');
    const started = m.startMcpSignIn(target, 'linear');
    await flush();
    await m.cancelMcpSignIn(target, 'linear', 'accountChanged');
    expect(calls.some((c) => c.cmd === 'mcp_sign_in_cancel')).toBe(false);
    release({ ok: true, data: signIn('linear', 'starting') });
    await started;
    expect(calls[calls.length - 1]).toEqual({ cmd: 'mcp_sign_in_cancel', input: { signInId: 's-linear', reason: 'accountChanged' } });
  });

  it('still learns why it ended once the page watches the other account', async () => {
    const stop = await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'waiting') });
    const cancelled = m.cancelMcpSignIn(target, 'linear', 'accountChanged');
    stop();
    replies.mcp_watch = ok({ watchId: 'w2', snapshot: snapshot(1, undefined, { contextId: 'c2' }) });
    m.watchMcp(other, () => {});
    await cancelled;
    await flush();
    emit({ type: 'signIn', signIn: signIn('linear', 'ended', { reason: 'accountChanged' }) });
    expect(mine('linear')).toMatchObject({ phase: 'ended', reason: 'accountChanged' });
    expect(m.signInsOf(state(), other)).toEqual({});
  });

  it('does nothing to one that is over', async () => {
    await watching();
    emit({ type: 'signIn', signIn: signIn('linear', 'connected') });
    await m.cancelMcpSignIn(target, 'linear', 'user');
    expect(calls.some((c) => c.cmd === 'mcp_sign_in_cancel')).toBe(false);
  });
});

describe('commands on a server', () => {
  it('shows what was asked at once, and drops it with the answer, good or bad', async () => {
    const key = m.serverKey(target, 'linear');
    const release = held('mcp_set_enabled');
    const done = m.setMcpServerEnabled(target, 'linear', false);
    expect(state().pending[key]).toEqual({ kind: 'toggle', enabled: false });
    expect(await m.setMcpServerEnabled(target, 'linear', true)).toBeNull();
    release({ ok: false, error: { code: 'MCP_ERROR', message: 'no' } });
    expect(await done).toMatchObject({ ok: false });
    expect(state().pending).toEqual({});
  });

  it.each([
    ['mcp_reconnect_server', () => m.reconnectMcpServer(target, 'linear'), {}],
    ['mcp_decide_server', () => m.decideMcpServer(target, 'linear', 'refuse'), { decision: 'refuse' }],
    ['mcp_sign_out', () => m.signOutOfMcpServer(target, 'linear'), {}],
    ['mcp_remove_server', () => m.removeMcpServer(target, 'linear'), {}],
  ])('%s puts its snapshot in the store', async (cmd, act, extra) => {
    replies[cmd] = ok(snapshot(3, []));
    await act();
    expect(calls).toEqual([{ cmd, input: { target, serverId: 'linear', ...extra } }]);
    expect(m.snapshotOf(state(), target)?.revision).toBe(3);
  });

  it('refreshes and trusts by target', async () => {
    replies.mcp_refresh = ok(snapshot(3));
    replies.mcp_trust_folder = ok(snapshot(4));
    await m.refreshMcp(target);
    await m.trustMcpFolder(target);
    expect(calls.map((c) => c.cmd)).toEqual(['mcp_refresh', 'mcp_trust_folder']);
    expect(m.snapshotOf(state(), target)?.revision).toBe(4);
  });
});
