// The Cohorte store + feed: one subscription, listening before the first read, and the
// whole state replaced every time.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteEvent, CohorteSnapshot } from '../../contract/cohorte-tickets';

const order: string[] = [];
let listener: ((e: { payload: CohorteEvent }) => void) | null = null;
let reply: () => Promise<unknown>;

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string) => {
    order.push(cmd);
    return reply();
  },
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (channel: string, cb: (e: { payload: CohorteEvent }) => void) => {
    order.push(channel);
    listener = cb;
    return Promise.resolve(() => {});
  },
}));

const snap = (id: string): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision: 1, source: 1 }],
  tickets: [{ id, projectId: 'p1', title: id, lane: 'running', state: 'autopilot' }],
  talks: [],
  epics: [],
});
const push = (s: CohorteSnapshot) => listener?.({ payload: { type: 'cohorte.snapshot', snapshot: s } });
const settle = () => new Promise((r) => setTimeout(r, 0));

async function fresh() {
  vi.resetModules();
  return import('./cohorteStore');
}

beforeEach(() => {
  order.length = 0;
  listener = null;
  reply = () => Promise.resolve({ ok: true, data: snap('first') });
});

describe('lookAgain', () => {
  it('asks the core to check, and swallows a failure', async () => {
    const { lookAgain } = await fresh();
    lookAgain();
    expect(order).toEqual(['cohorte_check']);
    reply = () => Promise.reject(new Error('no such command'));
    lookAgain();
    await settle();
  });
});

describe('initCohorteFeed', () => {
  it('listens before it reads, and only once', async () => {
    const { initCohorteFeed, useCohorteStore } = await fresh();
    initCohorteFeed();
    initCohorteFeed();
    await settle();
    expect(order).toEqual(['francois://cohorte/event', 'cohorte_tickets']);
    expect(useCohorteStore.getState().snapshot).toEqual(snap('first'));
  });

  it('replaces the whole state on every event', async () => {
    const { initCohorteFeed, useCohorteStore } = await fresh();
    initCohorteFeed();
    await settle();
    push(snap('second'));
    expect(useCohorteStore.getState().snapshot).toEqual(snap('second'));
  });

  it('does not let a slow first read overwrite a newer event', async () => {
    let resolve!: (v: unknown) => void;
    reply = () => new Promise((r) => (resolve = r));
    const { initCohorteFeed, useCohorteStore } = await fresh();
    initCohorteFeed();
    await settle();
    push(snap('newer'));
    resolve({ ok: true, data: snap('stale') });
    await settle();
    expect(useCohorteStore.getState().snapshot).toEqual(snap('newer'));
  });

  it('keeps the message of a failed read, and an event clears it', async () => {
    reply = () => Promise.resolve({ ok: false, error: { code: 'INTERNAL', message: 'state poisoned' } });
    const { initCohorteFeed, useCohorteStore } = await fresh();
    initCohorteFeed();
    await settle();
    expect(useCohorteStore.getState()).toMatchObject({ snapshot: null, error: 'state poisoned' });
    push(snap('later'));
    expect(useCohorteStore.getState()).toMatchObject({ snapshot: snap('later'), error: null });
  });

  it('reports a rejected bridge call the same way', async () => {
    reply = () => Promise.reject(new Error('command cohorte_tickets not found'));
    const { initCohorteFeed, useCohorteStore } = await fresh();
    initCohorteFeed();
    await settle();
    expect(useCohorteStore.getState().error).toContain('cohorte_tickets not found');
  });
});
