// mcp-manager §6 — the frontend mirror of the core's MCP contexts: the last snapshot and the last
// sign-in of each server, by `contextId`. Memory only. Every surface that shows MCP servers for a
// project, an account or a session (Settings, window 82, the session card) reads this one store.
//
// What is NOT here, by design (FR-42, FR-58): the pasted address and typed secrets. They live in the
// component that holds the field, and go to the core once.
//
// Components read with `useMcpManagerStore` and the selectors below; they act with the functions at
// the end, which never reject and put the answer in the store.

import { create } from 'zustand';
import type { AppError, Result } from '../../contract/common';
import type {
  McpContextId,
  McpErrorDetail,
  McpEvent,
  McpSignIn,
  McpSignInCancelInput,
  McpSnapshot,
  McpTarget,
} from '../../contract/mcp-manager';
import {
  mcpDecideServer,
  mcpReconnectServer,
  mcpRefresh,
  mcpRemoveServer,
  mcpSetEnabled,
  mcpSignIn,
  mcpSignInCancel,
  mcpSignOut,
  mcpTrustFolder,
  mcpUnwatch,
  mcpWatch,
  onMcpEvent,
} from './mcp-api';

/** A command on one server that has not answered yet. */
export type McpPending =
  | { kind: 'toggle'; enabled: boolean }
  | { kind: 'reconnect' }
  | { kind: 'decide' }
  | { kind: 'signOut' }
  | { kind: 'remove' };

/** A sign-in that was asked for and has no id yet (`mcp_sign_in` settles the server first), or that could not start. */
export type McpSignInRequest = { state: 'asking'; cancel?: McpSignInCancelInput['reason'] } | { state: 'failed'; error: AppError };

export interface McpManagerState {
  /** Which context a target resolved to; the core mints the ids. */
  contexts: Readonly<Record<string, McpContextId>>;
  snapshots: Readonly<Record<McpContextId, McpSnapshot>>;
  /** The latest sign-in of each server, by context then server. The last one that ended stays, for FR-43. */
  signIns: Readonly<Record<McpContextId, Readonly<Record<string, McpSignIn>>>>;
  /** By `serverKey`. */
  requests: Readonly<Record<string, McpSignInRequest>>;
  /** By `serverKey`. */
  pending: Readonly<Record<string, McpPending>>;
  applyEvent: (e: McpEvent) => void;
}

export function targetKey(target: McpTarget): string {
  return target.kind === 'project' ? `project ${target.projectId} ${target.accountId}` : `session ${target.sessionId}`;
}

export const serverKey = (target: McpTarget, serverId: string): string => `${targetKey(target)} ${serverId}`;

export const signInIsOver = (s: McpSignIn): boolean => s.phase === 'connected' || s.phase === 'ended';

// ---------- merging what arrives ----------

/** Keep the highest `revision` of a context; an older snapshot that arrives late is dropped. */
export function withSnapshot(state: McpManagerState, snapshot: McpSnapshot): Partial<McpManagerState> {
  const id = snapshot.contextId;
  const known = state.snapshots[id];
  if (known && known.revision >= snapshot.revision) return {};
  const signIns = { ...state.signIns[id] };
  // The end of a sign-in only comes as an event, so the list may fill a gap but never overrules one.
  for (const s of snapshot.signIns) {
    const mine = signIns[s.serverId];
    if (!mine || (mine.id !== s.id && mine.startedAt < s.startedAt)) signIns[s.serverId] = s;
  }
  // An old failure says nothing once the server is connected, or gone.
  for (const [serverId, s] of Object.entries(signIns)) {
    const server = snapshot.servers.find((x) => x.id === serverId);
    if (s.phase === 'ended' && (!server || server.status === 'connected')) delete signIns[serverId];
  }
  return { snapshots: { ...state.snapshots, [id]: snapshot }, signIns: { ...state.signIns, [id]: signIns } };
}

/** `gap`: a command's answer, which the events may have overtaken. */
export function withSignIn(state: McpManagerState, signIn: McpSignIn, gap = false): Partial<McpManagerState> {
  const mine = state.signIns[signIn.contextId]?.[signIn.serverId];
  if (mine) {
    if (mine.id === signIn.id ? gap || signInIsOver(mine) : mine.startedAt > signIn.startedAt) return {};
  }
  const context = { ...state.signIns[signIn.contextId], [signIn.serverId]: signIn };
  return { signIns: { ...state.signIns, [signIn.contextId]: context } };
}

export const useMcpManagerStore = create<McpManagerState>((set) => ({
  contexts: {},
  snapshots: {},
  signIns: {},
  requests: {},
  pending: {},
  applyEvent: (e) => set((s) => (e.type === 'snapshot' ? withSnapshot(s, e.snapshot) : withSignIn(s, e.signIn))),
}));

const { getState: get, setState: set } = useMcpManagerStore;

// ---------- reading ----------

const NO_SIGN_INS: Readonly<Record<string, McpSignIn>> = {};

export function snapshotOf(s: McpManagerState, target: McpTarget | null): McpSnapshot | null {
  const id = target && s.contexts[targetKey(target)];
  return (id && s.snapshots[id]) || null;
}

/** By server id. The same object until one of them changes. */
export function signInsOf(s: McpManagerState, target: McpTarget | null): Readonly<Record<string, McpSignIn>> {
  const id = target && s.contexts[targetKey(target)];
  return (id && s.signIns[id]) || NO_SIGN_INS;
}

// ---------- talking to the core ----------

function without<T>(record: Readonly<Record<string, T>>, key: string): Record<string, T> {
  const { [key]: _gone, ...rest } = record;
  return rest;
}

/** A command never rejects for a domain failure; a dead core reads as one. */
async function answer<T>(call: Promise<Result<T>>): Promise<Result<T>> {
  try {
    return await call;
  } catch {
    return { ok: false, error: { code: 'INTERNAL', message: 'Could not reach the core' } };
  }
}

let listening: Promise<unknown> | null = null;

/** One subscription for the app's life: a sign-in goes on when no page is open. */
function listen(): Promise<unknown> {
  listening ??= onMcpEvent((e) => get().applyEvent(e)).catch(() => {
    listening = null;
  });
  return listening;
}

function take(target: McpTarget, snapshot: McpSnapshot): void {
  set((s) => ({ contexts: { ...s.contexts, [targetKey(target)]: snapshot.contextId }, ...withSnapshot(s, snapshot) }));
}

/** Follow a target's servers until the returned function is called. `onError`: the target itself is gone. */
export function watchMcp(target: McpTarget, onError: (error: AppError) => void): () => void {
  let stopped = false;
  let watchId: string | null = null;
  const unwatch = (id: string) => void answer(mcpUnwatch({ watchId: id }));
  void (async () => {
    await listen();
    if (stopped) return;
    const res = await answer(mcpWatch({ target }));
    if (!res.ok) {
      if (!stopped) onError(res.error);
      return;
    }
    take(target, res.data.snapshot);
    if (stopped) unwatch(res.data.watchId);
    else watchId = res.data.watchId;
  })();
  return () => {
    stopped = true;
    if (watchId) unwatch(watchId);
  };
}

async function snapshotCommand(target: McpTarget, call: Promise<Result<McpSnapshot>>): Promise<Result<McpSnapshot>> {
  const res = await answer(call);
  if (res.ok) take(target, res.data);
  return res;
}

/** One command on one server at a time. A second one while the first runs answers null. */
async function serverCommand(
  target: McpTarget,
  serverId: string,
  pending: McpPending,
  call: () => Promise<Result<McpSnapshot>>,
): Promise<Result<McpSnapshot> | null> {
  const key = serverKey(target, serverId);
  if (get().pending[key]) return null;
  set((s) => ({ pending: { ...s.pending, [key]: pending } }));
  const res = await snapshotCommand(target, call());
  set((s) => ({ pending: without(s.pending, key) }));
  return res;
}

export const refreshMcp = (target: McpTarget) => snapshotCommand(target, mcpRefresh({ target }));

export const trustMcpFolder = (target: McpTarget) => snapshotCommand(target, mcpTrustFolder({ target }));

export const reconnectMcpServer = (target: McpTarget, serverId: string) =>
  serverCommand(target, serverId, { kind: 'reconnect' }, () => mcpReconnectServer({ target, serverId }));

export const decideMcpServer = (target: McpTarget, serverId: string, decision: 'approve' | 'refuse') =>
  serverCommand(target, serverId, { kind: 'decide' }, () => mcpDecideServer({ target, serverId, decision }));

/** The switch follows `pending` at once, and falls back to the snapshot when the command fails (FR-28). */
export const setMcpServerEnabled = (target: McpTarget, serverId: string, enabled: boolean) =>
  serverCommand(target, serverId, { kind: 'toggle', enabled }, () => mcpSetEnabled({ target, serverId, enabled }));

export const signOutOfMcpServer = (target: McpTarget, serverId: string) =>
  serverCommand(target, serverId, { kind: 'signOut' }, () => mcpSignOut({ target, serverId }));

export const removeMcpServer = (target: McpTarget, serverId: string) =>
  serverCommand(target, serverId, { kind: 'remove' }, () => mcpRemoveServer({ target, serverId }));

// ---------- signing in ----------

const setRequest = (key: string, request: McpSignInRequest | null) =>
  set((s) => ({ requests: request ? { ...s.requests, [key]: request } : without(s.requests, key) }));

/** Start a sign-in, or join the one in progress. The phases then come as events. */
export async function startMcpSignIn(target: McpTarget, serverId: string): Promise<void> {
  const key = serverKey(target, serverId);
  const last = signInsOf(get(), target)[serverId];
  if (get().requests[key]?.state === 'asking' || (last && !signInIsOver(last))) return;
  if (last) set((s) => ({ signIns: { ...s.signIns, [last.contextId]: without(s.signIns[last.contextId], serverId) } }));
  setRequest(key, { state: 'asking' });

  await listen();
  const res = await answer(mcpSignIn({ target, serverId }));
  const request = get().requests[key];
  const cancelled = request?.state === 'asking' ? request.cancel : undefined;
  if (res.ok) {
    set((s) => ({
      contexts: { ...s.contexts, [targetKey(target)]: res.data.contextId },
      requests: without(s.requests, key),
      ...withSignIn(s, res.data, true),
    }));
    if (cancelled) await answer(mcpSignInCancel({ signInId: res.data.id, reason: cancelled }));
    return;
  }
  // Signed in elsewhere since the list was read: nothing is left to do but to show it.
  const already = (res.error.detail as McpErrorDetail | undefined)?.reason === 'alreadyConnected';
  setRequest(key, already || cancelled ? null : { state: 'failed', error: res.error });
  if (already) await refreshMcp(target);
}

/** FR-39, FR-40. Works before the sign-in has an id: it is then cancelled as soon as it gets one. */
export async function cancelMcpSignIn(target: McpTarget, serverId: string, reason: McpSignInCancelInput['reason']): Promise<void> {
  const signIn = signInsOf(get(), target)[serverId];
  if (signIn && !signInIsOver(signIn)) {
    await answer(mcpSignInCancel({ signInId: signIn.id, reason }));
    return;
  }
  const key = serverKey(target, serverId);
  if (get().requests[key]?.state === 'asking') setRequest(key, { state: 'asking', cancel: reason });
}
