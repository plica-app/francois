// The chosen ticket (FR-3, FR-10): one read at a time, again only when its project's revision
// moved while the ticket is on screen, and a late answer dropped. No timer.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketDetail } from '../../contract/cohorte-tickets';

interface Call {
  args: unknown;
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
}
const calls: Call[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => {
    if (cmd !== 'cohorte_ticket') throw new Error(`unexpected ${cmd}`);
    return new Promise((resolve, reject) => calls.push({ args, resolve, reject }));
  },
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'a' };
const B = { projectId: 'p1', id: 'b' };

const snap = (revision: number, ids = ['a', 'b']): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ids.map((id) => ({ id, projectId: 'p1', title: id, lane: 'running', state: 'autopilot' })),
  talks: [],
  epics: [],
});
const detail = (id: string): CohorteTicketDetail => ({ id, projectId: 'p1', title: id, state: 'autopilot', criteria: [], dependsOn: [], feedback: [], flow: [], actions: [], decisions: [] });
const ok = (id: string) => ({ ok: true, data: detail(id) });
const settle = () => new Promise((r) => setTimeout(r, 0));

async function fresh() {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap(1) });
  return { ...m, state: () => m.useCohorteStore.getState(), revise: (n: number, ids?: string[]) => m.useCohorteStore.setState({ snapshot: snap(n, ids) }) };
}

beforeEach(() => {
  calls.length = 0;
});

describe('reading the chosen ticket', () => {
  it('starts no read while nothing is chosen', async () => {
    const { watchTicket, revise } = await fresh();
    watchTicket();
    revise(2);
    expect(calls).toHaveLength(0);
  });

  it('reads on choosing, with the flat request of the contract', async () => {
    const { chooseTicket, watchTicket, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    expect(calls.map((c) => c.args)).toEqual([A]);
    calls[0].resolve(ok('a'));
    await settle();
    expect(state().detail).toEqual(detail('a'));
    expect(state().failed).toBe(false);
  });

  it('reads again only when the revision moved', async () => {
    const { chooseTicket, watchTicket, revise } = await fresh();
    chooseTicket(A);
    watchTicket();
    calls[0].resolve(ok('a'));
    await settle();
    revise(1);
    expect(calls).toHaveLength(1);
    revise(2);
    expect(calls).toHaveLength(2);
  });

  it('never runs two reads at once: changes during a read cause one more', async () => {
    const { chooseTicket, watchTicket, revise } = await fresh();
    chooseTicket(A);
    watchTicket();
    revise(2);
    revise(3);
    expect(calls).toHaveLength(1);
    calls[0].resolve(ok('a'));
    await settle();
    expect(calls).toHaveLength(2);
    calls[1].resolve(ok('a'));
    await settle();
    expect(calls).toHaveLength(2);
  });

  it('drops the answer for a ticket no longer chosen, then reads the new one', async () => {
    const { chooseTicket, watchTicket, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    chooseTicket(B);
    expect(calls).toHaveLength(1);
    calls[0].resolve(ok('a'));
    await settle();
    expect(state().detail).toBeNull();
    expect(calls.map((c) => c.args)).toEqual([A, B]);
  });

  it('does not read while the screen is hidden, and reads on return if the revision moved', async () => {
    const { chooseTicket, watchTicket, revise } = await fresh();
    chooseTicket(A);
    const unwatch = watchTicket();
    calls[0].resolve(ok('a'));
    await settle();
    unwatch();
    revise(2);
    expect(calls).toHaveLength(1);
    watchTicket()();
    expect(calls).toHaveLength(2);
    calls[1].resolve(ok('a'));
    await settle();
    watchTicket();
    expect(calls).toHaveLength(2);
  });

  it('does not read a ticket that left the list, and reads when it returns', async () => {
    const { chooseTicket, watchTicket, revise } = await fresh();
    chooseTicket(A);
    watchTicket();
    calls[0].resolve(ok('a'));
    await settle();
    revise(2, ['b']);
    expect(calls).toHaveLength(1);
    revise(3);
    expect(calls).toHaveLength(2);
  });

  it('reports a failed first read, and reads again on Try again', async () => {
    const { chooseTicket, watchTicket, retryTicket, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    calls[0].resolve({ ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'timed out' } });
    await settle();
    expect(state()).toMatchObject({ detail: null, failed: true });
    expect(calls).toHaveLength(1);
    retryTicket();
    expect(state().failed).toBe(false);
    expect(calls).toHaveLength(2);
  });

  it('keeps the last detail when a refresh fails, and clears the line on the next success', async () => {
    const { chooseTicket, watchTicket, revise, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    calls[0].resolve(ok('a'));
    await settle();
    revise(2);
    calls[1].reject(new Error('bridge'));
    await settle();
    expect(state()).toMatchObject({ detail: detail('a'), failed: true });
    revise(3);
    calls[2].resolve(ok('a'));
    await settle();
    expect(state().failed).toBe(false);
  });
});

describe('choosing', () => {
  it('asks for the ask to be revealed once per choice, and never on a refresh', async () => {
    const { chooseTicket, watchTicket, consumeReveal, revise, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    expect(state().reveal).toBe(true);
    calls[0].resolve(ok('a'));
    await settle();
    consumeReveal();
    revise(2);
    calls[1].resolve(ok('a'));
    await settle();
    expect(state().reveal).toBe(false);
  });

  it('asks for the panel to take the focus only when the choice says so, until it is revealed', async () => {
    const { chooseTicket, consumeReveal, state } = await fresh();
    chooseTicket(A);
    expect(state().focusPanel).toBe(false);
    chooseTicket(B, { focusPanel: true });
    expect(state().focusPanel).toBe(true);
    consumeReveal();
    expect(state().focusPanel).toBe(false);
  });

  it('keeps the detail when the same ticket is chosen again after Back', async () => {
    const { chooseTicket, watchTicket, backToTickets, state } = await fresh();
    chooseTicket(A);
    watchTicket();
    calls[0].resolve(ok('a'));
    await settle();
    backToTickets();
    expect(state()).toMatchObject({ atList: true, chosen: A });
    chooseTicket(A);
    expect(state()).toMatchObject({ atList: false, reveal: true, detail: detail('a') });
    expect(calls).toHaveLength(1);
  });
});
