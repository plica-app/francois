// *Sync* from the store: one request per click, and what a refused or broken one leaves (FR-9, FR-10).
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

import { syncTickets, useCohorteStore } from './cohorteStore';

const OK = { ok: true, data: null };

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(OK);
  useCohorteStore.setState({ syncAsking: false, syncError: null });
});

describe('syncTickets', () => {
  it('asks for one project, or for all of them', async () => {
    await syncTickets('p1');
    await syncTickets(null);
    expect(invoke.mock.calls).toEqual([
      ['cohorte_sync', { projectId: 'p1' }],
      ['cohorte_sync', {}],
    ]);
    expect(useCohorteStore.getState()).toMatchObject({ syncAsking: false, syncError: null });
  });

  it('sends nothing on a second click before the answer', async () => {
    let answer: (v: unknown) => void = () => {};
    invoke.mockReturnValue(new Promise((r) => (answer = r)));
    const first = syncTickets(null);
    expect(useCohorteStore.getState().syncAsking).toBe(true);
    await syncTickets(null);
    expect(invoke).toHaveBeenCalledTimes(1);
    answer(OK);
    await first;
    await syncTickets(null);
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it('keeps a refusal until the next click', async () => {
    invoke.mockResolvedValueOnce({ ok: false, error: { code: 'INVALID_INPUT', message: 'Nothing to sync.' } });
    await syncTickets('p1');
    expect(useCohorteStore.getState()).toMatchObject({ syncAsking: false, syncError: { projectId: 'p1', message: 'Nothing to sync.' } });
    const next = syncTickets(null);
    expect(useCohorteStore.getState().syncError).toBeNull();
    await next;
  });

  it('keeps a failed bridge call', async () => {
    invoke.mockRejectedValueOnce(new Error('no bridge'));
    await syncTickets(null);
    expect(useCohorteStore.getState().syncError).toEqual({ projectId: null, message: 'Error: no bridge' });
    expect(useCohorteStore.getState().syncAsking).toBe(false);
  });
});
