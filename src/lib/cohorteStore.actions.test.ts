// Acting on the chosen ticket (FR-6, FR-7, FR-9, FR-10): busy until Cohorte has answered and the
// ticket was read again, nothing changed by the click itself, a failure kept on its ticket.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketDetail } from '../../contract/cohorte-tickets';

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

const A = { projectId: 'p1', id: 'a' };
const B = { projectId: 'p1', id: 'b' };

const snap = (revision: number, ids = ['a', 'b']): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ids.map((id) => ({ id, projectId: 'p1', title: id, lane: 'running', state: 'autopilot' })),
  talks: [],
  epics: [],
});
const detail = (id: string, over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 'autopilot',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: ['pause', 'stop'],
  decisions: [],
  ...over,
});
const ok = (d: CohorteTicketDetail) => ({ ok: true, data: d });
const fail = (code: string, message: string) => ({ ok: false, error: { code, message } });
const settle = () => new Promise((r) => setTimeout(r, 0));
const sent = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const last = (cmd: string) => sent(cmd)[sent(cmd).length - 1];

async function fresh() {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap(1) });
  return {
    ...m,
    state: () => m.useCohorteStore.getState(),
    revise: (n: number, ids?: string[]) => m.useCohorteStore.setState({ snapshot: snap(n, ids) }),
  };
}

/** Ticket A chosen, on screen and read. */
async function onTicket() {
  const s = await fresh();
  s.chooseTicket(A);
  const unwatch = s.watchTicket();
  calls[0].resolve(ok(detail('a')));
  await settle();
  return { ...s, unwatch, key: s.ticketKey(A) };
}

beforeEach(() => {
  calls.length = 0;
});

describe('acting on a ticket', () => {
  it('sends the request of the contract and changes nothing shown but busy', async () => {
    const { actOnTicket, state, key } = await onTicket();
    const { snapshot, detail: before } = state();
    void actOnTicket(A, 'pause');
    expect(sent('cohorte_act').map((c) => c.args)).toEqual([{ ...A, action: 'pause' }]);
    expect(state().acting[key]).toBe('pause');
    expect(state().detail).toBe(before);
    expect(state().snapshot).toBe(snapshot);
  });

  it('sends nothing on a second click', async () => {
    const { actOnTicket } = await onTicket();
    void actOnTicket(A, 'pause');
    void actOnTicket(A, 'pause');
    void actOnTicket(A, 'stop');
    expect(sent('cohorte_act')).toHaveLength(1);
  });

  it.each([
    ['success', { ok: true, data: null }],
    ['a refusal', fail('COHORTE_REFUSED', 'no')],
    ['a failure', fail('COHORTE_ACTION_FAILED', 'Cohorte did not start. Nothing was done.')],
  ])('reads the ticket again after %s, and stays busy until it lands', async (_, answer) => {
    const { actOnTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').resolve(answer);
    await settle();
    expect(sent('cohorte_ticket')).toHaveLength(2);
    expect(state().acting[key]).toBe('pause');
    last('cohorte_ticket').resolve(ok(detail('a', { pending: 'pause', actions: ['resume', 'stop'] })));
    await settle();
    expect(state().acting[key]).toBeUndefined();
    expect(state().detail?.pending).toBe('pause');
  });

  it('stays busy when a terminal ending drops the read the action waits for', async () => {
    const { actOnTicket, markEnded, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').resolve({ ok: true, data: null });
    await settle();
    markEnded('sh');
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(sent('cohorte_ticket')).toHaveLength(3);
    expect(state().acting[key]).toBe('pause');
    last('cohorte_ticket').resolve(ok(detail('a', { pending: 'pause', actions: ['resume', 'stop'] })));
    await settle();
    expect(state().acting[key]).toBeUndefined();
    expect(state().detail?.pending).toBe('pause');
  });

  it('reads again after the answer even when a read was already under way', async () => {
    const { actOnTicket, revise, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    revise(2);
    expect(sent('cohorte_ticket')).toHaveLength(2);
    last('cohorte_act').resolve({ ok: true, data: null });
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(sent('cohorte_ticket')).toHaveLength(3);
    expect(state().acting[key]).toBe('pause');
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(state().acting[key]).toBeUndefined();
  });

  it('keeps a failure on its ticket, until the next action on it', async () => {
    const { actOnTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').resolve(fail('COHORTE_REFUSED', 'only a person\nat a terminal'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(state().failures[key]).toEqual({ action: 'pause', code: 'COHORTE_REFUSED', message: 'only a person\nat a terminal' });
    void actOnTicket(A, 'pause');
    expect(state().failures[key]).toBeUndefined();
  });

  it('drops a failure once another ticket is chosen', async () => {
    const { actOnTicket, chooseTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').resolve(fail('INTERNAL', 'broke'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    chooseTicket(B);
    expect(state().failures[key]).toBeUndefined();
  });

  it('reports a call that never answered as not confirmed', async () => {
    const { actOnTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').reject(new Error('bridge'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(state().failures[key]?.message).toBe('Cohorte did not confirm. The ticket shows what it reports.');
  });

  it('keeps busy across a change of ticket, and keeps the late failure for the return', async () => {
    const { actOnTicket, chooseTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    chooseTicket(B);
    last('cohorte_ticket').resolve(ok(detail('b')));
    await settle();
    chooseTicket(A);
    expect(state().acting[key]).toBe('pause');
    chooseTicket(B);
    last('cohorte_ticket').resolve(ok(detail('b')));
    await settle();
    last('cohorte_act').resolve(fail('COHORTE_REFUSED', 'no'));
    await settle();
    expect(state().acting[key]).toBeUndefined();
    chooseTicket(A);
    expect(state().failures[key]?.message).toBe('no');
  });

  it('does not stay busy when the ticket is left during the read that follows the answer', async () => {
    const { actOnTicket, chooseTicket, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    last('cohorte_act').resolve({ ok: true, data: null });
    await settle();
    chooseTicket(B);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(state().acting[key]).toBeUndefined();
  });

  describe('a late Keep going (FR-10)', () => {
    const pausing = () => detail('a', { pending: 'pause', actions: ['resume', 'stop'] });
    const checkpoint2 = () => detail('a', { actions: [], ask: { kind: 'checkpoint', checkpoint: 2, questions: [], answers: [] } });

    async function resumedLate(read: CohorteTicketDetail) {
      const s = await onTicket();
      void s.actOnTicket(A, 'resume');
      last('cohorte_act').resolve(fail('COHORTE_REFUSED', 'needs a note'));
      await settle();
      last('cohorte_ticket').resolve(ok(read));
      await settle();
      const reread = async (n: number, d: CohorteTicketDetail) => {
        s.revise(n);
        last('cohorte_ticket').resolve(ok(d));
        await settle();
      };
      return { ...s, reread };
    }

    it('is forgotten once the pause is gone, so a later pause shows no alert', async () => {
      const { reread, state, key } = await resumedLate(detail('a'));
      expect(state().failures[key]).toBeUndefined();
      await reread(2, pausing());
      expect(state().failures[key]).toBeUndefined();
    });

    it('is kept at checkpoint 2, and forgotten once the ticket has moved past it', async () => {
      const { reread, state, key } = await resumedLate(checkpoint2());
      expect(state().failures[key]?.message).toBe('needs a note');
      await reread(2, detail('a'));
      expect(state().failures[key]).toBeUndefined();
    });

    it('is kept while the pause is still pending', async () => {
      const { state, key } = await resumedLate(pausing());
      expect(state().failures[key]?.message).toBe('needs a note');
    });

    it('is forgotten by the read on return when the ticket was left meanwhile', async () => {
      const { actOnTicket, chooseTicket, state, key } = await onTicket();
      void actOnTicket(A, 'resume');
      chooseTicket(B);
      last('cohorte_ticket').resolve(ok(detail('b')));
      await settle();
      last('cohorte_act').resolve(fail('COHORTE_REFUSED', 'needs a note'));
      await settle();
      chooseTicket(A);
      last('cohorte_ticket').resolve(ok(detail('a')));
      await settle();
      expect(state().failures[key]).toBeUndefined();
    });
  });

  it('does not stay busy when the view is closed, and reads on return', async () => {
    const { actOnTicket, watchTicket, unwatch, state, key } = await onTicket();
    void actOnTicket(A, 'pause');
    unwatch();
    last('cohorte_act').resolve({ ok: true, data: null });
    await settle();
    expect(state().acting[key]).toBeUndefined();
    expect(sent('cohorte_ticket')).toHaveLength(1);
    watchTicket();
    expect(sent('cohorte_ticket')).toHaveLength(2);
  });
});

describe('the stop confirmation (FR-7)', () => {
  it('opens on Stop now and sends nothing', async () => {
    const { askStop, state } = await onTicket();
    askStop();
    expect(state().confirming).toBe(true);
    expect(sent('cohorte_act')).toHaveLength(0);
  });

  it('closes on Cancel or Escape', async () => {
    const { askStop, cancelStop, state } = await onTicket();
    askStop();
    cancelStop();
    expect(state().confirming).toBe(false);
  });

  it('closes when another ticket is chosen', async () => {
    const { askStop, chooseTicket, state } = await onTicket();
    askStop();
    chooseTicket(B);
    expect(state().confirming).toBe(false);
  });

  it('closes when stop leaves the actions, and stays while it is offered', async () => {
    const { askStop, revise, state } = await onTicket();
    askStop();
    revise(2);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(state().confirming).toBe(true);
    revise(3);
    last('cohorte_ticket').resolve(ok(detail('a', { actions: [], pending: 'stop' })));
    await settle();
    expect(state().confirming).toBe(false);
  });

  it('closes on Back to tickets', async () => {
    const { askStop, backToTickets, state } = await onTicket();
    askStop();
    backToTickets();
    expect(state().confirming).toBe(false);
    expect(state().atList).toBe(true);
  });

  it('closes on the second click, which stops', async () => {
    const { askStop, actOnTicket, state } = await onTicket();
    askStop();
    void actOnTicket(A, 'stop');
    expect(state().confirming).toBe(false);
    expect(last('cohorte_act').args).toEqual({ ...A, action: 'stop' });
  });
});
