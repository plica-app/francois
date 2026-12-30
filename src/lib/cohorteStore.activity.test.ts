// What the Activity tab needs of the two older stores: the detailed read keeps `activity` (FR-1),
// and the feed reads snapshots from `cohorte.snapshot` only.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteActivity, CohorteEvent, CohorteSnapshot, CohorteTicketDetail } from '../../contract/cohorte-tickets';

const calls: { cmd: string; resolve: (v: unknown) => void }[] = [];
let listener: ((e: { payload: CohorteEvent }) => void) | null = null;

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string) => new Promise((resolve) => calls.push({ cmd, resolve })),
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (_channel: string, cb: (e: { payload: CohorteEvent }) => void) => {
    listener = cb;
    return Promise.resolve(() => {});
  },
}));

const settle = () => new Promise((r) => setTimeout(r, 0));
const activity: CohorteActivity = { runs: [], findings: [], leftAside: [] };
const detail: CohorteTicketDetail = {
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [{ id: 'build', state: 'running' }],
  actions: [],
  decisions: [],
  branch: 'feat/t',
};

beforeEach(() => {
  calls.length = 0;
  vi.resetModules();
});

describe('the detailed read', () => {
  it('keeps activity, and a later failed read never removes it', async () => {
    const store = await import('./cohorteChangesStore');
    store.changesTicketRead(detail);
    calls[0].resolve({ ok: true, data: { activity } });
    await settle();
    expect(store.useCohorteChangesStore.getState().more?.activity).toEqual(activity);
    store.refreshChanges();
    calls[1].resolve({ ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'no' } });
    await settle();
    expect(store.useCohorteChangesStore.getState().more?.activity).toEqual(activity);
  });
});

describe('the feed', () => {
  it('takes a snapshot from cohorte.snapshot only', async () => {
    const { initCohorteFeed, useCohorteStore } = await import('./cohorteStore');
    initCohorteFeed();
    await settle();
    listener?.({ payload: { type: 'cohorte.log', followId: 'f', log: { lines: [] } } });
    listener?.({ payload: { type: 'cohorte.logFailed', followId: 'f' } });
    expect(useCohorteStore.getState().snapshot).toBeNull();
    const snapshot = { planned: true, projects: [], tickets: [], talks: [], epics: [] } as CohorteSnapshot;
    listener?.({ payload: { type: 'cohorte.snapshot', snapshot } });
    expect(useCohorteStore.getState().snapshot).toBe(snapshot);
  });
});
