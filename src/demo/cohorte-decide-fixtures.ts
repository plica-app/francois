// Demo of what there is to decide: ready to ship, stopped on points, stopped on items, red checks with
// and without a repair, and something unread. Dated as each ticket's ask. Imported only by the other
// demo fixtures, with the fake fleet.

import type { CohorteDecide, CohorteTicketMore } from '../../contract/cohorte-tickets';
import { T0 } from './fixtures';

const HOUR = 3_600_000;
const MINUTE = 60_000;

const NO_CRITERIA: CohorteDecide['criteria'] = { total: 0, notProven: 0, proven: 0, unknown: 0, open: [], provenIds: [], provenBy: [] };

const base = (since: number, over: Partial<CohorteDecide>): CohorteDecide => ({
  since,
  points: [],
  items: [],
  criteria: NO_CRITERIA,
  choices: [],
  ...over,
});

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
const reads = (): Record<string, Pick<CohorteTicketMore, 'decide' | 'red'>> => ({
  'public-api-limit': {
    decide: base(T0 - HOUR, {
      ready: true,
      criteria: {
        total: 3,
        notProven: 1,
        proven: 2,
        unknown: 0,
        open: [{ text: 'Existing double bookings are listed for the front desk', why: 'The test data holds no double booking', deferred: true }],
        provenIds: [
          { id: 'C1', text: 'A client over the limit gets a 429' },
          { id: 'C2', text: 'The refusal holds when both requests arrive at the same time' },
        ],
        provenBy: ['tests', 'review'],
      },
      choices: [
        { question: 'Where is the call over the limit refused?', chosen: 'In the core, **before** the handler', why: 'The plan said so: `limit::check` runs first' },
        { question: 'What does the client see?', chosen: 'A 429 with the delay to wait', why: 'The recommended choice' },
      ],
      smallChoices: 3,
      leftAside: { counts: [{ severity: 'low', n: 2 }], first: 'The migration’s name could say what it adds' },
      costUsd: 3.4,
      workMs: 23 * MINUTE,
      waitedMs: MINUTE,
    }),
  },
  'reconcile-the-supplier-invoices-imported-twice': {
    decide: base(T0 - 90 * MINUTE, {
      points: [
        { kind: 'review', where: 'core/src/import.rs:88', what: 'Two imports at once can both insert', needs: 'Choose between a unique key and a lock' },
        { what: 'The old duplicates stay in the books' },
      ],
      criteria: { total: 2, notProven: 0, proven: 1, unknown: 1, open: [], provenIds: [{ id: 'C1', text: 'An invoice imported again is ignored' }], provenBy: ['tests'] },
      costUsd: 3.2,
      workMs: 41 * MINUTE,
    }),
  },
  'retry-webhooks': {
    decide: base(T0 - 26 * HOUR, {
      items: [
        { item: 'Register the webhook secret in production', why: 'No stage holds the production key', needs: 'Add it, then continue' },
        { item: 'Confirm the retry limit with the partner', why: 'Only a person can ask them' },
      ],
      costUsd: 4.1,
    }),
  },
  'audit-export': {
    decide: base(T0 - 4 * MINUTE, { unread: 'The verify report of this run is missing from the worktree.' }),
  },
  'manual-entry-audit': {
    red: {
      pr: 214,
      failed: [
        {
          name: 'test (ubuntu)',
          tookMs: 192_000,
          errors: ['FAIL src/audit.test.ts > logs the author of a manual entry', 'AssertionError: expected undefined to be "martin"'],
        },
        { name: 'lint', tookMs: 41_000, errors: [], why: 'The log of this job has expired.' },
      ],
      other: [{ name: 'deploy preview', conclusion: 'cancelled' }],
      passed: 14,
      repair: 'start',
      note: 'Cohorte has two repair rounds left.',
    },
  },
  'sms-provider': {
    red: {
      pr: 231,
      failed: [{ name: 'build', errors: ['error[E0425]: cannot find value `provider` in this scope'] }],
      other: [],
      passed: 6,
      repair: 'unpushed',
    },
  },
});

/** A repaired ticket has no red checks left. */
export function decideOf(id: string, repaired = false): Pick<CohorteTicketMore, 'decide' | 'red'> {
  const read = reads()[id] ?? {};
  return repaired ? { decide: read.decide } : read;
}
