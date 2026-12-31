// The chosen epic: its reads, its two confirmations and its actions (FR-7, FR-8). Nothing is sent
// before the second click, no click changes what is shown, and the epic is read again after
// every answer.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteEpicDetail, CohorteSnapshot } from '../../contract/cohorte-tickets';

interface Call {
  cmd: string;
  args: unknown;
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
}
const calls: Call[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve, reject) => calls.push({ cmd, args, resolve, reject })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'e1' };
const B = { projectId: 'p1', id: 'e2' };

const snap = (revision: number): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: [{ id: 't', projectId: 'p1', title: 't', lane: 'running', state: 'build' }],
  epics: ['e1', 'e2'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'backlog', state: 'backlog' })),
  talks: [],
});
const detail = (id: string, over: Partial<CohorteEpicDetail> = {}): CohorteEpicDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 'backlog',
  tickets: [],
  left: 2,
  notValidated: 0,
  parallel: 2,
  actions: ['start'],
  progress: { done: 0, total: 2 },
  ...over,
});
const ok = (d: unknown) => ({ ok: true, data: d });
const fail = (code: string, message: string) => ({ ok: false, error: { code, message } });
const settle = () => new Promise((r) => setTimeout(r, 0));
const sent = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const last = (cmd: string) => sent(cmd)[sent(cmd).length - 1];
const answer = async (cmd: string, value: unknown) => {
  last(cmd).resolve(value);
  await settle();
};

async function fresh() {
  vi.resetModules();
  const tickets = await import('./cohorteStore');
  const m = await import('./cohorteEpicStore');
  tickets.useCohorteStore.setState({ snapshot: snap(1) });
  return {
    ...m,
    tickets,
    state: () => m.useCohorteEpicStore.getState(),
    revise: (n: number) => tickets.useCohorteStore.setState({ snapshot: snap(n) }),
  };
}

/** Epic A chosen, on screen and read. */
async function onEpic(over: Partial<CohorteEpicDetail> = {}) {
  const s = await fresh();
  s.chooseEpic(A);
  const unwatch = s.watchEpic();
  await answer('cohorte_epic', ok(detail('e1', over)));
  return { ...s, unwatch, key: s.epicKey(A) };
}

beforeEach(() => {
  calls.length = 0;
});

describe('reading the chosen epic', () => {
  it('reads it once it is on screen, and again when its project moves', async () => {
    const s = await onEpic();
    expect(sent('cohorte_epic').map((c) => c.args)).toEqual([A]);
    expect(s.state().detail).toEqual(detail('e1'));
    s.revise(1);
    expect(sent('cohorte_epic')).toHaveLength(1);
    s.revise(2);
    expect(sent('cohorte_epic')).toHaveLength(2);
  });

  it('reads nothing while it is not on screen, or gone from the list', async () => {
    const s = await onEpic();
    s.unwatch();
    s.revise(2);
    expect(sent('cohorte_epic')).toHaveLength(1);
  });

  it('keeps the last read when a refresh fails, and reads again on a retry', async () => {
    const s = await onEpic();
    s.revise(2);
    await answer('cohorte_epic', fail('COHORTE_READ_FAILED', 'x'));
    expect(s.state()).toMatchObject({ failed: true, detail: detail('e1') });
    s.retryEpic();
    expect(sent('cohorte_epic')).toHaveLength(3);
  });

  it('drops the answer of an epic that was left', async () => {
    const s = await fresh();
    s.chooseEpic(A);
    s.watchEpic();
    s.chooseEpic(B);
    await answer('cohorte_epic', ok(detail('e1')));
    expect(s.state().detail).toBeNull();
    expect(last('cohorte_epic').args).toEqual(B);
  });
});

describe('the epic and the ticket', () => {
  it('leaves the ticket when an epic is chosen, and the reverse', async () => {
    const s = await fresh();
    s.tickets.chooseTicket({ projectId: 'p1', id: 't' });
    s.chooseEpic(A);
    expect(s.tickets.useCohorteStore.getState().chosen).toBeNull();
    expect(s.state().chosen).toEqual(A);
    s.tickets.chooseTicket({ projectId: 'p1', id: 't' });
    expect(s.state().chosen).toBeNull();
  });

  it('holds one choice with a conversation', async () => {
    const s = await fresh();
    const choose = () => s.tickets.chooseTalk({ projectId: 'p1', runId: 'r1' });
    const talk = () => s.tickets.useCohorteStore.getState().talk;
    choose();
    s.chooseEpic(A);
    expect(talk()).toBeNull();
    choose();
    expect(talk()).not.toBeNull();
    expect(s.state().chosen).toBeNull();
  });

  it('keeps the epic under the new ticket form, and gives it the list on close', async () => {
    const s = await onEpic();
    s.tickets.openNewTicket();
    expect(s.state()).toMatchObject({ chosen: A, detail: detail('e1'), atList: false });
    s.tickets.closeNewTicket();
    expect(s.state()).toMatchObject({ chosen: A, atList: true });
    expect(s.tickets.useCohorteStore.getState()).toMatchObject({ composing: false, atList: true });
  });

  it.each<[string, (s: Awaited<ReturnType<typeof fresh>>) => void]>([
    ['the epic underneath', (s) => s.chooseEpic(A)],
    ['another epic', (s) => s.chooseEpic(B)],
  ])('choosing %s closes the form', async (_name, choose) => {
    const s = await onEpic();
    s.tickets.openNewTicket();
    choose(s);
    expect(s.tickets.useCohorteStore.getState().composing).toBe(false);
    expect(s.state().atList).toBe(false);
  });
});

describe('the folds and the tab', () => {
  it('keeps a fold through refreshes and a change of epic, and toggles it back', async () => {
    const s = await onEpic();
    s.toggleFold('p1/e1');
    s.revise(2);
    s.chooseEpic(B);
    expect(s.state().folded).toEqual({ 'p1/e1': true });
    s.toggleFold('p1/e1');
    expect(s.state().folded).toEqual({});
  });

  it('folds without choosing, and chooses without folding', async () => {
    const s = await fresh();
    s.toggleFold('p1/e1');
    expect(s.state().chosen).toBeNull();
    s.chooseEpic(A);
    expect(s.state().folded).toEqual({ 'p1/e1': true });
  });

  it('keeps a picked tab through a refresh and the same epic, and opens another on Tickets', async () => {
    const s = await onEpic();
    expect(s.state().tab).toBe('tickets');
    s.pickEpicTab('goal');
    s.revise(2);
    s.chooseEpic(A);
    expect(s.state().tab).toBe('goal');
    s.chooseEpic(B);
    expect(s.state().tab).toBe('tickets');
  });
});

describe('the confirmations', () => {
  it.each(['start', 'stop'] as const)('sends nothing before the second click: %s', async (action) => {
    const s = await onEpic({ actions: [action] });
    await s.actOnEpic(A, action);
    expect(sent('cohorte_epic_act')).toHaveLength(0);
    s.askConfirm(action);
    expect(s.state().confirming).toBe(action);
    expect(sent('cohorte_epic_act')).toHaveLength(0);
    void s.actOnEpic(A, action);
    expect(sent('cohorte_epic_act').map((c) => c.args)).toEqual([{ ...A, action }]);
    expect(s.state().confirming).toBeNull();
  });

  it('opens none for an action that is not offered', async () => {
    const s = await onEpic({ actions: ['pause'] });
    s.askConfirm('stop');
    expect(s.state().confirming).toBeNull();
  });

  it.each<[string, (s: Awaited<ReturnType<typeof onEpic>>) => unknown]>([
    ['Cancel', (s) => s.cancelConfirm()],
    ['another epic', (s) => s.chooseEpic(B)],
    ['a ticket', (s) => s.tickets.chooseTicket({ projectId: 'p1', id: 't' })],
    ['Back to tickets', (s) => s.backFromEpic()],
    ['leaving the view', (s) => s.unwatch()],
  ])('closes on %s, and sends nothing', async (_cause, close) => {
    const s = await onEpic();
    s.askConfirm('start');
    close(s);
    expect(s.state().confirming).toBeNull();
    expect(sent('cohorte_epic_act')).toHaveLength(0);
  });

  it('closes when a read no longer offers the action', async () => {
    const s = await onEpic();
    s.askConfirm('start');
    s.revise(2);
    await answer('cohorte_epic', ok(detail('e1', { actions: [], hold: 'nothingLeft' })));
    expect(s.state().confirming).toBeNull();
  });
});

describe('acting on an epic', () => {
  it('sends Pause and Keep going on one click', async () => {
    const s = await onEpic({ actions: ['pause', 'stop'] });
    void s.actOnEpic(A, 'pause');
    expect(last('cohorte_epic_act').args).toEqual({ ...A, action: 'pause' });
  });

  it.each([
    ['success', { ok: true, data: null }, undefined],
    ['failure', fail('COHORTE_REFUSED', 'no'), { code: 'COHORTE_REFUSED', message: 'no' }],
  ])('changes nothing before Cohorte reports it, and reads after %s', async (_case, value, failure) => {
    const s = await onEpic({ actions: ['pause', 'stop'] });
    void s.actOnEpic(A, 'pause');
    expect(s.state().detail).toEqual(detail('e1', { actions: ['pause', 'stop'] }));
    expect(s.state().acting[s.key]).toBe('pause');
    await answer('cohorte_epic_act', value);
    expect(sent('cohorte_epic')).toHaveLength(2);
    // Still busy until the epic was read again.
    expect(s.state().acting[s.key]).toBe('pause');
    await answer('cohorte_epic', ok(detail('e1', { actions: ['resume', 'stop'] })));
    expect(s.state().acting[s.key]).toBeUndefined();
    expect(s.state().failures[s.key]).toEqual(failure);
  });

  it('says it did not confirm when the call itself fails', async () => {
    const s = await onEpic({ actions: ['pause'] });
    void s.actOnEpic(A, 'pause');
    last('cohorte_epic_act').reject(new Error('bridge'));
    await settle();
    await answer('cohorte_epic', ok(detail('e1')));
    expect(s.state().failures[s.key]).toEqual({ code: 'INTERNAL', message: 'Cohorte did not confirm. The epic shows what it reports.' });
  });

  it('sends one action at a time, and stays busy across a change of epic', async () => {
    const s = await onEpic({ actions: ['pause', 'stop'] });
    void s.actOnEpic(A, 'pause');
    void s.actOnEpic(A, 'pause');
    expect(sent('cohorte_epic_act')).toHaveLength(1);
    s.chooseEpic(B);
    s.chooseEpic(A);
    expect(s.state().acting[s.key]).toBe('pause');
  });

  it('forgets a failure when another epic is chosen', async () => {
    const s = await onEpic({ actions: ['pause'] });
    void s.actOnEpic(A, 'pause');
    await answer('cohorte_epic_act', fail('COHORTE_REFUSED', 'no'));
    await answer('cohorte_epic', ok(detail('e1')));
    s.chooseEpic(B);
    expect(s.state().failures[s.key]).toBeUndefined();
  });
});
