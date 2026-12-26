// Demo Cohorte state: two projects covering every lane, and one that cannot be read. Imported only
// by demo.ts, so it is dropped from a normal build with the rest of the fake fleet.

import type { CohorteSnapshot } from '../../contract/cohorte-tickets';
import { PROJECT_INFRA, PROJECT_LEDGER, PROJECT_ORBIT, T0 } from './fixtures';

const HOUR = 3_600_000;

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
export function cohorteSnapshot(): CohorteSnapshot {
  return {
    projects: [
      { projectId: PROJECT_ORBIT, read: 'ready' },
      { projectId: PROJECT_LEDGER, read: 'ready' },
      { projectId: PROJECT_INFRA, read: 'unavailable' },
    ],
    tickets: [
      { id: 'retry-webhooks', key: 'ORB-412', projectId: PROJECT_ORBIT, title: 'Retry webhooks with a backoff', lane: 'needsYou', ask: 'failed', state: 'failed', detail: 'The gate failed three times on the same test', waitingSince: T0 - 26 * HOUR },
      { id: 'round-currency', key: 'LED-88', projectId: PROJECT_LEDGER, title: 'Round currency at the edge only', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'Which rounding mode should refunds use?', waitingSince: T0 - 5 * HOUR },
      { id: 'freeze-contract', key: 'ORB-418', projectId: PROJECT_ORBIT, title: 'Freeze the session contract', lane: 'needsYou', ask: 'checkpoint', checkpoint: 1, state: 'cp1', detail: 'The plan is ready to approve', waitingSince: T0 - 2 * HOUR },
      { id: 'reconcile-the-supplier-invoices-imported-twice', projectId: PROJECT_LEDGER, title: 'Reconcile invoices imported twice', lane: 'needsYou', ask: 'checkpoint', checkpoint: 2, state: 'cp2', detail: 'The review does not converge: the same finding comes back', waitingSince: T0 - 90 * 60_000 },
      { id: 'public-api-limit', key: 'ORB-420', projectId: PROJECT_ORBIT, title: 'Rate limit the public API', lane: 'needsYou', ask: 'checkpoint', checkpoint: 3, state: 'cp3', detail: 'Ready to ship', waitingSince: T0 - HOUR },
      { id: 'csv-export', key: 'LED-91', projectId: PROJECT_LEDGER, title: 'Export the ledger as CSV', lane: 'needsYou', ask: 'validate', state: 'validate' },
      { id: 'virtual-roster', key: 'ORB-415', projectId: PROJECT_ORBIT, title: 'Move the roster to virtual rows', lane: 'running', state: 'autopilot' },
      { id: 'manual-entry-audit', key: 'LED-90', projectId: PROJECT_LEDGER, title: 'Audit log for manual entries', lane: 'readyToMerge', state: 'pr', pr: 214 },
      { id: 'dark-invoices', key: 'ORB-430', projectId: PROJECT_ORBIT, title: 'Dark mode for the invoices', lane: 'backlog', state: 'backlog' },
      { id: 'multi-currency', key: 'LED-95', projectId: PROJECT_LEDGER, title: 'Accounts in several currencies', lane: 'backlog', state: 'discussion' },
      { id: 'drop-importer', key: 'LED-70', projectId: PROJECT_LEDGER, title: 'Drop the legacy importer', lane: 'done', state: 'done' },
      { id: 'inline-pdf', key: 'ORB-401', projectId: PROJECT_ORBIT, title: 'Render invoices inline as PDF', lane: 'done', state: 'rejected' },
      { id: 'newer-cohorte', key: 'ORB-433', projectId: PROJECT_ORBIT, title: 'Ticket from a newer Cohorte', lane: 'unknown', state: 'rehearsing' },
    ],
  };
}
