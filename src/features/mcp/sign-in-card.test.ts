import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { McpServerInfo, SessionEvent } from '../../../contract/common';
import type { McpSignIn } from '../../../contract/mcp-manager';
import type { McpServerActivity } from './useMcpManager';

let emit: (e: SessionEvent) => void = () => undefined;
let listed: McpServerInfo[] = [];
const unlisten = vi.fn();
vi.mock('../../lib/session-events', () => ({
  subscribeSessionEvents: vi.fn((_id: string, cb: (e: SessionEvent) => void) => {
    emit = cb;
    return Promise.resolve(unlisten);
  }),
}));
vi.mock('../../lib/api', () => ({ mcpList: vi.fn(() => Promise.resolve({ ok: true, data: listed })) }));
vi.mock('../../lib/mcp-api', () => ({
  onMcpEvent: vi.fn(() => Promise.resolve(() => undefined)),
  mcpSignIn: vi.fn(() => Promise.resolve({ ok: false, error: { code: 'INVALID_ARGUMENT', message: 'm', detail: { reason: 'alreadyConnected' } } })),
  mcpRefresh: vi.fn(() => Promise.resolve({ ok: true, data: { contextId: 'c4', revision: 1, servers: [{ id: 'linear', status: 'connected' }], signIns: [] } })),
}));

import {
  closeSignInCard,
  closedMemory,
  foldedMemory,
  followSignInCard,
  namesOf,
  observed,
  serverDisplayName,
  signInCardView,
  signInFromSession,
  signInRoute,
  useSignInCards,
  type SignInMemory,
} from './sign-in-card';

const row = (name: string, status: McpServerInfo['status']): McpServerInfo => ({ name, status });
const attempt = (serverId: string, phase: McpSignIn['phase'], id = 'a1'): McpSignIn => ({
  id,
  contextId: 'c',
  serverId,
  serverName: serverId,
  accountId: 'acc',
  phase,
  startedAt: 0,
  deadlineAt: 1,
});
type SignIns = Record<string, McpSignIn>;
const none: SignIns = {};
const activity =
  (signIns: SignIns = none) =>
  (serverId: string): McpServerActivity => ({ signIn: signIns[serverId], request: undefined, pending: undefined });

/** Each step is what the session says next. */
const run = (steps: [McpServerInfo[], SignIns?][], from: SignInMemory = {}) =>
  steps.reduce((memory, [rows, signIns]) => observed(memory, rows, signIns ?? none), from);
const view = (memory: SignInMemory, rows: McpServerInfo[], signIns?: SignIns) => signInCardView(memory, rows, activity(signIns));

describe('what the card says', () => {
  it('shows one server, and nothing while none needs a sign-in', () => {
    const quiet = [row('linear', 'connected'), row('jira', 'error'), row('repo', 'pending')];
    expect(view(run([[quiet]]), quiet)).toBeNull();
    const rows = [row('linear', 'needsAuth')];
    expect(view(run([[rows]]), rows)).toMatchObject({
      kind: 'one',
      serverId: 'linear',
      title: 'linear needs you to sign in',
      text: 'Claude is working without its tools.',
      waiting: false,
    });
  });

  it('is one card for several servers, and grows and shrinks with them', () => {
    const two = [row('linear', 'needsAuth'), row('plugin:design:figma', 'needsAuth')];
    const memory = run([[two]]);
    expect(view(memory, two)).toMatchObject({
      kind: 'several',
      title: 'linear and figma need you to sign in',
      text: 'Claude is working without their tools.',
    });
    const three = [...two, row('notion', 'needsAuth')];
    expect(view(observed(memory, three, none), three)?.title).toBe('linear, figma and notion need you to sign in');
    const one = [row('linear', 'disabled'), two[1]];
    expect(view(observed(memory, one, none), one)).toMatchObject({ kind: 'one', serverId: 'plugin:design:figma' });
  });

  it('follows the sign-in, then says when the tools arrive, then folds', () => {
    const owed = [row('linear', 'needsAuth')];
    let memory = run([[owed]]);
    expect(view(memory, owed, { linear: attempt('linear', 'waiting') })).toMatchObject({
      kind: 'one',
      text: 'Waiting for your browser…',
      waiting: true,
    });
    const signIns = { linear: attempt('linear', 'connected') };
    // The end of the sign-in arrives before the session's own state.
    memory = observed(memory, owed, signIns);
    const said = { kind: 'connected', servers: ['linear'], title: 'linear is connected.', text: 'Its tools arrive with your next message.' };
    expect(view(memory, owed, signIns)).toMatchObject(said);
    const after = [row('linear', 'approved')];
    memory = observed(memory, after, signIns);
    expect(view(memory, after, signIns)).toMatchObject(said);
    memory = foldedMemory(memory, ['linear']);
    expect(view(memory, after, signIns)).toBeNull();
    // The next message connects it for good, then a later one loses the sign-in.
    memory = run([[[row('linear', 'connecting')], signIns], [[row('linear', 'connected')], signIns], [owed, signIns]], memory);
    expect(view(memory, owed, signIns)).toMatchObject({ kind: 'one', waiting: false });
  });

  it('folded before the session heard of it, it does not ask again', () => {
    const owed = [row('linear', 'needsAuth')];
    const signIns = { linear: attempt('linear', 'connected') };
    const memory = foldedMemory(run([[owed], [owed, signIns]]), ['linear']);
    expect(view(observed(memory, owed, signIns), owed, signIns)).toBeNull();
  });

  it('says that one is connected while the other still waits', () => {
    const rows = [row('linear', 'approved'), row('figma', 'needsAuth')];
    const signIns = { linear: attempt('linear', 'connected') };
    const memory = observed(run([[[row('linear', 'needsAuth'), row('figma', 'needsAuth')]]]), rows, signIns);
    expect(view(memory, rows, signIns)).toMatchObject({
      kind: 'one',
      serverId: 'figma',
      text: 'linear is connected. Its tools arrive with your next message.',
    });
  });

  it('turned off, or connected from elsewhere, it goes without a word', () => {
    const owed = [row('linear', 'needsAuth')];
    for (const status of ['disabled', 'approved', 'connected'] as const) {
      const rows = [row('linear', status)];
      expect(view(run([[owed], [rows]]), rows)).toBeNull();
    }
    expect(view(run([[owed], [[]]]), [])).toBeNull(); // removed
  });

  it('an old sign-in does not hide a new need', () => {
    const owed = [row('linear', 'needsAuth')];
    const old = { linear: attempt('linear', 'connected', 'old') };
    expect(view(run([[owed, old]]), owed, old)).toMatchObject({ kind: 'one' });
  });
});

describe('closing it', () => {
  const owed = [row('linear', 'needsAuth')];
  const closed = closedMemory(run([[owed]]), ['linear']);

  it('a new message that finds the same state shows nothing', () => {
    expect(view(closed, owed)).toBeNull();
    // Each turn is a new process: it reads the server as starting, then as needing a sign-in again.
    const memory = run([[owed], [[row('linear', 'connecting')]], [owed], [[row('linear', 'connecting')]], [owed]], closed);
    expect(view(memory, owed)).toBeNull();
  });

  it('comes back when the server left that state and returned to it', () => {
    expect(view(run([[[row('linear', 'connected')]], [owed]], closed), owed)).toMatchObject({ kind: 'one' });
  });

  it('another server shows a card for that one only', () => {
    const rows = [...owed, row('figma', 'needsAuth')];
    expect(view(observed(closed, rows, none), rows)).toMatchObject({ kind: 'one', serverId: 'figma' });
  });

  it('stays closed when the sign-in is made from another place', () => {
    const signIns = { linear: attempt('linear', 'connected') };
    const memory = observed(closed, owed, signIns);
    expect(view(memory, owed, signIns)).toBeNull();
    const rows = [row('linear', 'approved')];
    expect(view(observed(memory, rows, signIns), rows, signIns)).toBeNull();
  });
});

describe('names', () => {
  it('shows a server without its plugin, and lists at most three', () => {
    expect(serverDisplayName('plugin:design:figma')).toBe('figma');
    expect(serverDisplayName('claude.ai Figma')).toBe('claude.ai Figma');
    expect(namesOf(['a'])).toBe('a');
    expect(namesOf(['a', 'b', 'c', 'd', 'e'])).toBe('a, b and 3 more');
  });

  it('knows which window a server can have', () => {
    expect(signInRoute('linear')).toEqual({ connector: false, canSetClientId: true });
    expect(signInRoute('plugin:design:figma')).toEqual({ connector: false, canSetClientId: false });
    expect(signInRoute('claude.ai Figma')).toEqual({ connector: true, canSetClientId: false });
  });
});

describe('following a session', () => {
  const tick = () => new Promise((resolve) => setTimeout(resolve, 0));
  const shown = (id: string) => {
    const s = useSignInCards.getState().sessions[id];
    return s ? signInCardView(s.memory, s.servers, activity()) : null;
  };
  const say = (sessionId: string, server: McpServerInfo) => emit({ type: 'mcp.update', sessionId, server });

  beforeEach(() => {
    useSignInCards.setState({ sessions: {} });
    unlisten.mockClear();
    listed = [];
  });

  it('starts from what the core holds, so a new app shows nothing until a turn speaks', async () => {
    listed = [row('linear', 'connecting')];
    followSignInCard('s1');
    await tick();
    expect(shown('s1')).toBeNull();
    say('s1', row('linear', 'needsAuth'));
    expect(shown('s1')).toMatchObject({ kind: 'one' });
    emit({ type: 'session.removed', sessionId: 's1' });
  });

  it('remembers a closed card while no transcript is on screen, and still hears the server leave', async () => {
    listed = [row('linear', 'needsAuth')];
    followSignInCard('s2');
    await tick();
    closeSignInCard('s2', ['linear']);
    expect(shown('s2')).toBeNull();
    followSignInCard('s2'); // the transcript mounts again
    await tick();
    expect(shown('s2')).toBeNull();
    say('s2', row('linear', 'connected'));
    say('s2', row('linear', 'needsAuth'));
    expect(shown('s2')).toMatchObject({ kind: 'one' });
    emit({ type: 'session.removed', sessionId: 's2' });
  });

  it('says it is connected when Claude Code was already, although no sign-in event comes', async () => {
    listed = [row('linear', 'needsAuth')];
    followSignInCard('s4');
    await tick();
    await signInFromSession('s4', 'linear');
    const { memory, servers } = useSignInCards.getState().sessions.s4;
    expect(signInCardView(memory, servers, () => ({}) as McpServerActivity)?.kind).toBe('connected');
    emit({ type: 'session.removed', sessionId: 's4' });
  });

  it('forgets a removed session', async () => {
    listed = [row('linear', 'needsAuth')];
    followSignInCard('s3');
    await tick();
    emit({ type: 'session.removed', sessionId: 's3' });
    await tick();
    expect(useSignInCards.getState().sessions.s3).toBeUndefined();
    expect(unlisten).toHaveBeenCalled();
  });
});
