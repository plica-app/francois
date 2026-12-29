// The demo's *Sync with Jira*: the projects are read in turn, a few seconds each.

import type { CohorteSync, CohorteSyncRequest, CohorteSyncResponse } from '../../contract/cohorte-tickets';
import type { CohorteDemoState } from './cohorte-fixtures';

export const SYNC_MS = 3000;

/** Reads the next waiting project, if none is being read; then the one after. */
function readNext(state: CohorteDemoState, emit: () => void): void {
  const all = Object.entries(state.syncs);
  if (all.some(([, sync]) => sync.state === 'running')) return;
  const next = all.find(([, sync]) => sync.state === 'waiting');
  if (!next) return;
  const [id, sync] = next;
  const set = (value: CohorteSync) => {
    state.syncs[id] = value;
  };
  set({ ...sync, state: 'running' });
  setTimeout(() => {
    set({ state: 'idle', at: Date.now() });
    state.revision += 1;
    readNext(state, emit);
    emit();
  }, SYNC_MS);
}

export function cohorteDemoSync(state: CohorteDemoState, { projectId }: CohorteSyncRequest, emit: () => void): CohorteSyncResponse {
  const ids = Object.keys(state.syncs).filter((id) => projectId === undefined || id === projectId);
  if (ids.length === 0) return { ok: false, error: { code: 'INVALID_INPUT', message: 'There is no project to sync.' } };
  for (const id of ids) {
    const { state: now, at } = state.syncs[id];
    if (now === 'idle') state.syncs[id] = { state: 'waiting', ...(at === undefined ? {} : { at }) };
  }
  readNext(state, emit);
  emit();
  return { ok: true, data: null };
}
