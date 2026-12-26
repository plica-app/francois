// Demo Cohorte state: two projects covering every lane, and one that cannot be read. Imported only
// by demo.ts, so it is dropped from a normal build with the rest of the fake fleet.

import type {
  CohorteFlowLine,
  CohorteLineId,
  CohorteSnapshot,
  CohorteTicketDetail,
  CohorteTicketResponse,
} from '../../contract/cohorte-tickets';
import { PROJECT_INFRA, PROJECT_LEDGER, PROJECT_ORBIT, T0 } from './fixtures';

const HOUR = 3_600_000;
const MINUTE = 60_000;

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
export function cohorteSnapshot(): CohorteSnapshot {
  return {
    projects: [
      { projectId: PROJECT_ORBIT, read: 'ready', revision: 1 },
      { projectId: PROJECT_LEDGER, read: 'ready', revision: 1 },
      { projectId: PROJECT_INFRA, read: 'unavailable', revision: 0 },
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

const STEPS: CohorteLineId[] = ['ticket', 'plan', 'build', 'review', 'verify', 'ship', 'merge'];

/** What a finished step publishes. */
const RUNS: Partial<Record<CohorteLineId, Partial<CohorteFlowLine>>> = {
  plan: { model: 'opus', durationMs: 252_000, costUsd: 0.62 },
  build: { model: 'sonnet', durationMs: 665_000, costUsd: 1.42 },
  review: { verdict: 'SHIP', round: 2, durationMs: 588_000, costUsd: 1.21 },
  verify: { durationMs: 182_000, costUsd: 0.68 },
  ship: { durationMs: 41_000, costUsd: 0.09 },
};

/** The seven steps: done before `current`, to do after it. No `current` means all done. */
function flow(current?: CohorteFlowLine, approved?: string): CohorteFlowLine[] {
  const at = current ? STEPS.indexOf(current.id) : STEPS.length;
  const lines: CohorteFlowLine[] = STEPS.map((id, i) => {
    if (current?.id === id) return current;
    return i < at || at < 0 ? { id, state: 'done', ...RUNS[id] } : { id, state: 'todo' };
  });
  if (approved !== undefined) lines.splice(2, 0, { id: 'checkpoint1', state: 'done', note: approved, endedAt: T0 - 7 * HOUR });
  return lines;
}

const PLAN: NonNullable<CohorteTicketDetail['plan']> = {
  summary: 'Move the session payloads into one frozen contract file, then generate both sides from it.',
  criteria: [
    { id: 'C1', text: 'Every session payload is declared once' },
    { id: 'C2', text: 'A field the core does not send fails the build' },
  ],
  contract: 'contract/session.ts\n  SessionMeta { id, name, status }',
  surfaces: [
    { key: 'frontend', tasks: ['Read the types from the contract', 'Remove the local copies'] },
    { key: 'core', tasks: ['Mirror the structs with serde'] },
  ],
  risks: ['Saved sessions from older builds must still load'],
  assumptions: ['No field is renamed'],
  coherence: ['The ticket says one file, the roster needs a second one'],
  questions: ['Should the old event names stay for one release?'],
};

type Ticket = Omit<CohorteTicketDetail, 'id' | 'projectId' | 'title' | 'state'>;

/** A taken ticket, with what Cohorte publishes once it has a branch. */
const taken = (id: string, costUsd: number): Partial<Ticket> => ({
  branch: `feat/${id.toLowerCase()}`,
  worktree: `../wt/${id.toLowerCase()}`,
  costUsd,
  rounds: 1,
});

const base = (need: string, criteria: string[], over: Partial<Ticket>): Ticket => ({
  kind: 'feature',
  priority: 'medium',
  size: 'M',
  requester: 'Dr. Martin · front desk',
  need,
  criteria,
  dependsOn: [],
  createdAt: T0 - 50 * HOUR,
  updatedAt: T0 - HOUR,
  flow: [],
  ...over,
});

function tickets(): Record<string, Ticket> {
  return {
    'ORB-412': base('A webhook that fails once is lost.', ['A failed delivery is retried', 'The retries stop after five'], {
      ...taken('ORB-412', 4.1),
      flow: flow({ id: 'review', state: 'failed', verdict: 'BLOCK', round: 3, durationMs: 1_320_000, costUsd: 2.5 }, 'go'),
      current: 'review',
      ask: { kind: 'failed', line: 'review', reason: 'The gate failed three times on the same test', since: T0 - 26 * HOUR, questions: [] },
    }),
    'LED-88': base('Refunds and invoices round differently.', ['One rounding rule for every amount'], {
      ...taken('LED-88', 1.12),
      flow: flow({ id: 'build', state: 'waiting', costUsd: 0.6 }, 'fine'),
      current: 'build',
      plan: PLAN,
      ask: {
        kind: 'question',
        line: 'build',
        since: T0 - 5 * HOUR,
        questions: [{ question: 'Which rounding mode should refunds use?', options: ['Half up, like the invoices', 'Half even', 'Toward zero'] }],
      },
    }),
    'ORB-418': base('The webview and the core drift apart on session payloads.', ['One file declares each payload'], {
      ...taken('ORB-418', 0.62),
      flow: [
        { id: 'ticket', state: 'done' },
        { id: 'plan', state: 'done', ...RUNS.plan },
        { id: 'checkpoint1', state: 'waiting' },
        ...(['build', 'review', 'verify', 'ship', 'merge'] as const).map((id): CohorteFlowLine => ({ id, state: 'todo' })),
      ],
      current: 'checkpoint1',
      plan: PLAN,
      ask: { kind: 'checkpoint', checkpoint: 1, line: 'checkpoint1', reason: 'The lead wrote the plan.', since: T0 - 2 * HOUR, questions: [] },
    }),
    'ORB-420': base('One client can exhaust the public API.', ['A client over the limit gets a 429'], {
      ...taken('ORB-420', 0.2),
      flow: flow({ id: 'plan', state: 'waiting', model: 'opus' }),
      current: 'plan',
      ask: { kind: 'lead', line: 'plan', reason: 'The lead needs a choice between two limits.', since: T0 - HOUR, questions: [] },
    }),
    'LED-91': base('The accountant wants the ledger in a spreadsheet.', ['One CSV per month'], {
      key: 'CLI-88',
      flow: flow({ id: 'ticket', state: 'waiting' }),
      current: 'ticket',
      ask: { kind: 'validate', line: 'ticket', questions: [] },
    }),
    'ORB-415': base('The roster slows down past a hundred sessions.', ['Only visible rows are mounted'], {
      ...taken('ORB-415', 2.1),
      dependsOn: ['ORB-412'],
      flow: flow({ id: 'review', state: 'running', model: 'sonnet', round: 1, startedAt: T0 - 6 * MINUTE, costUsd: 0.2 }, 'go, keep it small'),
      current: 'review',
    }),
    'LED-90': base('Manual entries leave no trace.', ['Each manual entry is logged with its author'], {
      ...taken('LED-90', 3.4),
      flow: flow({ id: 'merge', state: 'waiting' }, 'yes'),
      current: 'merge',
      pr: { number: 214, state: 'OPEN', checks: 'green' },
    }),
    'ORB-430': base('Invoices stay white in the dark theme.', [], {
      need: undefined,
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
      current: 'plan',
    }),
    'LED-70': base('The old importer is no longer used.', ['The importer and its command are gone'], {
      ...taken('LED-70', 2.8),
      flow: flow().map((l): CohorteFlowLine => (l.id === 'verify' ? { id: 'verify', state: 'unknown' } : l)),
      pr: { number: 198, state: 'MERGED' },
    }),
  };
}

/** One detail per ticket of the list; ORB-433 cannot be read. */
export function cohorteDetail(projectId: string, id: string): CohorteTicketResponse {
  const row = cohorteSnapshot().tickets.find((t) => t.projectId === projectId && t.id === id);
  if (!row) return { ok: false, error: { code: 'INVALID_INPUT', message: 'No such ticket.' } };
  const ticket = tickets()[id];
  if (!ticket) return { ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'Cohorte answered with another schema.' } };
  return { ok: true, data: { id, projectId, title: row.title, state: row.state, ...ticket } };
}
