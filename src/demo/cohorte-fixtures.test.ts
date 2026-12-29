import { describe, expect, it } from 'vitest';
import { PROJECT_LEDGER, PROJECT_ORBIT } from './fixtures';
import { cohorteAct, cohorteAnswer, cohorteDemoState, cohorteDetail, cohorteSnapshot } from './cohorte-fixtures';

describe('demo actions', () => {
  const ask = (state: ReturnType<typeof cohorteDemoState>, id: string) => {
    const r = cohorteDetail(PROJECT_ORBIT, id, state);
    if (!r.ok) throw new Error(`no detail for ${id}`);
    return r.data;
  };
  const act = (state: ReturnType<typeof cohorteDemoState>, id: string, action: 'take' | 'pause' | 'resume' | 'stop') =>
    cohorteAct(state, { projectId: PROJECT_ORBIT, id, action });

  it('pauses, keeps going and stops the running ticket, moving the project’s revision', () => {
    const state = cohorteDemoState();
    expect(ask(state, 'virtual-roster').actions).toEqual(['pause', 'stop']);
    expect(act(state, 'virtual-roster', 'pause').ok).toBe(true);
    expect(ask(state, 'virtual-roster')).toMatchObject({ actions: ['resume', 'stop'], pending: 'pause' });
    expect(cohorteSnapshot(state).projects[0].revision).toBe(2);
    expect(act(state, 'virtual-roster', 'resume').ok).toBe(true);
    expect(ask(state, 'virtual-roster').pending).toBeUndefined();
    expect(act(state, 'virtual-roster', 'stop').ok).toBe(true);
    expect(ask(state, 'virtual-roster')).toMatchObject({ actions: [], ask: { kind: 'checkpoint', checkpoint: 2 } });
    expect(cohorteSnapshot(state).tickets.find((t) => t.id === 'virtual-roster')).toMatchObject({ lane: 'needsYou', checkpoint: 2 });
  });

  it('takes the backlog ticket, which then runs', () => {
    const state = cohorteDemoState();
    expect(ask(state, 'dark-invoices')).toMatchObject({ actions: ['take'], dependsOn: ['virtual-roster'] });
    expect(act(state, 'dark-invoices', 'take').ok).toBe(true);
    expect(ask(state, 'dark-invoices')).toMatchObject({ actions: [], state: 'autopilot', current: 'plan' });
    expect(cohorteSnapshot(state).tickets.find((t) => t.id === 'dark-invoices')?.lane).toBe('running');
  });

  it('has a ticket in progress in the tracker that Cohorte never took', () => {
    const state = cohorteDemoState();
    const found = cohorteSnapshot(state).tickets.find((t) => t.lane === 'backlog' && t.state === 'building');
    expect(found).toMatchObject({ id: 'bulk-edit', projectId: PROJECT_ORBIT });
    expect(ask(state, 'bulk-edit')).toMatchObject({ actions: [], state: 'building' });
    expect(ask(state, 'bulk-edit').flow.map((l) => l.state)).not.toContain('running');
  });

  it('runs nothing the ticket does not offer', () => {
    const state = cohorteDemoState();
    expect(act(state, 'virtual-roster', 'take')).toMatchObject({ ok: false, error: { code: 'COHORTE_ACTION_FAILED' } });
    expect(state.revision).toBe(0);
  });
});

describe('demo answers', () => {
  const askOf = (id: string, state = cohorteDemoState()) => {
    const r = cohorteDetail(PROJECT_ORBIT, id, state);
    if (!r.ok) throw new Error(`no detail for ${id}`);
    return r.data.ask;
  };
  const send = (state: ReturnType<typeof cohorteDemoState>, id: string, answer: 'reply' | 'approve' | 'correct' | 'continue') =>
    cohorteAnswer(state, { projectId: PROJECT_ORBIT, id, answer, words: 'go' });

  it('offers each of the four answers somewhere', () => {
    expect(askOf('freeze-contract')?.answers).toEqual(['reply', 'approve']);
    expect(askOf('public-api-limit')?.answers).toEqual([]);
    const reconcile = cohorteDetail(PROJECT_LEDGER, 'reconcile-the-supplier-invoices-imported-twice');
    expect(reconcile.ok && reconcile.data.ask?.answers).toEqual(['correct', 'continue']);
  });

  it('has a lead with questions, one with a message and one with neither', () => {
    expect(askOf('export-timezones')?.lead?.questions?.length).toBeGreaterThan(0);
    expect(askOf('audit-retention')?.lead?.message).toBeTruthy();
    expect(askOf('sync-calendar')).toMatchObject({ kind: 'lead', answers: ['reply'] });
    expect(askOf('sync-calendar')?.lead).toBeUndefined();
  });

  it('moves the ticket once an answer is taken', () => {
    const state = cohorteDemoState();
    expect(send(state, 'freeze-contract', 'approve').ok).toBe(true);
    expect(askOf('freeze-contract', state)).toBeUndefined();
    expect(cohorteSnapshot(state).tickets.find((t) => t.id === 'freeze-contract')?.lane).toBe('running');
    expect(state.revision).toBe(1);
  });

  it('leaves nothing to decide once answered', () => {
    const state = cohorteDemoState();
    send(state, 'freeze-contract', 'approve');
    const r = cohorteDetail(PROJECT_ORBIT, 'freeze-contract', state);
    expect(r.ok && r.data.decisions).toEqual([]);
  });

  it('gives each sample ticket its own key', () => {
    const keys = cohorteSnapshot().tickets.flatMap((t) => (t.key ? [t.key] : []));
    expect(new Set(keys).size).toBe(keys.length);
  });

  it('refuses one, and sends nothing the ask does not offer', () => {
    const state = cohorteDemoState();
    expect(send(state, 'sync-calendar', 'reply')).toMatchObject({ ok: false, error: { code: 'COHORTE_REFUSED' } });
    expect(send(state, 'freeze-contract', 'continue')).toMatchObject({ ok: false, error: { code: 'COHORTE_ACTION_FAILED' } });
    expect(state.revision).toBe(0);
  });
});

const STEPS = ['ticket', 'plan', 'build', 'review', 'verify', 'ship', 'merge'];
/** The one ticket whose read fails in the demo. */
const UNREADABLE = 'newer-cohorte';

describe('demo ticket details', () => {
  it('has one per ticket of the list, with the seven steps in order and an ask where one is listed', () => {
    for (const row of cohorteSnapshot().tickets.filter((t) => t.id !== UNREADABLE)) {
      const r = cohorteDetail(row.projectId, row.id);
      if (!r.ok) throw new Error(`no detail for ${row.id}`);
      expect(r.data.flow.map((l) => l.id).filter((id) => !id.startsWith('checkpoint'))).toEqual(STEPS);
      expect(r.data.ask?.kind).toBe(row.ask);
    }
  });

  it('has one failing project beside healthy ones, and one lost ticket', () => {
    const snapshot = cohorteSnapshot();
    expect(snapshot.projects.filter((p) => p.problem)).toHaveLength(1);
    expect(snapshot.projects.filter((p) => p.read === 'ready').length).toBeGreaterThan(1);
    expect(snapshot.tickets.filter((t) => t.ask === 'lost')).toHaveLength(1);
  });

  it('fails the read of one, and refuses an unknown ticket', () => {
    expect(cohorteDetail('nope', UNREADABLE)).toMatchObject({ ok: false, error: { code: 'INVALID_INPUT' } });
    const row = cohorteSnapshot().tickets.find((t) => t.id === UNREADABLE);
    expect(cohorteDetail(row?.projectId ?? '', UNREADABLE)).toMatchObject({ ok: false, error: { code: 'COHORTE_READ_FAILED' } });
  });
});
