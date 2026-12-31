// Demo conversations with the product owner: one per state, and a new one that asks, takes a reply
// and files a ticket. Imported only with cohorte-fixtures.ts, so it leaves a normal build.

import type {
  CohorteDropTalkRequest,
  CohorteDropTalkResponse,
  CohorteLeadQuestion,
  CohorteReplyTalkRequest,
  CohorteReplyTalkResponse,
  CohorteStartTalkRequest,
  CohorteStartTalkResponse,
  CohorteTalk,
} from '../../contract/cohorte-tickets';
import type { CohorteDemoState } from './cohorte-fixtures';
import { PROJECT_ORBIT, T0 } from './fixtures';

const MINUTE = 60_000;

/** The demo's conversation that says no, so a refusal can be seen. */
const REFUSES = 'talk-waits';

const questions = (): CohorteLeadQuestion[] => [
  {
    header: 'Who',
    question: 'Who should see the agenda? It shows **names** and the `reason` of a visit.',
    multiSelect: false,
    options: [{ label: 'The front desk', description: 'Every practitioner at once' }, { label: 'Each practitioner' }],
  },
  { question: 'Which details belong on it?', multiSelect: true, options: [{ label: 'Phone number' }, { label: 'Reason for the visit' }] },
];

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
export function demoTalks(): CohorteTalk[] {
  const talk = (runId: string, state: CohorteTalk['state'], minutes: number, need: string, over: Partial<CohorteTalk> = {}): CohorteTalk => ({
    runId,
    projectId: PROJECT_ORBIT,
    title: need.split('\n')[0],
    need,
    state,
    lane: state === 'writing' ? 'running' : 'needsYou',
    at: T0 - (minutes + 2) * MINUTE,
    since: T0 - minutes * MINUTE,
    questions: [],
    tickets: [],
    ...over,
  });
  return [
    talk('talk-writing', 'writing', 1, 'Let patients cancel from the reminder'),
    talk('talk-asks', 'asks', 6, 'Print the agenda of the day', { questions: questions() }),
    talk('talk-waits', 'waits', 25, 'The invoice total is sometimes off by a cent', {
      message: 'I looked at how totals are computed.\n\nDoes it happen on refunds only, or on invoices too?',
    }),
    talk('talk-failed', 'failed', 90, 'Warn when two appointments overlap', { error: 'The model did not answer in time.' }),
    talk('talk-lost', 'lost', 180, 'Search patients by phone number'),
    // Its ticket is not in the list, so it keeps a row of its own.
    talk('talk-filed', 'filed', 300, 'Remember the last practitioner chosen', { lane: 'unknown', tickets: ['not-in-the-list'] }),
  ];
}

const moved = (): CohorteStartTalkResponse & { ok: false } => ({
  ok: false,
  error: { code: 'INVALID_INPUT', message: 'No such conversation.' },
});

const change = (state: CohorteDemoState, runId: string, next: (talk: CohorteTalk) => CohorteTalk) => {
  state.talks = state.talks.map((t) => (t.runId === runId ? next(t) : t));
  state.revision += 1;
};

export function cohorteDemoStart(state: CohorteDemoState, { projectId, need }: CohorteStartTalkRequest): CohorteStartTalkResponse {
  const runId = `talk-${state.revision + 1}`;
  const title = need.split('\n').find((line) => line.trim()) ?? runId;
  state.talks = [
    { runId, projectId, title: title.trim(), need, state: 'writing', lane: 'running', at: T0, since: T0, questions: [], tickets: [] },
    ...state.talks,
  ];
  state.revision += 1;
  return { ok: true, data: { runId } };
}

export function cohorteDemoReply(state: CohorteDemoState, { runId }: CohorteReplyTalkRequest): CohorteReplyTalkResponse {
  if (!state.talks.some((t) => t.runId === runId)) return moved();
  if (runId === REFUSES) return { ok: false, error: { code: 'COHORTE_REFUSED', message: 'This conversation is waiting at a terminal.' } };
  state.replied.push(runId);
  change(state, runId, (t) => ({ ...t, state: 'writing', lane: 'running', since: T0, questions: [], message: undefined, error: undefined }));
  return { ok: true, data: null };
}

export function cohorteDemoDrop(state: CohorteDemoState, { runId }: CohorteDropTalkRequest): CohorteDropTalkResponse {
  if (!state.talks.some((t) => t.runId === runId)) return moved();
  state.talks = state.talks.filter((t) => t.runId !== runId);
  state.revision += 1;
  return { ok: true, data: null };
}

/** What the product owner does next: asks, or, once answered, writes the ticket. */
export function cohorteDemoAdvance(state: CohorteDemoState, runId: string): void {
  const talk = state.talks.find((t) => t.runId === runId);
  if (talk?.state !== 'writing') return;
  if (!state.replied.includes(runId)) {
    change(state, runId, (t) => ({ ...t, state: 'asks', lane: 'needsYou', since: T0, questions: questions() }));
    return;
  }
  const id = `${runId}-ticket`;
  state.written.push({ id, projectId: talk.projectId, title: talk.title, lane: 'needsYou', ask: 'validate', state: 'validate' });
  change(state, runId, (t) => ({ ...t, state: 'filed', lane: undefined, since: T0, tickets: [id] }));
}
