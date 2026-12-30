// The detailed read behind the Decide tab (FR-4, FR-16) and *Repair* (FR-13, FR-14, SEC-2).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteRedChecks, CohorteSnapshot, CohorteTicketAsk, CohorteTicketDetail, CohorteTicketMore } from '../../contract/cohorte-tickets';

const calls: { cmd: string; args: unknown; resolve: (v: unknown) => void }[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve) => calls.push({ cmd, args, resolve })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'a' };
const cp3: CohorteTicketAsk = { kind: 'checkpoint', checkpoint: 3, since: 1, questions: [], answers: [] };
const red: CohorteRedChecks = { pr: 7, failed: [], other: [], repair: 'start' };
const decide: CohorteTicketMore['decide'] = {
  since: 1,
  points: [],
  items: [],
  criteria: { total: 0, notProven: 0, proven: 0, unknown: 0, open: [], provenIds: [], provenBy: [] },
  choices: [],
};

const snap = (revision: number): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', state: 'cp3' })),
  talks: [],
  epics: [],
});
const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 'a',
  projectId: 'p1',
  title: 'a',
  state: 'cp3',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  branch: 'feat/a',
  ...over,
});
const settle = () => new Promise((r) => setTimeout(r, 0));
const of = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const last = (cmd: string) => of(cmd)[of(cmd).length - 1];
const ok = (data: unknown) => ({ ok: true, data });

async function opened(over: Partial<CohorteTicketDetail> = { ask: cp3 }) {
  vi.resetModules();
  const m = await import('./cohorteStore');
  const c = await import('./cohorteChangesStore');
  m.useCohorteStore.setState({ snapshot: snap(1) });
  m.chooseTicket(A);
  m.watchTicket();
  calls[0].resolve(ok(detail(over)));
  await settle();
  const state = () => m.useCohorteStore.getState();
  const more = () => c.useCohorteChangesStore.getState();
  const answerMore = async (data: CohorteTicketMore | 'fail') => {
    last('cohorte_ticket_more').resolve(data === 'fail' ? { ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'no' } } : ok(data));
    await settle();
  };
  return { ...m, state, more, answerMore };
}

beforeEach(() => {
  calls.length = 0;
});
afterEach(() => vi.useRealTimers());

describe('the first read waits for the detailed one (FR-4)', () => {
  it('holds the tabs, then opens on Decide', async () => {
    const { state, more, answerMore } = await opened();
    expect(more().held).toBe(true);
    expect(state().tab).toBeNull();
    await answerMore({ decide });
    expect(more().held).toBe(false);
    expect(state().tab).toMatchObject({ tab: 'decide', picked: false });
  });

  it('shows today page when the detailed read fails', async () => {
    const { state, more, answerMore } = await opened();
    await answerMore('fail');
    expect(more().held).toBe(false);
    expect(state().tab).toMatchObject({ tab: 'ticket' });
  });

  it('gives up after 10 s, and a later Decide is not selected', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    vi.resetModules();
    const m = await import('./cohorteStore');
    const c = await import('./cohorteChangesStore');
    m.useCohorteStore.setState({ snapshot: snap(1) });
    m.chooseTicket(A);
    m.watchTicket();
    calls[0].resolve(ok(detail({ ask: cp3 })));
    await vi.advanceTimersByTimeAsync(9999);
    expect(c.useCohorteChangesStore.getState().held).toBe(true);
    await vi.advanceTimersByTimeAsync(1);
    expect(c.useCohorteChangesStore.getState().held).toBe(false);
    expect(m.useCohorteStore.getState().tab).toMatchObject({ tab: 'ticket' });
    last('cohorte_ticket_more').resolve(ok({ decide }));
    await vi.advanceTimersByTimeAsync(0);
    expect(m.useCohorteStore.getState().tab).toMatchObject({ tab: 'ticket' });
    expect(c.useCohorteChangesStore.getState().more?.decide).toBeDefined();
  });

  it('holds nothing for a ticket that has nothing to decide on', async () => {
    const { state, more } = await opened({ ask: { kind: 'question', questions: [], answers: [] } });
    expect(more().held).toBe(false);
    expect(state().tab).toMatchObject({ tab: 'question' });
  });

  it('keeps what it had when a later read fails', async () => {
    const { state, more, answerMore } = await opened();
    await answerMore({ decide, red });
    const { useCohorteStore } = await import('./cohorteStore');
    useCohorteStore.setState({ snapshot: snap(2) });
    calls[calls.length - 1].resolve(ok(detail({ ask: cp3 })));
    await settle();
    await answerMore('fail');
    expect(more().more?.red).toEqual(red);
    expect(more().failed).toBe(true);
    expect(more().reading).toBe(false);
    expect(state().tab).toMatchObject({ tab: 'decide' });
  });
});

describe('Repair (FR-13, FR-14)', () => {
  it('asks first and sends nothing on one click', async () => {
    const { state, askRepair, cancelRepair } = await opened({ pr: { number: 7 } });
    askRepair(7);
    expect(state().repairAsked).toBe(7);
    expect(of('cohorte_repair')).toHaveLength(0);
    cancelRepair();
    expect(state().repairAsked).toBeNull();
  });

  it('sends one request for two clicks, then reads both again', async () => {
    const { state, askRepair, repairTicket, ticketKey, answerMore } = await opened({ pr: { number: 7 } });
    await answerMore({ red });
    askRepair(7);
    void repairTicket(A, 7);
    void repairTicket(A, 7);
    expect(of('cohorte_repair').map((c) => c.args)).toEqual([{ ...A, pr: 7 }]);
    expect(state().acting[ticketKey(A)]).toBe('repair');
    expect(state().repairAsked).toBeNull();
    const reads = of('cohorte_ticket').length;
    last('cohorte_repair').resolve(ok(null));
    await settle();
    expect(of('cohorte_ticket')).toHaveLength(reads + 1);
    last('cohorte_ticket').resolve(ok(detail({ pr: { number: 7 } })));
    await settle();
    expect(of('cohorte_ticket_more').length).toBeGreaterThan(1);
    expect(state().acting[ticketKey(A)]).toBeUndefined();
  });

  it('is still reading after an accepted repair, until the detailed read lands', async () => {
    const { state, more, repairTicket, ticketKey, answerMore } = await opened({ pr: { number: 7 } });
    await answerMore({ red });
    void repairTicket(A, 7);
    last('cohorte_repair').resolve(ok(null));
    await settle();
    last('cohorte_ticket').resolve(ok(detail({ pr: { number: 7 } })));
    await settle();
    // `acting` is gone while `red` is still the one from before the repair.
    expect(state().acting[ticketKey(A)]).toBeUndefined();
    expect(more().more?.red).toEqual(red);
    expect(more().reading).toBe(true);
    await answerMore({ red: { ...red, repair: 'elsewhere' } });
    expect(more().reading).toBe(false);
  });

  it('keeps the refusal on the ticket', async () => {
    const { state, repairTicket, ticketKey } = await opened({ pr: { number: 7 } });
    void repairTicket(A, 7);
    last('cohorte_repair').resolve({ ok: false, error: { code: 'COHORTE_REFUSED', message: 'no' } });
    await settle();
    last('cohorte_ticket').resolve(ok(detail({ pr: { number: 7 } })));
    await settle();
    expect(state().failures[ticketKey(A)]).toMatchObject({ action: 'repair', code: 'COHORTE_REFUSED', message: 'no' });
  });

  it('closes the confirmation when the checks can no longer be repaired, or the stop is asked', async () => {
    const { state, askRepair, askStop, answerMore } = await opened({ pr: { number: 7 } });
    await answerMore({ red });
    askRepair(7);
    askStop();
    expect(state().repairAsked).toBeNull();
    askRepair(7);
    expect(state().confirming).toBe(false);
    const { useCohorteStore } = await import('./cohorteStore');
    useCohorteStore.setState({ snapshot: snap(2) });
    calls[calls.length - 1].resolve(ok(detail({ pr: { number: 7 } })));
    await settle();
    await answerMore({ red: { ...red, repair: 'late' } });
    expect(state().repairAsked).toBeNull();
  });

  it('forgets the confirmation with another ticket', async () => {
    const { state, askRepair, chooseTicket } = await opened();
    askRepair(7);
    chooseTicket({ projectId: 'p1', id: 'b' });
    expect(state().repairAsked).toBeNull();
  });
});
