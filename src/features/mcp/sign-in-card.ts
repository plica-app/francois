// mcp-manager FR-61 to FR-65 — the session's sign-in card (screen 84), without its drawing: which
// servers it names, what it says, and what it remembers. McpSignInCard.tsx draws it.
//
// Nothing here is persisted: the card is derived from what the session's servers say, and the memory
// (a closed card, a sign-in already told) lives as long as the app. It is kept by session and not in
// the component, because a transcript is unmounted when enough others have been opened.

import { create } from 'zustand';
import type { McpServerInfo, SessionId } from '../../../contract/common';
import type { McpSignIn, McpTarget } from '../../../contract/mcp-manager';
import { mcpList } from '../../lib/api';
import { signInsOf, snapshotOf, startMcpSignIn, useMcpManagerStore } from '../../lib/mcpManagerStore';
import { subscribeSessionEvents } from '../../lib/session-events';
import { startMcpFeed } from './mcp-feed';
import { signInInProgress } from './sign-in';
import type { McpServerActivity } from './useMcpManager';

// ---------- memory ----------

interface Remembered {
  /** `asked`: on the card. `closed`: ✕. `connected`: the card says so. `settled`: it said so, and folded. */
  state: 'asked' | 'closed' | 'connected' | 'settled';
  /** The last successful sign-in already taken into account. */
  seen: string | null;
  /** After a sign-in: the session's own state has left `needsAuth` since. */
  left: boolean;
}

/** By server name, the full one of the CLI. A server that asks for nothing is not in it. */
export type SignInMemory = Readonly<Record<string, Remembered>>;

type SignIns = Readonly<Record<string, McpSignIn>>;

const doneId = (signIn: McpSignIn | undefined) => (signIn?.phase === 'connected' ? signIn.id : null);

function next(before: Remembered | undefined, status: McpServerInfo['status'] | undefined, done: string | null): Remembered | null {
  const owed = status === 'needsAuth';
  // Each turn is a new process, whose servers may read `connecting` first: that says nothing yet.
  const left = !owed && status !== 'connecting';
  if (!before) return owed ? { state: 'asked', seen: done, left: false } : null;
  if (before.state === 'asked' || before.state === 'closed') {
    if (done && done !== before.seen) return { state: before.state === 'asked' ? 'connected' : 'settled', seen: done, left };
    return left ? null : before;
  }
  if (before.left && owed) return { state: 'asked', seen: done, left: false };
  if (left && before.state === 'settled') return null;
  return left && !before.left ? { ...before, left } : before;
}

/** What the session says now, applied to what was known. The same object when nothing changed. */
export function observed(memory: SignInMemory, servers: readonly McpServerInfo[], signIns: SignIns): SignInMemory {
  const after: Record<string, Remembered> = {};
  const status = new Map(servers.map((s) => [s.name, s.status]));
  const names = new Set([...Object.keys(memory), ...status.keys()]);
  let changed = false;
  for (const name of names) {
    const entry = next(memory[name], status.get(name), doneId(signIns[name]));
    if (entry) after[name] = entry;
    if (entry !== (memory[name] ?? null)) changed = true;
  }
  return changed ? after : memory;
}

const moved = (memory: SignInMemory, names: readonly string[], from: Remembered['state'], to: Remembered['state']): SignInMemory =>
  Object.fromEntries(Object.entries(memory).map(([name, e]) => [name, names.includes(name) && e.state === from ? { ...e, state: to } : e]));

/** FR-64: ✕, for the servers the card names. */
export const closedMemory = (memory: SignInMemory, names: readonly string[]) => moved(memory, names, 'asked', 'closed');

/** FR-63: the card has said that these are connected. */
export const foldedMemory = (memory: SignInMemory, names: readonly string[]) => moved(memory, names, 'connected', 'settled');

// ---------- what a server is, from its name alone ----------
//
// A session's row carries no rights, and only the CLI's list has them, at the cost of a process. These
// two prefixes are Claude Code's own; a name typed by the user holds neither ':' nor a space (FR-47).

const PLUGIN = /^plugin:[^:]+:(.+)$/;

export const serverDisplayName = (id: string): string => PLUGIN.exec(id)?.[1] ?? id;

/** `connector`: signed in to on claude.ai only (FR-16). `canSetClientId`: its entry can be edited (FR-14). */
export function signInRoute(id: string): { connector: boolean; canSetClientId: boolean } {
  const connector = id.startsWith('claude.ai ');
  return { connector, canSetClientId: !connector && !PLUGIN.test(id) };
}

/** "linear and figma"; past three, "linear, figma and 2 more". */
export function namesOf(names: readonly string[]): string {
  if (names.length < 2) return names[0] ?? '';
  const shown = names.length > 3 ? [...names.slice(0, 2), `${names.length - 2} more`] : names;
  return `${shown.slice(0, -1).join(', ')} and ${shown[shown.length - 1]}`;
}

// ---------- the card ----------

interface CardText {
  /** The servers it names: what ✕ closes. */
  servers: string[];
  title: string;
  text: string;
  /** The ones it says are connected: what folds after FOLD_AFTER_MS. */
  connected: string[];
}

export type SignInCardView =
  | (CardText & { kind: 'one'; serverId: string; waiting: boolean })
  | (CardText & { kind: 'several' })
  | (CardText & { kind: 'connected' });

/** How long the card says that a server is connected. */
export const FOLD_AFTER_MS = 5000;

export const WAITING_TEXT = 'Waiting for your browser…';

export function signInCardView(
  memory: SignInMemory,
  servers: readonly McpServerInfo[],
  activity: (serverId: string) => McpServerActivity,
): SignInCardView | null {
  const asked = servers.filter((s) => s.status === 'needsAuth' && memory[s.name]?.state === 'asked').map((s) => s.name);
  const connected = Object.keys(memory).filter((name) => memory[name].state === 'connected');
  const told = namesOf(connected.map(serverDisplayName));
  const arrives = `${connected.length > 1 ? 'Their' : 'Its'} tools arrive with your next message.`;
  const toldTitle = `${told} ${connected.length > 1 ? 'are' : 'is'} connected.`;
  if (asked.length === 0) {
    return connected.length === 0 ? null : { kind: 'connected', servers: connected, connected, title: toldTitle, text: arrives };
  }

  const waiting = asked.filter((name) => {
    const { signIn, request } = activity(name);
    return signInInProgress(signIn, request);
  });
  const names = namesOf(asked.map(serverDisplayName));
  const news = connected.length > 0 ? `${toldTitle} ${arrives}` : null;
  if (asked.length === 1) {
    return {
      kind: 'one',
      servers: asked,
      connected,
      serverId: asked[0],
      waiting: waiting.length > 0,
      title: `${names} needs you to sign in`,
      text: waiting.length > 0 ? WAITING_TEXT : (news ?? 'Claude is working without its tools.'),
    };
  }
  const browser = waiting.length > 0 ? `Waiting for your browser to sign in to ${namesOf(waiting.map(serverDisplayName))}…` : null;
  return {
    kind: 'several',
    servers: asked,
    connected,
    title: `${names} need you to sign in`,
    text: news ?? browser ?? 'Claude is working without their tools.',
  };
}

// ---------- following a session ----------

interface FollowedSession {
  servers: McpServerInfo[];
  memory: SignInMemory;
}

export const useSignInCards = create<{ sessions: Readonly<Record<SessionId, FollowedSession>> }>(() => ({ sessions: {} }));

const { getState: get, setState: set } = useSignInCards;

export const sessionTarget = (sessionId: SessionId): McpTarget => ({ kind: 'session', sessionId });

const signInsHere = (sessionId: SessionId) => signInsOf(useMcpManagerStore.getState(), sessionTarget(sessionId));

function put(sessionId: SessionId, change: (s: FollowedSession) => FollowedSession): void {
  set(({ sessions }) => {
    const before = sessions[sessionId];
    if (!before) return {};
    const after = change(before);
    return after.servers === before.servers && after.memory === before.memory ? {} : { sessions: { ...sessions, [sessionId]: after } };
  });
}

/**
 * Hear a session's servers from now on. It goes on when the transcript is unmounted, until the session
 * is removed: a closed card must still learn that a server has left `needsAuth` (FR-64). One handler
 * on the session router and one read; no process is started.
 */
export function followSignInCard(sessionId: SessionId): void {
  if (get().sessions[sessionId]) return;
  set(({ sessions }) => ({ sessions: { ...sessions, [sessionId]: { servers: [], memory: {} } } }));

  const stopFeed = startMcpFeed({
    sessionId,
    subscribe: (callback) =>
      subscribeSessionEvents(sessionId, (e) => {
        if (e.type === 'session.removed') stop();
        else callback(e);
      }),
    fetch: () => mcpList(sessionId),
    setServers: (action) =>
      put(sessionId, (s) => {
        const servers = typeof action === 'function' ? action(s.servers) : action;
        return { servers, memory: observed(s.memory, servers, signInsHere(sessionId)) };
      }),
    // The live updates still come, and they are all the card needs.
    onError: () => undefined,
    onLoaded: () => undefined,
  });
  const stopSignIns = useMcpManagerStore.subscribe((state, previous) => {
    if (state.signIns === previous.signIns && state.contexts === previous.contexts) return;
    put(sessionId, (s) => ({ ...s, memory: observed(s.memory, s.servers, signInsHere(sessionId)) }));
  });
  function stop() {
    stopFeed();
    stopSignIns();
    set(({ sessions }) => {
      const { [sessionId]: _gone, ...rest } = sessions;
      return { sessions: rest };
    });
  }
}

export const closeSignInCard = (sessionId: SessionId, names: readonly string[]) =>
  put(sessionId, (s) => ({ ...s, memory: closedMemory(s.memory, names) }));

export const foldSignInCard = (sessionId: SessionId, names: readonly string[]) =>
  put(sessionId, (s) => ({ ...s, memory: foldedMemory(s.memory, names) }));

/**
 * Start a sign-in for the session, or join the one in progress. When it turns out that Claude Code is
 * connected already, no sign-in happens and no event says so: the card is told here.
 */
export async function signInFromSession(sessionId: SessionId, serverId: string): Promise<void> {
  const target = sessionTarget(sessionId);
  await startMcpSignIn(target, serverId);
  const state = useMcpManagerStore.getState();
  if (signInsOf(state, target)[serverId]) return;
  if (snapshotOf(state, target)?.servers.find((s) => s.id === serverId)?.status !== 'connected') return;
  put(sessionId, (s) => ({ ...s, memory: moved(s.memory, [serverId], 'asked', 'connected') }));
}

/** The roster opens its row on ⏎ from a window listener: a button of ours must not also do that. */
export function keepEnter(e: { key: string; stopPropagation: () => void }) {
  if (e.key === 'Enter') e.stopPropagation();
}
