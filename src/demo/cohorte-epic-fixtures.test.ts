import { describe, expect, it } from 'vitest';
import { cohorteDemoState, cohorteSnapshot } from './cohorte-fixtures';
import { cohorteEpic, cohorteEpicAct } from './cohorte-epic-fixtures';
import { PROJECT_LEDGER, PROJECT_ORBIT } from './fixtures';

const NEW = { projectId: PROJECT_LEDGER, id: 'month-close' };
const LIVE = { projectId: PROJECT_ORBIT, id: 'agenda-v2' };

const read = (state: ReturnType<typeof cohorteDemoState>, ref: typeof NEW) => {
  const r = cohorteEpic(state, ref);
  if (!r.ok) throw new Error(r.error.message);
  return r.data;
};

describe('the demo epics', () => {
  it('lists one never started and one running with a ticket that waits', () => {
    const { epics, tickets } = cohorteSnapshot();
    expect(epics.map((e) => [e.id, e.lane, !!e.run])).toEqual([
      ['agenda-v2', 'running', true],
      ['month-close', 'backlog', false],
    ]);
    const waits = read(cohorteDemoState(), LIVE).tickets.filter((t) => tickets.find((r) => r.id === t.id)?.lane === 'needsYou');
    expect(waits).toHaveLength(1);
    expect(tickets.some((t) => epics.some((e) => e.id === t.id))).toBe(false);
  });

  it('answers the four actions, the state following each', () => {
    const state = cohorteDemoState();
    const act = (action: 'start' | 'pause' | 'resume' | 'stop') => cohorteEpicAct(state, { ...NEW, action });
    expect(read(state, NEW).actions).toEqual(['start']);
    expect(act('pause').ok).toBe(false);
    expect(act('start').ok).toBe(true);
    expect(read(state, NEW).actions).toEqual(['pause', 'stop']);
    expect(act('pause').ok).toBe(true);
    expect(read(state, NEW).actions).toEqual(['resume', 'stop']);
    expect(act('resume').ok).toBe(true);
    expect(act('stop').ok).toBe(true);
    expect(read(state, NEW)).toMatchObject({ actions: ['resume'], run: { running: false, paused: true } });
    expect(cohorteSnapshot(state).epics.find((e) => e.id === NEW.id)).toMatchObject({ run: { running: false } });
  });

  it('refuses an epic it does not know', () => {
    expect(cohorteEpic(cohorteDemoState(), { projectId: PROJECT_ORBIT, id: 'nope' })).toMatchObject({ ok: false });
  });
});
