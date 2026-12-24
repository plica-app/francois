// roster store slice — design 12b ("sorted by what wants you"). Everything the
// reworked pane [1] needs that is NOT already on SessionMeta or in the
// fleet-board `derived` map:
//
//   - `sessionActivity` the live one-line "what is it doing" per running session
//   - `sessionSteps`    the tools in flight and the last two finished (FRAN-87)
//   - `runningSince`    when the current turn started, for the row's elapsed
//   - `pendingAsks`     the parked permission asks, oldest first, so the row can answer them
//                       inline instead of making you open the session first
//   - `pendingQuestions` the text of the questions a session waits on (FRAN-73), oldest first
//   - `waitingSince`    since when it waits on you (orchestrator FR-22a)
//
// Deliberately its own slice rather than fields on `SessionDerived`: that map's
// merge does a field-by-field no-op check (overviewStore.ts) and is read by the
// OVERVIEW dashboard, so a per-keystroke activity string written into it would
// re-render the whole dashboard on every tool call.
//
// Written by the ONE session-event subscription in Sidebar (useSessionFleetSync);
// read by the roster's rows.

import type { StateCreator } from 'zustand';
import type { BlockId, PermissionAsk, SessionId, SessionQuestion } from '../../contract/common';
import { NO_STEPS, type SessionSteps } from './session-steps';
import type { AppState } from './store';

/** The parked ask, plus the block it belongs to — `permissions_decide` needs both. */
export interface RosterAsk {
  blockId: BlockId;
  ask: PermissionAsk;
}

/** The question a session waits on: its first one's text, the block that resolves it, and all of it. */
export interface RosterQuestion {
  blockId: BlockId;
  text: string;
  questions?: SessionQuestion[];
}

export interface RosterSlice {
  /** sessionId → the live activity line ('editing UsageBar.tsx'). Absent when
   *  the session is not mid-tool. */
  sessionActivity: Map<SessionId, string>;
  setSessionActivity: (id: SessionId, line: string | null) => void;

  /** sessionId → its steps, for the fleet's running card. Absent when none is known. `change` is
   *  one of the functions of session-steps.ts. */
  sessionSteps: Map<SessionId, SessionSteps>;
  updateSessionSteps: (id: SessionId, change: (steps: SessionSteps) => SessionSteps) => void;

  /** sessionId → epoch ms the current turn began. Absent when not busy. */
  runningSince: Map<SessionId, number>;
  markRunningSince: (id: SessionId, at: number | null) => void;

  /**
   * sessionId → the asks parked on it, oldest first; absent when there is none. PLIC-31 V6-6: a
   * queue, so a second ask never takes the place of the first under its Allow button, and neither
   * is lost. A surface shows the first and says how many follow (`othersWaiting`).
   */
  pendingAsks: Map<SessionId, readonly RosterAsk[]>;
  parkAsk: (id: SessionId, ask: RosterAsk) => void;
  settleAsk: (id: SessionId, blockId: BlockId) => void;

  /** sessionId → the AskUserQuestions it waits on, oldest first. */
  pendingQuestions: Map<SessionId, readonly RosterQuestion[]>;
  parkQuestion: (id: SessionId, question: RosterQuestion) => void;
  settleQuestion: (id: SessionId, blockId: BlockId) => void;
  /** The session waits on nothing any more. */
  dropAsks: (id: SessionId) => void;
  dropQuestions: (id: SessionId) => void;

  /**
   * orchestrator FR-22a: sessionId → epoch ms the session started waiting on the user
   * (`awaiting_approval` / `awaiting_input`). Absent when it is not waiting — and when it was
   * already waiting as the window loaded, so a reader shows "waiting" with no duration then.
   */
  waitingSince: Map<SessionId, number>;
  markWaitingSince: (id: SessionId, at: number | null) => void;

  /** Drops all six for a session that is gone (or was /clear-ed). */
  clearRosterSignals: (id: SessionId) => void;
}

/** Shared shape of the six per-session maps: set-or-delete, and bail on a
 *  no-op so an unchanged value never mints a new Map (which would re-render
 *  every row of the roster on every repeated tool.start). */
function withEntry<V>(map: Map<SessionId, V>, id: SessionId, value: V | null, same: (a: V, b: V) => boolean): Map<SessionId, V> | null {
  const current = map.get(id);
  if (value === null) {
    if (current === undefined) return null;
    const next = new Map(map);
    next.delete(id);
    return next;
  }
  if (current !== undefined && same(current, value)) return null;
  const next = new Map(map);
  next.set(id, value);
  return next;
}

const sameString = (a: string, b: string) => a === b;
const sameSteps = (a: SessionSteps, b: SessionSteps) => a === b;
const sameNumber = (a: number, b: number) => a === b;
const sameQueue = (a: readonly unknown[], b: readonly unknown[]) => a === b;

/** `item` last, or in its place when its block is known; the same queue when it says nothing new. */
function parked<T extends { blockId: BlockId }>(queue: readonly T[], item: T, same: (a: T, b: T) => boolean): readonly T[] {
  const i = queue.findIndex((q) => q.blockId === item.blockId);
  if (i === -1) return [...queue, item];
  return same(queue[i]!, item) ? queue : queue.map((q, k) => (k === i ? item : q));
}

/** Without `blockId`, wherever it stands; null when nothing is left. */
function settled<T extends { blockId: BlockId }>(queue: readonly T[], blockId: BlockId): readonly T[] | null {
  const rest = queue.filter((q) => q.blockId !== blockId);
  if (rest.length === 0) return null;
  return rest.length === queue.length ? queue : rest;
}

/** What else a session waits on besides the one request a surface shows. */
export function othersWaiting(s: Pick<RosterSlice, 'pendingAsks' | 'pendingQuestions'>, id: SessionId): number {
  return Math.max(0, (s.pendingAsks.get(id)?.length ?? 0) + (s.pendingQuestions.get(id)?.length ?? 0) - 1);
}

export function othersWaitingText(n: number): string | null {
  return n === 0 ? null : `+${n} more request${n === 1 ? '' : 's'} waiting`;
}

export const createRosterSlice: StateCreator<AppState, [], [], RosterSlice> = (set) => ({
  sessionActivity: new Map(),
  setSessionActivity: (id, line) =>
    set((s) => {
      const next = withEntry(s.sessionActivity, id, line, sameString);
      return next === null ? {} : { sessionActivity: next };
    }),

  sessionSteps: new Map(),
  updateSessionSteps: (id, change) =>
    set((s) => {
      const steps = change(s.sessionSteps.get(id) ?? NO_STEPS);
      const known = steps.running.length + steps.settled.length > 0;
      const next = withEntry(s.sessionSteps, id, known ? steps : null, sameSteps);
      return next === null ? {} : { sessionSteps: next };
    }),

  runningSince: new Map(),
  markRunningSince: (id, at) =>
    set((s) => {
      const next = withEntry(s.runningSince, id, at, sameNumber);
      return next === null ? {} : { runningSince: next };
    }),

  pendingAsks: new Map(),
  parkAsk: (id, ask) =>
    set((s) => {
      const next = withEntry(s.pendingAsks, id, parked(s.pendingAsks.get(id) ?? [], ask, () => true), sameQueue);
      return next === null ? {} : { pendingAsks: next };
    }),
  settleAsk: (id, blockId) =>
    set((s) => {
      const next = withEntry(s.pendingAsks, id, settled(s.pendingAsks.get(id) ?? [], blockId), sameQueue);
      return next === null ? {} : { pendingAsks: next };
    }),

  pendingQuestions: new Map(),
  parkQuestion: (id, question) =>
    set((s) => {
      const next = withEntry(s.pendingQuestions, id, parked(s.pendingQuestions.get(id) ?? [], question, (x, y) => x.text === y.text && (x.questions !== undefined || y.questions === undefined)), sameQueue);
      return next === null ? {} : { pendingQuestions: next };
    }),
  settleQuestion: (id, blockId) =>
    set((s) => {
      const next = withEntry(s.pendingQuestions, id, settled(s.pendingQuestions.get(id) ?? [], blockId), sameQueue);
      return next === null ? {} : { pendingQuestions: next };
    }),
  dropAsks: (id) =>
    set((s) => {
      const next = withEntry(s.pendingAsks, id, null, sameQueue);
      return next === null ? {} : { pendingAsks: next };
    }),
  dropQuestions: (id) =>
    set((s) => {
      const next = withEntry(s.pendingQuestions, id, null, sameQueue);
      return next === null ? {} : { pendingQuestions: next };
    }),

  waitingSince: new Map(),
  markWaitingSince: (id, at) =>
    set((s) => {
      const next = withEntry(s.waitingSince, id, at, sameNumber);
      return next === null ? {} : { waitingSince: next };
    }),

  clearRosterSignals: (id) =>
    set((s) => {
      const sessionActivity = withEntry(s.sessionActivity, id, null, sameString);
      const sessionSteps = withEntry(s.sessionSteps, id, null, sameSteps);
      const runningSince = withEntry(s.runningSince, id, null, sameNumber);
      const pendingAsks = withEntry(s.pendingAsks, id, null, sameQueue);
      const pendingQuestions = withEntry(s.pendingQuestions, id, null, sameQueue);
      const waitingSince = withEntry(s.waitingSince, id, null, sameNumber);
      return {
        ...(sessionActivity ? { sessionActivity } : {}),
        ...(sessionSteps ? { sessionSteps } : {}),
        ...(runningSince ? { runningSince } : {}),
        ...(pendingAsks ? { pendingAsks } : {}),
        ...(pendingQuestions ? { pendingQuestions } : {}),
        ...(waitingSince ? { waitingSince } : {}),
      };
    }),
});
