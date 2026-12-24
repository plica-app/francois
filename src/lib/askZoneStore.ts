// PLIC-31 — what the approval zone shows (app/AskZoneHost): one request at a time, the others behind
// it in the order they came. The zone follows the session in front; *Review* on any other surface
// opens it on a request of another one. Nothing here answers anything.

import { create } from 'zustand';
import type { SessionId } from '../../contract/common';
import { requestReplyPending, waitingRequestIds } from './request-replies';
import type { RosterAsk, RosterQuestion } from './rosterStore';
import type { AppState } from './store';

export type ZoneItem = { id: string; sessionId: SessionId } & (
  | { kind: 'permission'; parked: RosterAsk }
  | { kind: 'question'; question: RosterQuestion }
  | { kind: 'plan' }
);

export interface AskZoneState {
  /** Asked for by hand; `at` grows with each time, so that the zone takes the focus again. */
  target: { sessionId: SessionId; id: string | null; at: number } | null;
  /** Put off by the person: only *Review* brings them back. */
  later: ReadonlySet<string>;
  /** Plans being edited or saved: what the zone shows is not what the person is writing. */
  heldPlans: ReadonlySet<string>;
  openAsk: (sessionId: SessionId, id?: string) => void;
  postpone: (id: string) => void;
  leave: () => void;
  holdPlan: (id: string, held: boolean) => void;
}

const toggled = (set: ReadonlySet<string>, id: string, on: boolean): ReadonlySet<string> => {
  if (set.has(id) === on) return set;
  const next = new Set(set);
  if (on) next.add(id);
  else next.delete(id);
  return next;
};

export const useAskZone = create<AskZoneState>((set) => ({
  target: null,
  later: new Set(),
  heldPlans: new Set(),
  openAsk: (sessionId, id) =>
    set((s) => ({ target: { sessionId, id: id ?? null, at: (s.target?.at ?? 0) + 1 }, later: id === undefined ? new Set() : toggled(s.later, id, false) })),
  postpone: (id) => set((s) => ({ later: toggled(s.later, id, true), target: s.target?.id === id ? { ...s.target, id: null } : s.target })),
  leave: () => set((s) => (s.target === null ? s : { target: null })),
  holdPlan: (id, held) => set((s) => ({ heldPlans: toggled(s.heldPlans, id, held) })),
}));

type Parked = Pick<AppState, 'sessions' | 'pendingAsks' | 'pendingQuestions'>;

/** Everything a session waits on that can still be answered, oldest first, its plan last. */
export function zoneItems(s: Parked, sessionId: SessionId | null, planId: string | undefined): ZoneItem[] {
  if (sessionId === null) return [];
  const meta = s.sessions.find((x) => x.id === sessionId);
  const arrived = waitingRequestIds(sessionId);
  const items: ZoneItem[] = [
    ...(s.pendingAsks.get(sessionId) ?? []).map((parked): ZoneItem => ({ kind: 'permission', id: parked.blockId, sessionId, parked })),
    // A question whose choices are not known yet cannot be answered: its session's card brings them.
    ...(s.pendingQuestions.get(sessionId) ?? []).flatMap((question): ZoneItem[] => (question.questions ? [{ kind: 'question', id: question.blockId, sessionId, question }] : [])),
  ]
    .filter((i) => requestReplyPending(meta, i.id))
    // Not seen to arrive (-1): it was there before the window, so it is the oldest.
    .sort((a, b) => arrived.indexOf(a.id) - arrived.indexOf(b.id));
  return planId === undefined ? items : [...items, { kind: 'plan', id: planId, sessionId }];
}

/** The one to show: what the person asked for, else the one already there, else the oldest. */
export function pickItem(items: readonly ZoneItem[], s: Pick<AskZoneState, 'target' | 'later'>, shownId: string | null, askedNow: boolean): ZoneItem | null {
  const open = items.filter((i) => !s.later.has(i.id));
  const byId = (id: string | null | undefined) => open.find((i) => i.id === id);
  return (askedNow ? byId(s.target?.id) : undefined) ?? byId(shownId) ?? byId(s.target?.id) ?? open[0] ?? null;
}

/** What the zone showed last, to know what the next one takes the place of. */
export interface ZoneShown {
  id: string | null;
  /** It took the place of a request that went away without the person's answer. */
  replaces: boolean;
  /** When such a request left the zone empty. */
  lostAt: number | null;
}

/** Past this an empty zone is a new start: no hand is still on its way to what was there. */
export const LOST_MS = 10_000;

/** `takenBack`: the request is over and the person did not answer it — an agent can do that at will (V10-1). */
export function nextShown(prev: ZoneShown, id: string | null, now: number, takenBack: (id: string) => boolean): ZoneShown {
  if (id === prev.id) return prev;
  const lostAt = prev.id === null ? prev.lostAt : takenBack(prev.id) ? now : null;
  return { id, lostAt: id === null ? lostAt : null, replaces: id !== null && lostAt !== null && now - lostAt < LOST_MS };
}
