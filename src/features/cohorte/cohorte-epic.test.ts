// The words of spec §8 for an epic: its row, its figures and facts, each ticket, and the actions.
import { describe, expect, it, vi } from 'vitest';
import type {
  CohorteEpicDetail,
  CohorteEpicRow,
  CohorteEpicTicket,
  CohorteTicketRow,
} from '../../../contract/cohorte-tickets';
import {
  EPIC_WORDS,
  confirmClick,
  epicActionsBlock,
  epicFacts,
  epicFailureText,
  epicFigures,
  epicHeadFigure,
  epicRowKind,
  epicRowWords,
  epicTicketViews,
  ticketCount,
} from './cohorte-epic';

const run = (over: Partial<NonNullable<CohorteEpicDetail['run']>> = {}): NonNullable<CohorteEpicDetail['run']> => ({
  running: true,
  paused: false,
  total: 6,
  merged: 3,
  active: 1,
  waiting: 1,
  totals: {},
  ...over,
});

const epic = (over: Partial<CohorteEpicDetail> = {}): CohorteEpicDetail => ({
  id: 'agenda-v2',
  projectId: 'p1',
  title: 'Agenda v2',
  state: 'backlog',
  tickets: [],
  left: 5,
  notValidated: 0,
  parallel: 2,
  actions: [],
  progress: { done: 3, total: 6 },
  ...over,
});

const row = (over: Partial<CohorteEpicRow> = {}): CohorteEpicRow => ({
  id: 'agenda-v2',
  projectId: 'p1',
  title: 'Agenda v2',
  lane: 'running',
  state: 'running',
  ...over,
});

describe('the list row', () => {
  it('says epic alone without a run', () => {
    expect(epicRowWords(row())).toBe('epic');
  });

  it('counts the merged tickets and the ones that wait, on the run’s figures', () => {
    const figures = { running: true, total: 6, merged: 3, active: 1, waiting: 1 };
    expect(epicRowWords(row({ run: figures }))).toBe('epic · 3 of 6 merged · 1 waits for you');
    expect(epicRowWords(row({ run: { ...figures, waiting: 2 } }))).toBe('epic · 3 of 6 merged · 2 wait for you');
    expect(epicRowWords(row({ run: { ...figures, waiting: 0 } }))).toBe('epic · 3 of 6 merged');
  });

  it('takes its glyph from its lane', () => {
    expect(epicRowKind(row())).toBe('running');
    expect(epicRowKind(row({ lane: 'backlog' }))).toBe('pending');
    expect(epicRowKind(row({ lane: 'done' }))).toBe('done');
    expect(epicRowKind(row({ lane: 'unknown' }))).toBe('idle');
  });
});

describe('the head', () => {
  it('says how many go at once, and the cost only when published, 0 included', () => {
    expect(epicHeadFigure(epic())).toBe('2 at a time');
    expect(epicHeadFigure(epic({ parallel: 4, run: run() }))).toBe('4 at a time');
    expect(epicHeadFigure(epic({ run: run({ totals: { costUsd: 119.52 } }) }))).toBe('2 at a time · $119.52');
    expect(epicHeadFigure(epic({ run: run({ totals: { costUsd: 0 } }) }))).toBe('2 at a time · $0.00');
  });

  it('counts the tickets', () => {
    expect(ticketCount(1)).toBe('1 ticket');
    expect(ticketCount(6)).toBe('6 tickets');
  });
});

describe('the figures', () => {
  const values = (d: CohorteEpicDetail) => epicFigures(d).map((f) => `${f.label}: ${f.value}`);

  it('draws none without a run', () => {
    expect(epicFigures(epic())).toEqual([]);
  });

  it('draws the run’s own counts, then what Cohorte publishes', () => {
    const totals = { decisions: 108, waitedMs: 145_860_000, durationMs: 472_560_000 };
    expect(values(epic({ run: run({ totals }) }))).toEqual([
      'Merged: 3 of 6',
      'Running: 1',
      'Waits for you: 1',
      'Decisions asked of you: 108',
      'You were waited for: 40h 31m of 131h 16m',
    ]);
  });

  it('leaves out an absent figure and draws a 0', () => {
    expect(values(epic({ run: run() }))).toHaveLength(3);
    expect(values(epic({ run: run({ totals: { decisions: 0, waitedMs: 0 } }) })).slice(3)).toEqual([
      'Decisions asked of you: 0',
      'You were waited for: 0s',
    ]);
    // The duration alone says nothing about the wait.
    expect(values(epic({ run: run({ totals: { durationMs: 60_000 } }) }))).toHaveLength(3);
  });

  it('drops the seconds of the wait from one minute on (frame 93)', () => {
    const waited = (waitedMs: number, durationMs: number) => values(epic({ run: run({ totals: { waitedMs, durationMs } }) }))[3];
    expect(waited(2_280_000, 11_400_000)).toBe('You were waited for: 38m of 3h 10m');
    expect(waited(252_000, 665_000)).toBe('You were waited for: 4m of 11m');
    expect(waited(42_000, 60_000)).toBe('You were waited for: 42s of 1m');
  });

  it('colours only a running or waiting count above 0', () => {
    expect(epicFigures(epic({ run: run() })).map((f) => f.tone)).toEqual([undefined, 'running', 'attention']);
    expect(epicFigures(epic({ run: run({ active: 0, waiting: 0 }) })).map((f) => f.tone)).toEqual([undefined, undefined, undefined]);
  });
});

describe('the side facts', () => {
  const now = new Date(2026, 11, 26, 15, 0).getTime();
  const at = new Date(2026, 11, 26, 10, 2).getTime();

  it('draws none without a run', () => {
    expect(epicFacts(epic(), now)).toEqual([]);
  });

  it('draws each published fact, a 0 included, and leaves the others out', () => {
    const totals = { permissions: 0, reviewRounds: 7, costUsd: 14.2 };
    expect(epicFacts(epic({ run: run({ startedAt: at, totals }) }), now)).toEqual([
      { label: 'Started', value: 'today 10:02' },
      { label: 'Permissions asked', value: '0' },
      { label: 'Review rounds', value: '7' },
      { label: 'Cost', value: '$14.20' },
    ]);
    expect(epicFacts(epic({ run: run() }), now)).toEqual([]);
    expect(epicFacts(epic({ run: run({ totals: { reviewRounds: 0 } }) }), now)).toEqual([{ label: 'Review rounds', value: '0' }]);
  });
});

const member = (id: string, over: Partial<CohorteEpicTicket> = {}): CohorteEpicTicket => ({
  id,
  title: `Epic title ${id}`,
  state: 'backlog',
  dependsOn: [],
  inRun: true,
  ...over,
});
const listed = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `Listed ${id}`,
  lane: 'backlog',
  state: 'backlog',
  ...over,
});
const views = (tickets: CohorteEpicTicket[], rows: CohorteTicketRow[]) => epicTicketViews(epic({ tickets }), rows);
const right = (ticket: CohorteTicketRow | null, over: Partial<CohorteEpicTicket> = {}) => {
  const [v] = views([member('a', over)], ticket ? [ticket] : []);
  return [v.right, v.tone];
};

describe('a ticket of the epic', () => {
  it.each([
    ['done with a PR', listed('a', { lane: 'done', state: 'done', pr: 204 }), 'merged · PR #204', 'neutral'],
    ['done', listed('a', { lane: 'done', state: 'done' }), 'done', 'neutral'],
    ['rejected', listed('a', { lane: 'done', state: 'rejected' }), 'rejected', 'neutral'],
    ['abandoned', listed('a', { lane: 'done', state: 'abandoned', pr: 3 }), 'abandoned', 'neutral'],
    ['running', listed('a', { lane: 'running', state: 'review' }), 'review', 'running'],
    ['needs you', listed('a', { lane: 'needsYou', ask: 'checkpoint', checkpoint: 1 }), 'Checkpoint 1 · the plan is ready', 'attention'],
    ['failed', listed('a', { lane: 'needsYou', ask: 'failed' }), 'Failed', 'danger'],
    ['lost', listed('a', { lane: 'needsYou', ask: 'lost' }), 'Lost · nobody is driving it', 'danger'],
    ['ready to merge', listed('a', { lane: 'readyToMerge', state: 'pr', pr: 212 }), 'PR #212 · ready to merge', 'success'],
    ['backlog', listed('a'), 'to do', 'neutral'],
    ['unknown', listed('a', { lane: 'unknown', state: 'rehearsing' }), 'rehearsing', 'neutral'],
  ])('says %s', (_case, ticket, text, tone) => {
    expect(right(ticket)).toEqual([text, tone]);
  });

  it('says Cohorte’s word for one the snapshot does not list, which cannot be chosen', () => {
    const [v] = views([member('a', { state: 'verify' })], []);
    expect(v).toMatchObject({ right: 'verify', title: 'Epic title a', kind: 'idle', listed: false, tint: null });
  });

  it('draws the green check on a done ticket, listed or not, with or without a PR', () => {
    const kind = (rows: CohorteTicketRow[], state = 'backlog') => views([member('a', { state })], rows)[0].kind;
    expect(kind([listed('a', { lane: 'done', state: 'done', pr: 204 })])).toBe('done');
    expect(kind([listed('a', { lane: 'done', state: 'done' })])).toBe('done');
    expect(kind([], 'done')).toBe('done');
  });

  it('draws the snapshot’s row: its title and glyph', () => {
    const [v] = views([member('a')], [listed('a', { lane: 'needsYou', ask: 'question' })]);
    expect(v).toMatchObject({ title: 'Listed a', kind: 'question', listed: true, tint: 'attention' });
  });

  it('tints only a ticket that needs you', () => {
    expect(views([member('a')], [listed('a', { lane: 'needsYou', ask: 'lost' })])[0].tint).toBe('danger');
    expect(views([member('a')], [listed('a', { lane: 'running' })])[0].tint).toBeNull();
  });

  it('waits for the first dependency that is not over', () => {
    const tickets = [member('a', { dependsOn: [] }), member('b'), member('c', { dependsOn: ['a', 'b'] })];
    const done = listed('a', { lane: 'done', state: 'done' });
    expect(views(tickets, [done, listed('b', { lane: 'running' }), listed('c')])[2].right).toBe('waits for b');
    expect(views(tickets, [done, listed('b', { lane: 'done' }), listed('c')])[2].right).toBe('to do');
    // An unlisted dependency is read on the epic's own word.
    expect(views([member('a', { state: 'done' }), member('c', { dependsOn: ['a'] })], [listed('c')])[1].right).toBe('to do');
  });

  it.each(['building', 'framing'])('says a %s ticket Cohorte never took is in progress in the tracker', (state) => {
    const ticket = listed('b', { state });
    const alone = views([member('b')], [ticket])[0];
    expect([alone.right, alone.tone, alone.muted, alone.kind]).toEqual(['in progress in the tracker', 'neutral', true, 'pending']);
    // A blocker does not take its place.
    const blocked = views([member('a'), member('b', { dependsOn: ['a'] })], [listed('a'), ticket])[1];
    expect(blocked.right).toBe('in progress in the tracker');
  });

  it('numbers the tickets of the run, and marks the others', () => {
    const v = views([member('a'), member('b', { inRun: false }), member('c', { dependsOn: ['a'], error: 'gate red' })], []);
    expect(v.map((t) => t.position)).toEqual([1, null, 2]);
    expect(v.map((t) => t.outside)).toEqual([false, true, false]);
    expect(v[2]).toMatchObject({ after: ['after a'], error: 'gate red' });
  });

  it('names every ticket by its key, else its id, in after and waits for too', () => {
    const tickets = [member('a', { key: 'AGD-1' }), member('b'), member('c', { dependsOn: ['a', 'b'] })];
    const v = views(tickets, [listed('a', { lane: 'running' }), listed('b'), listed('c')]);
    expect(v.map((t) => t.name)).toEqual(['AGD-1', 'b', 'c']);
    expect(v[2]).toMatchObject({ after: ['after AGD-1', 'after b'], right: 'waits for AGD-1' });
    // A key only the list knows.
    expect(views([member('a')], [listed('a', { key: 'AGD-9' })])[0].name).toBe('AGD-9');
  });

  it('follows the row’s waitsFor in a grouped project', () => {
    const d = epic({ tickets: [member('a', { key: 'AGD-1' }), member('c', { dependsOn: ['a'] })] });
    const at = (waitsFor?: string[]) => epicTicketViews(d, [listed('a', { lane: 'running' }), listed('c', { waitsFor })], true)[1].right;
    expect(at(['a', 'zz'])).toBe('waits for AGD-1, zz');
    expect(at()).toBe('to do');
  });

  it('takes the row of its own project only', () => {
    const [v] = views([member('a')], [listed('a', { projectId: 'p2', lane: 'running' })]);
    expect(v.listed).toBe(false);
  });
});

describe('the actions', () => {
  const block = (over: Partial<CohorteEpicDetail>, confirming: 'start' | 'stop' | null = null) => epicActionsBlock(epic(over), confirming);
  const runs = run();
  const paused = run({ paused: true });
  const stopped = run({ running: false, paused: true });
  const gone = run({ running: false });

  it.each([
    ['never started', { actions: ['start'] as const }, ['start'], ['Cohorte takes the tickets in order, 2 at a time.']],
    ['running', { run: runs, actions: ['pause', 'stop'] as const }, ['pause', 'stop'], [EPIC_WORDS.running]],
    ['paused', { run: paused, actions: ['resume', 'stop'] as const }, ['resume', 'stop'], [EPIC_WORDS.paused]],
    ['paused, older', { run: paused, actions: ['stop'] as const, hold: 'resumeNeeds112' as const }, ['stop'], [EPIC_WORDS.paused, EPIC_WORDS.resumeNeeds112]],
    ['stopped', { run: stopped, actions: ['resume'] as const }, ['resume'], [EPIC_WORDS.stopped]],
    ['stopped, older', { run: stopped, actions: ['start'] as const, hold: 'resumeNeeds112' as const }, ['start'], [EPIC_WORDS.stopped, EPIC_WORDS.resumeNeeds112]],
    ['gone by itself', { run: gone, actions: ['start', 'resume'] as const }, ['start', 'resume'], [EPIC_WORDS.ended]],
    ['nothing left', { hold: 'nothingLeft' as const }, [], ['Nothing left to run.']],
    ['not validated', { run: gone, hold: 'notValidated' as const }, [], ['Its tickets wait for your validation first.']],
    ['no control', { run: runs, hold: 'noControl' as const }, [], ['This version of Cohorte cannot hold its run. Update Cohorte.']],
  ])('%s', (_case, over, buttons, lines) => {
    expect(block(over as unknown as Partial<CohorteEpicDetail>)).toEqual({ kind: 'buttons', buttons, lines });
  });

  it('asks before a start, with what is left and what is not validated', () => {
    const over = { actions: ['start' as const], left: 5 };
    expect(block(over, 'start')).toEqual({
      kind: 'confirm',
      action: 'start',
      text: 'Start this epic? 5 tickets left, 2 at a time. Plans, ships and merges wait for you.',
    });
    expect(block({ ...over, notValidated: 2 }, 'start')).toMatchObject({
      text: 'Start this epic? 5 tickets left, 2 at a time. Plans, ships and merges wait for you. 2 are not validated: Cohorte will not start them.',
    });
    expect(block({ ...over, left: 1, notValidated: 1 }, 'start')).toMatchObject({
      text: 'Start this epic? 1 ticket left, 2 at a time. Plans, ships and merges wait for you. 1 is not validated: Cohorte will not start it.',
    });
  });

  it('asks before a stop, and never says nothing is lost', () => {
    expect(block({ run: runs, actions: ['pause', 'stop'] }, 'stop')).toEqual({
      kind: 'confirm',
      action: 'stop',
      text: 'Stop now? The work of the stages in flight is lost.',
    });
  });

  it('sends on one click or a key, never on the second click of a double-click (FR-7)', () => {
    const send = vi.fn();
    const onClick = confirmClick(send);
    onClick({ detail: 2 });
    onClick({ detail: 3 });
    expect(send).not.toHaveBeenCalled();
    onClick({ detail: 1 });
    // Enter and Space report no click count.
    onClick({ detail: 0 });
    expect(send).toHaveBeenCalledTimes(2);
  });

  it('drops a confirmation whose action is no longer offered', () => {
    expect(block({ actions: [], hold: 'nothingLeft' }, 'start')).toMatchObject({ kind: 'buttons' });
  });

  it('shows Cohorte’s words after its refusal, and any other message as is', () => {
    expect(epicFailureText({ code: 'COHORTE_REFUSED', message: 'no' })).toBe('Cohorte refused: no');
    expect(epicFailureText({ code: 'COHORTE_ACTION_FAILED', message: 'Cohorte did not start. Nothing was done.' })).toBe(
      'Cohorte did not start. Nothing was done.',
    );
  });
});
