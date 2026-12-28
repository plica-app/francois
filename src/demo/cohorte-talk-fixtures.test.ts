import { describe, expect, it } from 'vitest';
import { PROJECT_LEDGER, PROJECT_ORBIT } from './fixtures';
import { cohorteDemoState, cohorteDetail, cohorteSnapshot } from './cohorte-fixtures';
import { cohorteDemoAdvance, cohorteDemoDrop, cohorteDemoReply, cohorteDemoStart } from './cohorte-talk-fixtures';

type State = ReturnType<typeof cohorteDemoState>;
const talkOf = (state: State, runId: string) => cohorteSnapshot(state).talks.find((t) => t.runId === runId);

describe('demo conversations', () => {
  it('has one conversation per state and one project on an old Cohorte', () => {
    const snapshot = cohorteSnapshot();
    expect(snapshot.talks.map((t) => t.state).sort()).toEqual(['asks', 'failed', 'filed', 'lost', 'waits', 'writing']);
    expect(snapshot.projects.find((p) => p.projectId === PROJECT_ORBIT)?.talks).toBe(true);
    expect(snapshot.projects.find((p) => p.projectId === PROJECT_LEDGER)?.talks).toBe(false);
  });

  it('asks questions, then writes a ticket that waits for validation', () => {
    const state = cohorteDemoState();
    const started = cohorteDemoStart(state, { projectId: PROJECT_ORBIT, need: 'Print the day’s agenda\nfor the front desk' });
    if (!started.ok || !started.data.runId) throw new Error('not started');
    const runId = started.data.runId;
    expect(talkOf(state, runId)).toMatchObject({ state: 'writing', lane: 'running', title: 'Print the day’s agenda' });

    cohorteDemoAdvance(state, runId);
    expect(talkOf(state, runId)).toMatchObject({ state: 'asks', lane: 'needsYou' });
    expect(cohorteDemoReply(state, { projectId: PROJECT_ORBIT, runId, words: 'Both' }).ok).toBe(true);
    expect(talkOf(state, runId)).toMatchObject({ state: 'writing', questions: [] });

    cohorteDemoAdvance(state, runId);
    const filed = talkOf(state, runId);
    expect(filed).toMatchObject({ state: 'filed' });
    expect(filed?.lane).toBeUndefined();
    const id = filed?.tickets[0] ?? '';
    expect(cohorteSnapshot(state).tickets.find((t) => t.id === id)).toMatchObject({ lane: 'needsYou', ask: 'validate' });
    const detail = cohorteDetail(PROJECT_ORBIT, id, state);
    expect(detail.ok && detail.data.decisions).toEqual(['validate', 'reject']);
  });

  it('refuses a reply to the waiting one, and drops a conversation', () => {
    const state = cohorteDemoState();
    expect(cohorteDemoReply(state, { projectId: PROJECT_ORBIT, runId: 'talk-waits', words: 'go' })).toMatchObject({
      ok: false,
      error: { code: 'COHORTE_REFUSED' },
    });
    expect(cohorteDemoDrop(state, { projectId: PROJECT_ORBIT, runId: 'talk-waits' }).ok).toBe(true);
    expect(talkOf(state, 'talk-waits')).toBeUndefined();
    expect(cohorteDemoDrop(state, { projectId: PROJECT_ORBIT, runId: 'talk-waits' }).ok).toBe(false);
  });
});
