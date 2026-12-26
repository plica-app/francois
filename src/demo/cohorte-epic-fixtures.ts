// Demo Cohorte epics: one running with a ticket that waits, one never started. Imported only by the
// demo fleet, so it is dropped from a normal build with the rest of it.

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

const member = (id: string, title: string, state: string, dependsOn: string[] = []): CohorteEpicTicket => ({
  id,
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
  goal: string;
  initial?: EpicRun;
  notValidated: number;
  tickets: CohorteEpicTicket[];
}

const EPICS: Epic[] = [
  {
    projectId: PROJECT_ORBIT,
    id: 'agenda-v2',
    key: 'ORB-400',
    title: 'Agenda v2',
    goal: 'The agenda the practitioners asked for: a week at a glance, no double bookings, and reminders that cut the no-shows.',
    initial: 'running',
    notValidated: 0,
    tickets: [
      member('agenda-scroll', 'Month view keeps its scroll position', 'done'),
      member('virtual-roster', 'Move the roster to virtual rows', 'review', ['agenda-scroll']),
      member('freeze-contract', 'Freeze the session contract', 'cp1', ['agenda-scroll']),
      member('dark-invoices', 'Dark mode for the invoices', 'backlog', ['virtual-roster']),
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
      member('manual-entry-audit', 'Audit log for manual entries', 'pr'),
      member('csv-export', 'Export the ledger as CSV', 'validate', ['manual-entry-audit']),
      member('multi-currency', 'Accounts in several currencies', 'discussion', ['csv-export']),
    ],
  },
];

const runOf = (epic: Epic, state: EpicDemoState): EpicRun | undefined => state.epics[epic.id] ?? epic.initial;

/** The demo's run figures, the same on the row and on the page. */
function figures(epic: Epic) {
  const count = (word: string) => epic.tickets.filter((t) => t.state === word).length;
  return { total: epic.tickets.length, merged: count('done'), active: count('review'), waiting: count('cp1') };
}

export function cohorteEpicRows(state: EpicDemoState): CohorteEpicRow[] {
  return EPICS.map((epic): CohorteEpicRow => {
    const run = runOf(epic, state);
    const running = run === 'running' || run === 'paused';
    return {
      id: epic.id,
      projectId: epic.projectId,
      title: epic.title,
      key: epic.key,
      lane: running ? 'running' : 'backlog',
      state: running ? 'running' : 'backlog',
      ...(run ? { run: { running, ...figures(epic) } } : {}),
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
  const detail: CohorteEpicDetail = {
    id,
    projectId,
    title: epic.title,
    state: run && run !== 'stopped' ? 'running' : 'backlog',
    key: epic.key,
    goal: epic.goal,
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
