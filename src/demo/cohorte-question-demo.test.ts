// The demo's stage questions: one, three with one of several choices, one for a terminal only, a
// permission, and one answered elsewhere.
import { describe, expect, it } from 'vitest';
import { GONE_MESSAGE } from '../lib/cohorte-requests';
import { cohorteAnswerQuestion, cohorteDemoState, cohorteDetail } from './cohorte-fixtures';
import { PROJECT_LEDGER, PROJECT_ORBIT } from './fixtures';

const ask = (id: string, projectId: string, state = cohorteDemoState()) => {
  const r = cohorteDetail(projectId, id, state);
  if (!r.ok) throw new Error(`no detail for ${id}`);
  return r.data.ask;
};

describe('the demo questions', () => {
  it('covers each form', () => {
    expect(ask('round-currency', PROJECT_LEDGER)?.request).toMatchObject({ answerable: true, questions: [{ multiSelect: false }] });
    const three = ask('export-format', PROJECT_ORBIT)?.request;
    expect(three?.questions).toHaveLength(3);
    expect(three?.questions.filter((q) => q.multiSelect)).toHaveLength(1);
    expect(ask('rotate-keys', PROJECT_ORBIT)?.request?.answerable).toBe(false);
    expect(ask('audit-export', PROJECT_ORBIT)?.kind).toBe('permission');
    expect(ask('seat-map', PROJECT_ORBIT)?.request?.answerable).toBe(true);
  });

  it('takes an answer and moves the ticket on', () => {
    const state = cohorteDemoState();
    const request = ask('round-currency', PROJECT_LEDGER, state)!.request!.id;
    expect(cohorteAnswerQuestion(state, { projectId: PROJECT_LEDGER, id: 'round-currency', request, answers: [{ chosen: [0] }] }).ok).toBe(true);
    expect(ask('round-currency', PROJECT_LEDGER, state)).toBeUndefined();
  });

  it('says a question answered elsewhere is gone, and refuses a terminal-only one', () => {
    const state = cohorteDemoState();
    const send = (id: string) =>
      cohorteAnswerQuestion(state, { projectId: PROJECT_ORBIT, id, request: ask(id, PROJECT_ORBIT, state)!.request!.id, answers: [{ chosen: [0] }] });
    expect(send('seat-map')).toEqual({ ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: GONE_MESSAGE } });
    expect(ask('seat-map', PROJECT_ORBIT, state)).toBeUndefined();
    expect(send('rotate-keys').ok).toBe(false);
  });
});
