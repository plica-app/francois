// The follow of one ticket's log (follow-a-ticket FR-5 to FR-9). One follow at a time, only while
// the Activity tab is seen; nothing on a timer. In memory only, never logged (SEC-2).

import { create } from 'zustand';
import type { CohorteEvent, CohorteLog, CohorteLogLine, CohorteTicketRequest } from '../../contract/cohorte-tickets';
import { cohorteFollowLog, cohorteUnfollowLog, onCohorteEvent } from './cohorte-api';

interface CohorteLogState {
  /** The last answer, whole; `null`: none yet. A failure keeps it. */
  log: CohorteLog | null;
  /** The number of the first line of `log`, so that a line keeps its identity as the window slides. */
  start: number;
  failed: boolean;
}

const EMPTY: CohorteLogState = { log: null, start: 0, failed: false };

export const useCohorteLogStore = create<CohorteLogState>(() => EMPTY);

const get = useCohorteLogStore.getState;
const set = useCohorteLogStore.setState;

/** The ticket on screen, and its project's revision; `null`: no tab is seen. */
let seen: { ticket: CohorteTicketRequest; revision: number } | null = null;
/** The follow whose events count; `null`: none, or it is over. */
let current: string | null = null;
let subscribed: Promise<unknown> | null = null;
/** The commands go out one after the other: an end must never overtake its start. */
let sent: Promise<unknown> = Promise.resolve();

const same = (a: CohorteLogLine, b: CohorteLogLine) => a.kind === b.kind && a.text === b.text && a.cut === b.cut;

/** How many lines left the top between two windows; all of them when they share nothing. */
export function slidBy(before: CohorteLogLine[], after: CohorteLogLine[]): number {
  for (let gone = 0; gone < before.length; gone++) {
    if (before.slice(gone).every((l, i) => i < after.length && same(l, after[i]))) return gone;
  }
  return before.length;
}

function onEvent(e: CohorteEvent): void {
  if (e.type === 'cohorte.snapshot' || e.followId !== current) return;
  if (e.type === 'cohorte.logFailed') return fail(e.followId);
  const { log, start } = get();
  set({ log: e.log, start: start + slidBy(log?.lines ?? [], e.log.lines), failed: false });
}

function fail(followId: string): void {
  if (followId !== current) return;
  current = null;
  set({ failed: true });
}

function queue(send: () => Promise<unknown>): void {
  sent = sent.then(send).catch(() => {});
}

function start(): void {
  if (!seen) return;
  const { projectId, id } = seen.ticket;
  const followId = crypto.randomUUID();
  current = followId;
  set({ failed: false });
  subscribed ??= onCohorteEvent(onEvent).catch(() => {
    subscribed = null;
  });
  queue(async () => {
    await subscribed;
    try {
      const r = await cohorteFollowLog({ projectId, id, followId });
      if (!r.ok) fail(followId);
    } catch {
      fail(followId);
    }
  });
}

/** The tab is on screen. Returns what ends the follow when it no longer is. */
export function followLog(ticket: CohorteTicketRequest, revision: number): () => void {
  const mine = { ticket: { projectId: ticket.projectId, id: ticket.id }, revision };
  seen = mine;
  set(EMPTY);
  start();
  return () => {
    if (seen !== mine) return;
    seen = null;
    const followId = current;
    current = null;
    set(EMPTY);
    if (followId !== null) queue(() => cohorteUnfollowLog({ followId }));
  };
}

/** *Try again*. */
export function retryLog(): void {
  if (get().failed) start();
}

/** The project moved, so the ticket is read again: a follow that failed starts over (FR-9). */
export function projectMoved(revision: number): void {
  if (!seen || seen.revision === revision) return;
  // Kept on the same object: the release of `followLog` compares it.
  seen.revision = revision;
  retryLog();
}
