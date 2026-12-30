// The demo's tickets for the Decide tab: ready, stopped on points and on items, red with and without
// a repair, and one with something unread.
import { describe, expect, it } from 'vitest';
import { cohorteTicketMore } from './cohorte-changes-fixtures';
import { cohorteDetail, cohorteDemoState, cohorteRepair, cohorteSnapshot } from './cohorte-fixtures';

const more = (id: string, state = cohorteDemoState()) => {
  const r = cohorteTicketMore(id, state.tickets[id] === 'repairing');
  if (!r.ok) throw new Error('no read');
  return r.data;
};
const rowOf = (id: string) => cohorteSnapshot().tickets.find((t) => t.id === id)!;

describe('the demo of the Decide tab', () => {
  it('covers each case', () => {
    expect(more('public-api-limit').decide?.ready).toBe(true);
    expect(more('reconcile-the-supplier-invoices-imported-twice').decide?.points.length).toBeGreaterThan(0);
    expect(more('retry-webhooks').decide?.items.length).toBeGreaterThan(0);
    expect(more('manual-entry-audit').red?.repair).toBe('start');
    expect(more('sms-provider').red?.repair).not.toBe('start');
    expect(more('audit-export').decide?.unread).toBeTruthy();
  });

  it('dates each account as its ask, so it is drawn', () => {
    for (const id of ['public-api-limit', 'reconcile-the-supplier-invoices-imported-twice', 'retry-webhooks', 'audit-export']) {
      const read = cohorteDetail(rowOf(id).projectId, id);
      expect(read.ok && read.data.ask?.since).toBe(more(id).decide?.since);
    }
  });

  it('offers Correct at checkpoint 3', () => {
    const read = cohorteDetail(rowOf('public-api-limit').projectId, 'public-api-limit');
    expect(read.ok && read.data.ask?.answers).toEqual([]);
    expect(read.ok && read.data.decisions).toEqual(['ship', 'correct', 'abandon']);
  });

  it('repairs only a ticket that says so, for its own pull request', () => {
    const state = cohorteDemoState();
    const { projectId } = rowOf('manual-entry-audit');
    const id = 'manual-entry-audit';
    const pr = more(id).red!.pr;
    expect(cohorteRepair(state, { projectId, id, pr: pr + 1 })).toMatchObject({ ok: false, error: { code: 'COHORTE_ACTION_FAILED' } });
    expect(cohorteRepair(state, { projectId, id, pr })).toEqual({ ok: true, data: null });
    expect(more(id, state).red).toBeUndefined();
    expect(cohorteSnapshot(state).tickets.find((t) => t.id === id)?.lane).toBe('running');
  });
});
