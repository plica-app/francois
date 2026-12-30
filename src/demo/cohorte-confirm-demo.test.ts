// The demo offers every decision, one that asks something else and one refused.
import { describe, expect, it } from 'vitest';
import type { CohorteClickDecision } from '../../contract/cohorte-tickets';
import { cohorteDemoEndDecision, cohorteDemoStartDecision } from './cohorte-confirm-demo';
import { cohorteDemoState, cohorteDetail, cohorteSnapshot } from './cohorte-fixtures';

const projectOf = (id: string) => cohorteSnapshot().tickets.find((t) => t.id === id)!.projectId;
const start = (id: string, decision: CohorteClickDecision, state = cohorteDemoState()) =>
  cohorteDemoStartDecision(state, { projectId: projectOf(id), id, decision });
const kind = (r: ReturnType<typeof start>) => (r.ok ? r.data.kind : r.error.code);

describe('the demo decisions', () => {
  it.each<[string, CohorteClickDecision, string]>([
    ['csv-export', 'validate', 'taken'],
    ['csv-export', 'reject', 'confirm'],
    ['public-api-limit', 'ship', 'confirm'],
    ['manual-entry-audit', 'merge', 'confirm'],
    ['reconcile-the-supplier-invoices-imported-twice', 'defer', 'taken'],
    ['reconcile-the-supplier-invoices-imported-twice', 'reframe', 'taken'],
    ['public-api-limit', 'abandon', 'confirm'],
    ['sms-provider', 'takeOver', 'confirm'],
    ['freeze-contract', 'approve', 'taken'],
    ['freeze-contract', 'abandon', 'unexpected'],
    ['reconcile-the-supplier-invoices-imported-twice', 'abandon', 'COHORTE_REFUSED'],
  ])('%s %s: %s', (id, decision, expected) => {
    expect(kind(start(id, decision))).toBe(expected);
  });

  it.each<[string, CohorteClickDecision, (title: string) => string]>([
    ['csv-export', 'reject', (title) => `CP0 — reject "${title}"`],
    ['public-api-limit', 'ship', () => 'CP3 — ship public-api-limit (opens the PR)'],
    ['manual-entry-audit', 'merge', () => 'Merge the PR of manual-entry-audit'],
    ['public-api-limit', 'abandon', () => 'Abandon public-api-limit'],
    ['sms-provider', 'takeOver', () => 'Take over sms-provider (no live holder)'],
  ])('asks about %s (%s) in Cohorte’s own line', (id, decision, line) => {
    const read = cohorteDetail(projectOf(id), id, cohorteDemoState());
    const asked = start(id, decision);
    const asks = asked.ok && asked.data.kind === 'confirm' ? asked.data.asks : '';
    expect(asks).toBe(`${line(read.ok ? read.data.title : '')} — type yes to confirm: `);
  });

  it('moves the ticket on the yes only, once', () => {
    const state = cohorteDemoState();
    const asked = start('public-api-limit', 'ship', state);
    const token = asked.ok && asked.data.kind === 'confirm' ? asked.data.token : '';
    expect(state.revision).toBe(0);
    expect(cohorteDemoEndDecision(state, { token, confirm: true })).toEqual({ ok: true, data: { kind: 'taken' } });
    const read = cohorteDetail(projectOf('public-api-limit'), 'public-api-limit', state);
    expect(read.ok && read.data.decisions).toEqual([]);
    expect(cohorteDemoEndDecision(state, { token, confirm: true }).ok).toBe(false);
    expect(cohorteDemoEndDecision(state, { token, confirm: false })).toEqual({ ok: true, data: null });
  });
});
