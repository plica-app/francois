// Demo Cohorte state: two projects covering every lane, and one that cannot be read. Imported only
// by demo.ts, so it is dropped from a normal build with the rest of the fake fleet.

import type {
  CohorteActRequest,
  CohorteActResponse,
  CohorteAction,
  CohorteAnswerQuestionRequest,
  CohorteAnswerQuestionResponse,
  CohorteAnswerRequest,
  CohorteAnswerResponse,
  CohorteDecision,
  CohorteFlowLine,
  CohorteLeadAsk,
  CohorteLineId,
  CohorteRepairRequest,
  CohorteRepairResponse,
  CohorteSnapshot,
  CohorteStageQuestion,
  CohorteStageRequest,
  CohorteSync,
  CohorteTalk,
  CohorteTicketDetail,
  CohorteTicketResponse,
  CohorteTicketRow,
} from '../../contract/cohorte-tickets';
import { GONE_MESSAGE } from '../lib/cohorte-requests';
import { decideOf } from './cohorte-decide-fixtures';
import { cohorteEpicRows, type EpicRun } from './cohorte-epic-fixtures';
import { demoTalks } from './cohorte-talk-fixtures';
import { PROJECT_INFRA, PROJECT_LEDGER, PROJECT_ORBIT, T0 } from './fixtures';

const HOUR = 3_600_000;
const MINUTE = 60_000;

/** Where the demo's actions have left a ticket. */
type Acted = 'taken' | 'pausing' | 'held' | 'stopped' | 'answered' | 'repairing';

export interface CohorteDemoState {
  /** Bumped by every action, as a project's revision is. */
  revision: number;
  tickets: Record<string, Acted>;
  talks: CohorteTalk[];
  /** The conversations already answered, and the tickets they wrote. */
  replied: string[];
  written: CohorteTicketRow[];
  epics: Record<string, EpicRun>;
  /** The projects whose tickets are in Jira. The ledger's is first: they are read by name. */
  syncs: Record<string, CohorteSync>;
}

export const cohorteDemoState = (): CohorteDemoState => ({
  revision: 0,
  tickets: {},
  talks: demoTalks(),
  replied: [],
  written: [],
  epics: {},
  syncs: { [PROJECT_LEDGER]: { state: 'idle' }, [PROJECT_ORBIT]: { state: 'idle', at: T0 - 12 * MINUTE } },
});

/** What an action leaves behind: the ticket's row in the list. */
function actedRow(row: CohorteTicketRow, acted: Acted | undefined): CohorteTicketRow {
  if (acted === 'taken') return { ...row, lane: 'running', state: 'autopilot' };
  if (acted === 'answered' || acted === 'repairing') {
    return { id: row.id, key: row.key, projectId: row.projectId, title: row.title, epic: row.epic, lane: 'running', state: 'autopilot' };
  }
  if (acted === 'stopped') return { ...row, lane: 'needsYou', ask: 'checkpoint', checkpoint: 2, state: 'cp2', detail: 'Stopped from the view' };
  return row;
}

/** What `audit-export` asks to run, on its row and in its tab. */
const AUDIT_COMMAND = 'git add src/**/*.ts && git commit -m "audit export `date +%F`"';

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
export function cohorteSnapshot(state: CohorteDemoState = cohorteDemoState()): CohorteSnapshot {
  const base = demoSnapshot();
  return {
    ...base,
    projects: base.projects.map((p) => {
      if (p.read !== 'ready') return p;
      const sync = state.syncs[p.projectId];
      return { ...p, revision: p.revision + state.revision, ...(sync ? { tracker: 'jira' as const, sync } : {}) };
    }),
    tickets: [...state.written, ...base.tickets].map((t) => actedRow(t, state.tickets[t.id])),
    talks: state.talks,
    epics: cohorteEpicRows(state),
  };
}

function demoSnapshot(): Omit<CohorteSnapshot, 'talks' | 'epics'> {
  return {
    planned: true,
    projects: [
      { projectId: PROJECT_ORBIT, read: 'ready', revision: 1, source: 1, talks: true, grouped: true },
      // An older Cohorte: its tickets are read, but it holds no conversation.
      { projectId: PROJECT_LEDGER, read: 'ready', revision: 1, source: 2, talks: false },
      // Its saved `cohorteDir` is a project's .claude: nothing is read, and a folder is offered.
      { projectId: PROJECT_INFRA, read: 'unavailable', revision: 0, source: 0, problem: { kind: 'wrongFolder' } },
    ],
    tickets: [
      { id: 'sms-provider', key: 'ORB-422', projectId: PROJECT_ORBIT, title: 'Send reminders by SMS', lane: 'needsYou', ask: 'lost', state: 'autopilot', detail: 'The terminal that drove it was closed', waitingSince: T0 - 3 * HOUR },
      { id: 'retry-webhooks', key: 'ORB-412', projectId: PROJECT_ORBIT, title: 'Retry webhooks with a backoff', lane: 'needsYou', ask: 'failed', state: 'failed', detail: 'The gate failed three times on the same test', waitingSince: T0 - 26 * HOUR },
      { id: 'round-currency', key: 'LED-88', projectId: PROJECT_LEDGER, title: 'Round currency at the edge only', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'Which rounding mode should refunds use?', detailParts: [{ text: 'Which rounding mode should ' }, { text: 'refunds', strong: true }, { text: ' use?' }], waitingSince: T0 - 5 * HOUR },
      { id: 'freeze-contract', key: 'ORB-418', projectId: PROJECT_ORBIT, title: 'Freeze the session contract', titleParts: FREEZE_TITLE_PARTS, lane: 'needsYou', ask: 'checkpoint', checkpoint: 1, state: 'cp1', epic: 'agenda-v2', detail: 'The plan is ready to approve', waitingSince: T0 - 2 * HOUR },
      { id: 'reconcile-the-supplier-invoices-imported-twice', projectId: PROJECT_LEDGER, title: 'Reconcile invoices imported twice', lane: 'needsYou', ask: 'checkpoint', checkpoint: 2, state: 'cp2', detail: 'The review does not converge: the same finding comes back', waitingSince: T0 - 90 * 60_000 },
      { id: 'public-api-limit', key: 'ORB-420', projectId: PROJECT_ORBIT, title: 'Rate limit the public API', lane: 'needsYou', ask: 'checkpoint', checkpoint: 3, state: 'cp3', detail: 'Ready to ship', waitingSince: T0 - HOUR },
      { id: 'audit-export', key: 'ORB-425', projectId: PROJECT_ORBIT, title: 'Export the audit log', epic: 'audit-trail', lane: 'needsYou', ask: 'permission', state: 'autopilot', detail: AUDIT_COMMAND, waitingSince: T0 - 4 * MINUTE },
      { id: 'export-timezones', key: 'ORB-424', projectId: PROJECT_ORBIT, title: 'Show times in the patient’s zone', lane: 'needsYou', ask: 'lead', state: 'framing', waitingSince: T0 - 40 * MINUTE },
      { id: 'audit-retention', key: 'ORB-426', projectId: PROJECT_ORBIT, title: 'Keep audit entries for a year', epic: 'audit-trail', lane: 'needsYou', ask: 'lead', state: 'framing', waitingSince: T0 - 30 * MINUTE },
      { id: 'sync-calendar', key: 'ORB-428', projectId: PROJECT_ORBIT, title: 'Sync the practitioners’ calendar', lane: 'needsYou', ask: 'lead', state: 'framing', waitingSince: T0 - 20 * MINUTE },
      { id: 'export-format', key: 'ORB-434', projectId: PROJECT_ORBIT, title: 'Export appointments as CSV', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'Three questions about the file', waitingSince: T0 - 3 * MINUTE },
      { id: 'rotate-keys', key: 'ORB-435', projectId: PROJECT_ORBIT, title: 'Rotate the API keys', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'May the old keys be revoked now?', waitingSince: T0 - 6 * MINUTE },
      { id: 'seat-map', key: 'ORB-436', projectId: PROJECT_ORBIT, title: 'Show a map of the waiting room', lane: 'needsYou', ask: 'question', state: 'autopilot', detail: 'Which drawing should be used?', waitingSince: T0 - 9 * MINUTE },
      { id: 'csv-export', key: 'LED-91', projectId: PROJECT_LEDGER, title: 'Export the ledger as CSV', lane: 'needsYou', ask: 'validate', state: 'validate' },
      { id: 'virtual-roster', key: 'ORB-415', projectId: PROJECT_ORBIT, title: 'Move the roster to virtual rows', epic: 'agenda-v2', lane: 'running', state: 'autopilot' },
      { id: 'manual-entry-audit', key: 'LED-90', projectId: PROJECT_LEDGER, title: 'Audit log for manual entries', lane: 'readyToMerge', state: 'pr', pr: 214 },
      // Cohorte's order: those that wait for none first, then by their epic's key.
      { id: 'reminder-choice', key: 'ORB-461', projectId: PROJECT_ORBIT, title: 'Choose how each patient is reminded', epic: 'patient-reminders', lane: 'backlog', state: 'backlog' },
      { id: 'bulk-edit', key: 'ORB-431', projectId: PROJECT_ORBIT, title: 'Edit several appointments at once', lane: 'backlog', state: 'building' },
      { id: 'print-the-agenda-of-the-day', projectId: PROJECT_ORBIT, title: 'Print the agenda of the day', lane: 'backlog', state: 'backlog' },
      { id: 'dark-invoices', key: 'ORB-430', projectId: PROJECT_ORBIT, title: 'Dark mode for the invoices', epic: 'agenda-v2', waitsFor: ['virtual-roster'], lane: 'backlog', state: 'backlog' },
      { id: 'reminder-email', key: 'ORB-462', projectId: PROJECT_ORBIT, title: 'Send the reminder by e-mail', epic: 'patient-reminders', waitsFor: ['reminder-choice'], lane: 'backlog', state: 'backlog' },
      { id: 'multi-currency', key: 'LED-95', projectId: PROJECT_LEDGER, title: 'Accounts in several currencies', lane: 'backlog', state: 'discussion' },
      { id: 'drop-importer', key: 'LED-70', projectId: PROJECT_LEDGER, title: 'Drop the legacy importer', lane: 'done', state: 'done' },
      { id: 'inline-pdf', key: 'ORB-401', projectId: PROJECT_ORBIT, title: 'Render invoices inline as PDF', lane: 'done', state: 'rejected' },
      { id: 'newer-cohorte', key: 'ORB-433', projectId: PROJECT_ORBIT, title: 'Ticket from a newer Cohorte', lane: 'unknown', state: 'rehearsing' },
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

/** A plan long enough for its tab to scroll between the head and the bar. */
const LONG_PLAN: NonNullable<CohorteTicketDetail['plan']> = {
  ...PLAN,
  summary: [
    '## One file per feature',
    '',
    'Move the session payloads into **one frozen contract file**, then generate both sides from `contract/session.ts`:',
    '',
    '1. the webview reads the types',
    '2. the core mirrors them, as [serde](https://serde.rs) expects',
  ].join('\n'),
  risks: ['**Saved sessions** from older builds must still load, `status` included'],
  criteria: Array.from({ length: 14 }, (_, i) => ({ id: `C${i + 1}`, text: `Payload ${i + 1} is declared **once** and read from the \`contract\` on both sides` })),
  surfaces: [
    { key: 'frontend', tasks: Array.from({ length: 9 }, (_, i) => `Move view ${i + 1} to the contract types`) },
    { key: 'core', tasks: Array.from({ length: 9 }, (_, i) => `Mirror struct ${i + 1} with serde`) },
  ],
};

/** Markdown, as a tracker writes it. */
const NOTES = [
  '## What the desk sees',
  '',
  'A patient books **months** ahead and hears nothing until the day.',
  '',
  '- the reminder goes out at `18:00`',
  '- nothing is sent on a cancelled appointment',
  '',
  'See [the agenda rules](https://example.com/agenda).',
  '',
  '| Appointment | Channel | Sent at | Practitioner | When it fails | Who is told | Kept for |',
  '|---|---|---|---|---|---|---|',
  '| Consultation | SMS | 18:00 the day before | Dr. Martin | Retried twice | The front desk | 30 days |',
  '',
  '```',
  'reminders.schedule({ channel: "sms", sendAt: dayBefore(appointment.startsAt, "18:00"), retries: 2, onFailure: "tell-the-front-desk" })',
  '```',
].join('\n');

/** A title as the core sends it: the plain words, and how they were marked. */
const FREEZE_TITLE_PARTS: CohorteTicketDetail['titleParts'] =[{ text: 'Freeze the ' }, { text: 'session', code: true }, { text: ' ' }, { text: 'contract', strong: true }];

type Ticket = Omit<CohorteTicketDetail, 'id' | 'projectId' | 'title' | 'state' | 'actions' | 'pending' | 'decisions'>;

/** What each sample ticket lets a person decide; none listed: nothing. */
const DECISIONS: Record<string, CohorteDecision[]> = {
  'sms-provider': ['takeOver'],
  'round-currency': ['answer'],
  'export-format': ['answer'],
  'rotate-keys': ['answer'],
  'seat-map': ['answer'],
  'audit-export': ['answer'],
  'freeze-contract': ['abandon'],
  'public-api-limit': ['ship', 'correct', 'abandon'],
  'reconcile-the-supplier-invoices-imported-twice': ['reframe', 'defer', 'abandon'],
  'csv-export': ['validate', 'reject'],
  'manual-entry-audit': ['merge'],
};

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
  feedback: [],
  createdAt: T0 - 50 * HOUR,
  updatedAt: T0 - HOUR,
  flow: [],
  ...over,
});

const stageRequest = (id: string, questions: CohorteStageQuestion[]): CohorteStageRequest => ({
  id,
  stage: 'build',
  at: T0 - 3 * MINUTE,
  questions,
  answerable: true,
});

/** A ticket whose build stage asks. */
function questionTicket(need: string, request: CohorteStageRequest): Ticket {
  return base(need, [], {
    ...taken('question', 0.5),
    flow: flow({ id: 'build', state: 'waiting', costUsd: 0.2 }, 'go'),
    current: 'build',
    ask: { kind: 'question', line: 'build', since: T0 - 3 * MINUTE, questions: [], answers: [], request },
  });
}

/** A ticket whose lead waits while it frames the plan. */
function leadTicket(need: string, lead?: CohorteLeadAsk): Ticket {
  return base(need, [], {
    flow: flow({ id: 'plan', state: 'waiting' }),
    current: 'plan',
    ask: { kind: 'lead', line: 'plan', since: T0 - 30 * MINUTE, questions: [], answers: ['reply'], lead },
  });
}

function tickets(): Record<string, Ticket> {
  return {
    'retry-webhooks': base('A webhook that fails once is lost.', ['A failed delivery is retried', 'The retries stop after five'], {
      ...taken('retry-webhooks', 4.1),
      flow: flow({ id: 'review', state: 'failed', verdict: 'BLOCK', round: 3, durationMs: 1_320_000, costUsd: 2.5 }, 'go'),
      current: 'review',
      ask: { kind: 'failed', line: 'review', reason: 'The gate failed three times on the same test', since: T0 - 26 * HOUR, questions: [], answers: [] },
    }),
    'sms-provider': base('Patients miss appointments they booked long ago.', ['A reminder goes out the day before'], {
      ...taken('sms-provider', 1.8),
      flow: flow({ id: 'review', state: 'failed', round: 1, startedAt: T0 - 3 * HOUR, costUsd: 0.4 }, 'go'),
      current: 'review',
      notes: NOTES,
      feedback: ['Send it the evening before, not the same morning.', 'No message on Sundays.'],
      ask: { kind: 'lost', line: 'review', reason: 'The terminal that drove it was closed', since: T0 - 3 * HOUR, questions: [], answers: [] },
      pr: { number: 231, state: 'OPEN', checks: 'red' },
    }),
    'round-currency': base('Refunds and invoices round differently.', ['One rounding rule for every amount'], {
      ...taken('round-currency', 1.12),
      flow: flow({ id: 'build', state: 'waiting', costUsd: 0.6 }, 'fine'),
      current: 'build',
      plan: PLAN,
      ask: {
        kind: 'question',
        line: 'build',
        since: T0 - 5 * HOUR,
        answers: [],
        questions: [{ question: 'Which rounding mode should refunds use?', options: ['Half up, like the invoices', 'Half even', 'Toward zero'] }],
        request: stageRequest('rounding', [
          {
            question: 'Which rounding mode should refunds use?',
            multiSelect: false,
            options: [
              { label: 'Half up', description: 'Like the invoices', recommended: true },
              { label: 'Half even', description: 'The accountant’s habit' },
              { label: 'Toward zero' },
            ],
          },
        ]),
      },
    }),
    'export-format': questionTicket('The front desk opens the export in Excel.', stageRequest('export', [
      {
        question: 'Which separator should the file use?',
        multiSelect: false,
        options: [
          { label: 'Semicolon', description: 'Opens as columns in Excel, in French', recommended: true },
          { label: 'Comma', description: 'The usual CSV, for **other programs**: `,` between values' },
          { label: 'Let the user choose', description: 'One more field on the export page' },
        ],
      },
      { question: 'Which columns belong in it? The **patient** is always first, as `export.columns` says.', multiSelect: true, options: [{ label: 'Patient' }, { label: 'Practitioner' }, { label: 'Notes' }] },
      { header: 'File name', question: 'What should the file be called?', multiSelect: false, options: [] },
    ])),
    'rotate-keys': questionTicket(
      'The keys are a year old.',
      {
        ...stageRequest('rotate', [{ question: 'May the old keys be revoked now?', multiSelect: false, options: [{ label: 'Revoke' }, { label: 'Keep' }] }]),
        answerable: false,
      },
    ),
    'seat-map': questionTicket(
      'Patients do not know where to sit.',
      stageRequest('seats', [{ question: 'Which drawing should be used?', multiSelect: false, options: [{ label: 'The architect’s' }, { label: 'A new one' }] }]),
    ),
    'freeze-contract': base('The webview and the core drift apart on session payloads.', ['One file declares each payload'], {
      ...taken('freeze-contract', 0.62),
      flow: [
        { id: 'ticket', state: 'done' },
        { id: 'plan', state: 'done', ...RUNS.plan },
        { id: 'checkpoint1', state: 'waiting' },
        ...(['build', 'review', 'verify', 'ship', 'merge'] as const).map((id): CohorteFlowLine => ({ id, state: 'todo' })),
      ],
      current: 'checkpoint1',
      plan: LONG_PLAN,
      notes: NOTES,
      feedback: ['One file, even if it grows.'],
      ask: { kind: 'checkpoint', checkpoint: 1, line: 'checkpoint1', reason: 'The lead wrote the plan.', since: T0 - 2 * HOUR, questions: [], answers: ['reply', 'approve'] },
    }),
    'public-api-limit': base('One client can exhaust the public API.', ['A client over the limit gets a 429'], {
      ...taken('public-api-limit', 0.2),
      flow: flow({ id: 'ship', state: 'waiting' }, 'go'),
      current: 'ship',
      ask: {
        kind: 'checkpoint',
        checkpoint: 3,
        line: 'ship',
        reason: 'The review and the checks are clean. Shipping commits, pushes and opens the pull request.',
        since: T0 - HOUR,
        questions: [],
        answers: [],
      },
    }),
    'reconcile-the-supplier-invoices-imported-twice': base('Some supplier invoices are booked twice.', ['An invoice imported again is ignored'], {
      ...taken('reconcile-the-supplier-invoices-imported-twice', 3.2),
      // Checkpoint 2 sits after the step that did not converge.
      flow: flow({ id: 'review', state: 'done', verdict: 'REVISE', round: 3 }, 'go').flatMap((l): CohorteFlowLine[] =>
        l.id === 'review' ? [l, { id: 'checkpoint2', state: 'waiting' }] : [l],
      ),
      current: 'checkpoint2',
      ask: { kind: 'checkpoint', checkpoint: 2, line: 'checkpoint2', reason: 'The review does not converge: the same finding comes back', since: T0 - 90 * MINUTE, questions: [], answers: ['correct', 'continue'] },
    }),
    'audit-export': base('The auditors want the log as a file.', ['The log downloads as CSV'], {
      ...taken('audit-export', 0.9),
      flow: flow({ id: 'build', state: 'waiting', costUsd: 0.4 }, 'go'),
      current: 'build',
      ask: { kind: 'permission', line: 'build', reason: AUDIT_COMMAND, since: T0 - 4 * MINUTE, questions: [], answers: [] },
    }),
    'csv-export': base('The accountant wants the ledger in a spreadsheet.', ['One CSV per month'], {
      flow: flow({ id: 'ticket', state: 'waiting' }),
      current: 'ticket',
      ask: { kind: 'validate', line: 'ticket', questions: [], answers: [] },
    }),
    'export-timezones': leadTicket('A patient abroad reads the clinic’s hours as their own.', {
      questions: [
        {
          header: 'Time zone',
          question: 'Which zone should the reminder show?',
          multiSelect: false,
          options: [{ label: 'The clinic’s', description: 'As the agenda does today' }, { label: 'The patient’s', description: 'Read from their profile' }],
        },
        { question: 'Which channels need it?', multiSelect: true, options: [{ label: 'Email' }, { label: 'SMS' }] },
      ],
    }),
    'audit-retention': leadTicket('Audit entries are deleted after a month.', {
      message: 'I can keep the entries for a year in the same table, or move them to an archive.\n\nWhich do you prefer?',
    }),
    'sync-calendar': leadTicket('Practitioners copy their appointments by hand.'),
    'virtual-roster': base('The roster slows down past a hundred sessions.', ['Only visible rows are mounted'], {
      ...taken('virtual-roster', 2.1),
      dependsOn: ['retry-webhooks'],
      flow: flow({ id: 'review', state: 'running', model: 'sonnet', round: 1, startedAt: T0 - 6 * MINUTE, costUsd: 0.2 }, 'go, keep it small'),
      current: 'review',
    }),
    'manual-entry-audit': base('Manual entries leave no trace.', ['Each manual entry is logged with its author'], {
      ...taken('manual-entry-audit', 3.4),
      flow: flow({ id: 'merge', state: 'waiting' }, 'yes'),
      current: 'merge',
      pr: { number: 214, state: 'OPEN', checks: 'red' },
    }),
    'dark-invoices': base('Invoices stay white in the dark theme.', [], {
      need: undefined,
      dependsOn: ['virtual-roster'],
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
      current: 'plan',
      // A number written on the ticket, of which Cohorte has no record.
      pr: { number: 207 },
    }),
    'bulk-edit': base('A moved clinic day is edited one appointment at a time.', ['Selected appointments move together'], {
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'unknown' })),
    }),
    'reminder-choice': base('Some patients never read their e-mail.', ['Each patient has a preferred channel'], {
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
    }),
    'reminder-email': base('Patients forget the appointment.', ['An e-mail goes out the day before'], {
      dependsOn: ['reminder-choice'],
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
    }),
    'print-the-agenda-of-the-day': base('The front desk wants the day on paper.', ['The day prints on one page'], {
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
    }),
    'multi-currency': base('Some customers pay in another currency.', ['An account holds one currency'], {
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'done' : 'todo' })),
    }),
    'inline-pdf': base('Invoices are downloaded before they can be read.', ['An invoice opens in the page'], {
      flow: STEPS.map((id): CohorteFlowLine => ({ id, state: id === 'ticket' ? 'failed' : 'todo' })),
    }),
    'drop-importer': base('The old importer is no longer used.', ['The importer and its command are gone'], {
      ...taken('drop-importer', 2.8),
      flow: flow().map((l): CohorteFlowLine => (l.id === 'verify' ? { id: 'verify', state: 'unknown' } : l)),
      pr: { number: 198, state: 'MERGED' },
    }),
  };
}

/** What the core would offer on this ticket (FR-1), for the two the demo can act on. */
function offered(row: CohorteTicketRow, acted: Acted | undefined): Pick<CohorteTicketDetail, 'actions' | 'pending'> {
  if (row.lane === 'backlog' && row.state === 'backlog') return { actions: ['take'] };
  if (row.id !== 'virtual-roster' || row.lane !== 'running') return { actions: [] };
  return acted === 'pausing' ? { actions: ['resume', 'stop'], pending: 'pause' } : { actions: ['pause', 'stop'] };
}

/** The flow an action leaves behind. */
function actedTicket(ticket: Ticket, acted: Acted | undefined): Ticket {
  if (acted === 'taken') {
    return { ...ticket, flow: flow({ id: 'plan', state: 'running', model: 'opus', startedAt: T0 - MINUTE }), current: 'plan' };
  }
  if (acted === 'stopped') {
    const held = (l: CohorteFlowLine): CohorteFlowLine[] =>
      l.id === 'review' ? [{ ...l, state: 'done' }, { id: 'checkpoint2', state: 'waiting' }] : [l];
    return {
      ...ticket,
      flow: ticket.flow.flatMap(held),
      current: 'checkpoint2',
      ask: { kind: 'checkpoint', checkpoint: 2, line: 'checkpoint2', reason: 'Stopped from the view', since: T0, questions: [], answers: ['correct', 'continue'] },
    };
  }
  if (acted === 'answered') {
    const flowed = ticket.flow.map((l): CohorteFlowLine => (l.state === 'waiting' ? { ...l, state: 'running', startedAt: T0 } : l));
    return { ...ticket, flow: flowed, ask: undefined };
  }
  return ticket;
}

/** One detail per ticket of the list; newer-cohorte cannot be read. */
export function cohorteDetail(projectId: string, id: string, state: CohorteDemoState = cohorteDemoState()): CohorteTicketResponse {
  const row = cohorteSnapshot(state).tickets.find((t) => t.projectId === projectId && t.id === id);
  if (!row) return { ok: false, error: { code: 'INVALID_INPUT', message: 'No such ticket.' } };
  const written = state.written.some((t) => t.id === id);
  const ticket = written
    ? base(row.title, [], { flow: flow({ id: 'ticket', state: 'waiting' }), current: 'ticket', ask: { kind: 'validate', line: 'ticket', questions: [], answers: [] } })
    : tickets()[id];
  if (!ticket) return { ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'Cohorte answered with another schema.' } };
  const acted = state.tickets[id];
  const decisions = acted === 'answered' ? [] : (written ? (['validate', 'reject'] satisfies CohorteDecision[]) : (DECISIONS[id] ?? []));
  return {
    ok: true,
    data: { id, projectId, title: row.title, titleParts: row.titleParts, state: row.state, key: row.key, decisions, ...actedTicket(ticket, acted), ...offered(row, acted) },
  };
}

/** The demo's lead that says no, so a refusal can be seen. */
const REFUSES = 'sync-calendar';

/** The four answers, without Cohorte: only what the ask offers moves the ticket. */
export function cohorteAnswer(state: CohorteDemoState, { projectId, id, answer }: CohorteAnswerRequest): CohorteAnswerResponse {
  const detail = cohorteDetail(projectId, id, state);
  if (!detail.ok || !detail.data.ask?.answers.includes(answer)) {
    return { ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: 'The ticket has moved on. Nothing was done.' } };
  }
  if (id === REFUSES) return { ok: false, error: { code: 'COHORTE_REFUSED', message: 'Only a person at a terminal can answer this lead.' } };
  state.tickets[id] = 'answered';
  state.revision += 1;
  return { ok: true, data: null };
}

/** The demo's question that someone else has answered by the time it is sent. */
const ANSWERED_ELSEWHERE = 'seat-map';

/** A stage's request, without Cohorte: only an answerable one on screen moves the ticket. */
export function cohorteAnswerQuestion(
  state: CohorteDemoState,
  { projectId, id, request }: CohorteAnswerQuestionRequest,
): CohorteAnswerQuestionResponse {
  const detail = cohorteDetail(projectId, id, state);
  const shown = detail.ok ? detail.data.ask?.request : undefined;
  const gone: CohorteAnswerQuestionResponse = { ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: GONE_MESSAGE } };
  if (!shown?.answerable || shown.id !== request) return gone;
  state.tickets[id] = 'answered';
  state.revision += 1;
  return id === ANSWERED_ELSEWHERE ? gone : { ok: true, data: null };
}

/** *Repair*, without Cohorte: only red checks that say they can be repaired, for the same pull request. */
export function cohorteRepair(state: CohorteDemoState, { id, pr }: CohorteRepairRequest): CohorteRepairResponse {
  const red = decideOf(id, state.tickets[id] === 'repairing').red;
  if (red?.repair !== 'start' || red.pr !== pr) {
    return { ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: 'The ticket has moved on. Nothing was done.' } };
  }
  state.tickets[id] = 'repairing';
  state.revision += 1;
  return { ok: true, data: null };
}

const AFTER: Record<CohorteAction, Acted> = { take: 'taken', pause: 'pausing', resume: 'held', stop: 'stopped' };

/** The four actions, without Cohorte: only what the ticket offers moves it. */
export function cohorteAct(state: CohorteDemoState, { projectId, id, action }: CohorteActRequest): CohorteActResponse {
  const detail = cohorteDetail(projectId, id, state);
  if (!detail.ok || !detail.data.actions.includes(action)) {
    return { ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: 'The ticket has moved on. Nothing was done.' } };
  }
  state.tickets[id] = AFTER[action];
  state.revision += 1;
  return { ok: true, data: null };
}
