// Demo Cohorte epics: in the grouped project one running with a ticket that waits, one never started
// and one with nothing left in the backlog; in the older project one never started. Imported only by
// the demo fleet, so it is dropped from a normal build with the rest of it.

import type {
  CohorteEpicAction,
  CohorteEpicActRequest,
  CohorteEpicActResponse,
  CohorteEpicDetail,
  CohorteEpicRequest,
  CohorteEpicResponse,
  CohorteEpicRow,
  CohorteEpicTicket,
} from '../../contract/cohorte-tickets';
import { PROJECT_LEDGER, PROJECT_ORBIT, T0 } from './fixtures';

/** Where the demo's actions have left an epic's run. */
export type EpicRun = 'running' | 'paused' | 'stopped';

/** The part of the demo's Cohorte state the epics move. */
export interface EpicDemoState {
  revision: number;
  epics: Record<string, EpicRun>;
}

const member = (id: string, key: string, title: string, state: string, dependsOn: string[] = []): CohorteEpicTicket => ({
  id,
  key,
  title,
  state,
  dependsOn,
  inRun: true,
});

interface Epic {
  projectId: string;
  id: string;
  key: string;
  title: string;
  goal?: string;
  value?: string;
  requester?: string;
  priority?: string;
  createdAt?: number;
  initial?: EpicRun;
  notValidated: number;
  tickets: CohorteEpicTicket[];
}

const DAY = 24 * 3_600_000;

const EPICS: Epic[] = [
  {
    projectId: PROJECT_ORBIT,
    id: 'agenda-v2',
    key: 'ORB-400',
    title: 'Agenda v2',
    goal: 'The agenda the practitioners asked for:\n\n- a **week** at a glance\n- no double bookings\n- reminders that cut the no-shows, sent at `18:00`',
    value: 'The front desk stops keeping a second agenda on paper.',
    requester: 'Claire · front desk',
    priority: 'high',
    createdAt: T0 - 9 * DAY,
    initial: 'running',
    notValidated: 0,
    tickets: [
      member('agenda-scroll', 'ORB-405', 'Month view keeps its scroll position', 'done'),
      member('virtual-roster', 'ORB-415', 'Move the roster to virtual rows', 'review', ['agenda-scroll']),
      { ...member('freeze-contract', 'ORB-418', 'Freeze the session contract', 'cp1', ['agenda-scroll']), titleParts: [{ text: 'Freeze the ' }, { text: 'session', code: true }, { text: ' ' }, { text: 'contract', strong: true }] },
      member('dark-invoices', 'ORB-430', 'Dark mode for the invoices', 'backlog', ['virtual-roster']),
    ],
  },
  {
    projectId: PROJECT_ORBIT,
    id: 'patient-reminders',
    key: 'ORB-460',
    title: 'Patient reminders',
    goal: 'Each patient is reminded the way they chose, the day before.',
    value: 'Fewer missed appointments.',
    requester: 'Dr. Martin',
    priority: 'medium',
    createdAt: T0 - 2 * DAY,
    notValidated: 0,
    tickets: [
      member('reminder-choice', 'ORB-461', 'Choose how each patient is reminded', 'backlog'),
      member('reminder-email', 'ORB-462', 'Send the reminder by e-mail', 'backlog', ['reminder-choice']),
    ],
  },
  {
    projectId: PROJECT_ORBIT,
    id: 'audit-trail',
    key: 'ORB-470',
    title: 'Audit trail for the clinic',
    notValidated: 0,
    tickets: [
      member('audit-export', 'ORB-425', 'Export the audit log', 'autopilot'),
      member('audit-retention', 'ORB-426', 'Keep audit entries for a year', 'framing'),
    ],
  },
  {
    projectId: PROJECT_LEDGER,
    id: 'month-close',
    key: 'LED-80',
    title: 'Close the month in one pass',
    goal: 'The accountant closes a month without a spreadsheet of their own.',
    notValidated: 2,
    tickets: [
      member('manual-entry-audit', 'LED-90', 'Audit log for manual entries', 'pr'),
      member('csv-export', 'LED-91', 'Export the ledger as CSV', 'validate', ['manual-entry-audit']),
      member('multi-currency', 'LED-95', 'Accounts in several currencies', 'discussion', ['csv-export']),
    ],
  },
];

/** Its Cohorte says each ticket's epic (1.18); the ledger's is older. */
const grouped = (epic: Epic) => epic.projectId === PROJECT_ORBIT;

const runOf = (epic: Epic, state: EpicDemoState): EpicRun | undefined => state.epics[epic.id] ?? epic.initial;

const count = (epic: Epic, word: string) => epic.tickets.filter((t) => t.state === word).length;

/** The demo's run figures, the same on the row and on the page. */
function figures(epic: Epic) {
  return { total: epic.tickets.length, merged: count(epic, 'done'), active: count(epic, 'review'), waiting: count(epic, 'cp1') };
}

const progress = (epic: Epic) => ({ done: count(epic, 'done'), total: epic.tickets.length });

export function cohorteEpicRows(state: EpicDemoState): CohorteEpicRow[] {
  return EPICS.map((epic): CohorteEpicRow => {
    const run = runOf(epic, state);
    const running = run === 'running' || run === 'paused';
    return {
      id: epic.id,
      projectId: epic.projectId,
      title: epic.title,
      key: epic.key,
      lane: running && !grouped(epic) ? 'running' : 'backlog',
      state: running ? 'running' : 'backlog',
      ...(run ? { run: { running, ...figures(epic) } } : {}),
      ...(grouped(epic) ? { progress: progress(epic) } : {}),
    };
  }).sort((a, b) => Number(a.lane !== 'running') - Number(b.lane !== 'running'));
}

/** What a core with Cohorte 1.12 offers on each state of a run. */
const OFFERED: Record<EpicRun | 'none', CohorteEpicAction[]> = {
  none: ['start'],
  running: ['pause', 'stop'],
  paused: ['resume', 'stop'],
  stopped: ['resume'],
};

export function cohorteEpic(state: EpicDemoState, { projectId, id }: CohorteEpicRequest): CohorteEpicResponse {
  const epic = EPICS.find((e) => e.projectId === projectId && e.id === id);
  if (!epic) return { ok: false, error: { code: 'INVALID_INPUT', message: 'No such epic.' } };
  const run = runOf(epic, state);
  const { goal, value, requester, priority, createdAt } = epic;
  const detail: CohorteEpicDetail = {
    id,
    projectId,
    title: epic.title,
    state: run && run !== 'stopped' ? 'running' : 'backlog',
    key: epic.key,
    goal,
    value,
    requester,
    priority,
    createdAt,
    progress: progress(epic),
    tickets: epic.tickets,
    left: epic.tickets.filter((t) => t.state !== 'done').length,
    notValidated: epic.notValidated,
    parallel: 2,
    actions: OFFERED[run ?? 'none'],
    ...(run
      ? {
          run: {
            running: run !== 'stopped',
            paused: run !== 'running',
            startedAt: T0 - 3 * 3_600_000,
            totals: { decisions: 9, permissions: 0, reviewRounds: 7, costUsd: 14.2, durationMs: 11_400_000, waitedMs: 2_280_000 },
            ...figures(epic),
          },
        }
      : {}),
  };
  return { ok: true, data: detail };
}

const AFTER: Record<CohorteEpicAction, EpicRun> = { start: 'running', pause: 'paused', resume: 'running', stop: 'stopped' };

/** The four actions, without Cohorte: only what the epic offers moves it. */
export function cohorteEpicAct(state: EpicDemoState, { projectId, id, action }: CohorteEpicActRequest): CohorteEpicActResponse {
  const read = cohorteEpic(state, { projectId, id });
  if (!read.ok || !read.data.actions.includes(action)) {
    return { ok: false, error: { code: 'COHORTE_ACTION_FAILED', message: 'The epic has moved on. Nothing was done.' } };
  }
  state.epics[id] = AFTER[action];
  state.revision += 1;
  return { ok: true, data: null };
}
