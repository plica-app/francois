// The Cohorte tickets, as the core last reported them. A store of its own, apart from the app
// store: nothing here is window state, and nothing is persisted.

import { create } from 'zustand';
import type { CohorteSnapshot } from '../../contract/cohorte-tickets';
import { cohorteTickets, onCohorteEvent } from './api';

interface CohorteState {
  /** `null` until the first read or event lands. */
  snapshot: CohorteSnapshot | null;
  /** Why the first read failed; cleared by the next event. */
  error: string | null;
}

export const useCohorteStore = create<CohorteState>(() => ({ snapshot: null, error: null }));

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
