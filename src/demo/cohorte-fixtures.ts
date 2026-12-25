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
      { id: 'ORB-412', projectId: PROJECT_ORBIT, title: 'Retry webhooks with a backoff', lane: 'needsYou', ask: 'failed', state: 'failed', detail: 'The gate failed three times on the same test', waitingSince: T0 - 26 * HOUR },
      { id: 'LED-88', projectId: PROJECT_LEDGER, title: 'Round currency at the edge only', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'Which rounding mode should refunds use?', waitingSince: T0 - 5 * HOUR },
      { id: 'ORB-418', projectId: PROJECT_ORBIT, title: 'Freeze the session contract', lane: 'needsYou', ask: 'checkpoint', state: 'cp1', waitingSince: T0 - 2 * HOUR },
      { id: 'ORB-420', projectId: PROJECT_ORBIT, title: 'Rate limit the public API', lane: 'needsYou', ask: 'lead', state: 'framing', detail: 'The lead waits for your reply', waitingSince: T0 - HOUR },
      { id: 'LED-91', projectId: PROJECT_LEDGER, title: 'Export the ledger as CSV', lane: 'needsYou', ask: 'validate', state: 'validate' },
      { id: 'ORB-415', projectId: PROJECT_ORBIT, title: 'Move the roster to virtual rows', lane: 'running', state: 'autopilot' },
      { id: 'LED-90', projectId: PROJECT_LEDGER, title: 'Audit log for manual entries', lane: 'readyToMerge', state: 'pr', pr: 214 },
      { id: 'ORB-430', projectId: PROJECT_ORBIT, title: 'Dark mode for the invoices', lane: 'backlog', state: 'backlog' },
      { id: 'LED-70', projectId: PROJECT_LEDGER, title: 'Drop the legacy importer', lane: 'done', state: 'done' },
      { id: 'ORB-433', projectId: PROJECT_ORBIT, title: 'Ticket from a newer Cohorte', lane: 'unknown', state: 'rehearsing' },
    ],
  };
}
