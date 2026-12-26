// The Cohorte tickets, as the core last reported them, and the one the user chose. A store of
// its own, apart from the app store: the choice is kept while the app stays open, nothing is
// persisted.

import { create } from 'zustand';
import type { CohorteSnapshot, CohorteTicketDetail, CohorteTicketRequest } from '../../contract/cohorte-tickets';
import { cohorteCheck, cohorteTicket, cohorteTickets, onCohorteEvent } from './api';

interface CohorteState {
  /** `null` until the first read or event lands. */
  snapshot: CohorteSnapshot | null;
  /** Why the first read failed; cleared by the next event. */
  error: string | null;
  chosen: CohorteTicketRequest | null;
  /** The last read of `chosen`; `null` until it lands. A failed refresh keeps it. */
  detail: CohorteTicketDetail | null;
  /** The last read of `chosen` failed. */
  failed: boolean;
  /** *Back to tickets*: a narrow screen shows the list again, the choice is kept. */
  atList: boolean;
  /** The ticket was just chosen: its ask is still to be scrolled into view (FR-11). */
  reveal: boolean;
}

export const useCohorteStore = create<CohorteState>(() => ({
  snapshot: null,
  error: null,
  chosen: null,
  detail: null,
  failed: false,
  atList: false,
  reveal: false,
}));

let started = false;

/**
 * Idempotent — called once from App's mount effect, so the app bar's count is right without
 * opening the screen. Listens BEFORE reading, and an event that lands during the read wins.
 */
export function initCohorteFeed(): void {
  if (started) return;
  started = true;
  void (async () => {
    await onCohorteEvent((e) => useCohorteStore.setState({ snapshot: e.snapshot, error: null })).catch(() => {});
    try {
      const r = await cohorteTickets();
      if (useCohorteStore.getState().snapshot !== null) return;
      useCohorteStore.setState(r.ok ? { snapshot: r.data } : { error: r.error.message });
    } catch (e) {
      if (useCohorteStore.getState().snapshot === null) useCohorteStore.setState({ error: String(e) });
    }
  })();
}

/** The screen opened, or *Look again*. Results come as snapshots, so there is nothing to await. */
export function lookAgain(): void {
  void cohorteCheck().catch(() => {});
}

// ---------- the chosen ticket (FR-3, FR-10) ----------

/** How many views of the chosen ticket are on screen. No read while it is zero. */
let watchers = 0;
let reading = false;
/** The project's revision when the last read of the choice started; `null`: none yet. */
let readAt: number | null = null;

const sameTicket = (a: CohorteTicketRequest | null, b: CohorteTicketRequest) => a?.projectId === b.projectId && a.id === b.id;

/** Reads the chosen ticket if it is on screen, listed, and its project moved since the last read. */
function sync(): void {
  const { chosen, snapshot } = useCohorteStore.getState();
  if (reading || watchers === 0 || chosen === null) return;
  const project = snapshot?.projects.find((p) => p.projectId === chosen.projectId);
  if (!project || !snapshot?.tickets.some((t) => sameTicket(chosen, { projectId: t.projectId, id: t.id }))) return;
  if (project.revision === readAt) return;
  readAt = project.revision;
  reading = true;
  void read(chosen);
}

async function read(ticket: CohorteTicketRequest): Promise<void> {
  let detail: CohorteTicketDetail | null = null;
  try {
    const r = await cohorteTicket(ticket);
    if (r.ok) detail = r.data;
  } catch {
    // Reported like any failed read.
  }
  reading = false;
  if (sameTicket(useCohorteStore.getState().chosen, ticket)) {
    useCohorteStore.setState(detail === null ? { failed: true } : { detail, failed: false });
  }
  sync();
}

useCohorteStore.subscribe((s, prev) => {
  if (s.snapshot !== prev.snapshot) sync();
});

export function chooseTicket({ projectId, id }: CohorteTicketRequest): void {
  if (sameTicket(useCohorteStore.getState().chosen, { projectId, id })) {
    useCohorteStore.setState({ atList: false, reveal: true });
    return;
  }
  readAt = null;
  useCohorteStore.setState({ chosen: { projectId, id }, detail: null, failed: false, atList: false, reveal: true });
  sync();
}

/** Held by the view of the chosen ticket while it is on screen. Returns the release. */
export function watchTicket(): () => void {
  watchers += 1;
  sync();
  return () => {
    watchers -= 1;
  };
}

export function retryTicket(): void {
  readAt = null;
  useCohorteStore.setState({ failed: false });
  sync();
}

export const backToTickets = (): void => useCohorteStore.setState({ atList: true });

export const consumeReveal = (): void => useCohorteStore.setState({ reveal: false });
