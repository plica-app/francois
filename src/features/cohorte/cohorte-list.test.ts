import { describe, expect, it } from 'vitest';
import type { CohorteSnapshot, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import {
  askLabel,
  askTooltip,
  badgeLabel,
  badgeTitle,
  cohorteList,
  headerScope,
  inTracker,
  rowDetail,
  rowFigure,
  toggleLane,
  waitingLabel,
  DEFAULT_FOLDED,
} from './cohorte-list';
import { isTalk, rowStateKind, rowTone } from '../../lib/cohorte-rows';

const row = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `Ticket ${id}`,
  lane: 'running',
  state: 'autopilot',
  ...over,
});

const need = (id: string, over: Partial<CohorteTicketRow> = {}) => row(id, { lane: 'needsYou', ask: 'validate', state: 'validate', ...over });

const project = (projectId: string, read: CohorteSnapshot['projects'][number]['read'] = 'ready') => ({ projectId, read, revision: 1, source: 1 });

const snapshot = (tickets: CohorteTicketRow[], projects: CohorteSnapshot['projects'] = [project('p1'), project('p2')]): CohorteSnapshot => ({ planned: true, projects, tickets, talks: [], epics: [] });

describe('epics in the list', () => {
  const epic = (id: string, lane: 'running' | 'backlog' | 'done' | 'unknown') => ({ id, projectId: 'p1', title: id, lane, state: lane });
  const withEpics = { ...snapshot([row('c'), need('a')]), epics: [epic('e1', 'running'), epic('e2', 'backlog')] };

  it('draws them in their lane, apart from the tickets, never in Needs you', () => {
    const list = cohorteList(withEpics, null);
    expect(list.groups.map((g) => [g.lane, g.epics.map((e) => e.id), g.rows.map((r) => (isTalk(r) ? r.runId : r.id))])).toEqual([
      ['needsYou', [], ['a']],
      ['running', ['e1'], ['c']],
      ['backlog', ['e2'], []],
    ]);
  });

  it('draws a conversation beside the epics of its lane', () => {
    const talks: CohorteSnapshot['talks'] = [{ runId: 'r1', projectId: 'p1', title: 'n', need: 'n', state: 'writing', lane: 'running', questions: [], tickets: [] }];
    const list = cohorteList({ ...withEpics, talks }, null);
    const running = list.groups.find((g) => g.lane === 'running');
    expect(running?.epics.map((e) => e.id)).toEqual(['e1']);
    expect(running?.rows.map((r) => (isTalk(r) ? r.runId : r.id))).toEqual(['r1', 'c']);
    expect(list.running).toBe(2);
  });

  it('keeps the header’s counts off the epics', () => {
    const list = cohorteList(withEpics, null);
    expect([list.waiting, list.running]).toEqual([1, 1]);
  });

  it('does not read a project with only epics as empty', () => {
    expect(cohorteList({ ...snapshot([]), epics: [epic('e1', 'done')] }, null).status).toBe('list');
  });
});

const SNAP = snapshot([
  need('a'),
  need('b', { projectId: 'p2', ask: 'failed' }),
  row('c'),
  row('d', { lane: 'readyToMerge', projectId: 'p2' }),
  row('e', { lane: 'backlog' }),
  row('f', { lane: 'done' }),
  row('g', { lane: 'unknown', state: 'teleporting' }),
]);

describe('cohorteList', () => {
  it('draws the lanes in contract order, with the core order kept inside each', () => {
    const shuffled = snapshot([...SNAP.tickets].reverse());
    const list = cohorteList(shuffled, null);
    expect(list.groups.map((g) => g.lane)).toEqual(['needsYou', 'running', 'readyToMerge', 'backlog', 'done', 'unknown']);
    expect(list.groups[0].rows.map((r) => (isTalk(r) ? r.runId : r.id))).toEqual(['b', 'a']);
  });

  it('draws no empty lane', () => {
    expect(cohorteList(snapshot([row('c')]), null).groups.map((g) => g.lane)).toEqual(['running']);
  });

  it('counts exactly the Needs you rows of the projects in view', () => {
    const all = cohorteList(SNAP, null);
    expect(all.waiting).toBe(2);
    expect(all.waiting).toBe(all.groups.find((g) => g.lane === 'needsYou')?.rows.length);
    const one = cohorteList(SNAP, 'p2');
    expect(one.waiting).toBe(1);
    expect(one.groups.flatMap((g) => g.rows.map((r) => (isTalk(r) ? r.runId : r.id)))).toEqual(['b', 'd']);
  });

  it('counts nothing for unknown, running or ready-to-merge tickets', () => {
    const list = cohorteList(snapshot([row('c'), row('d', { lane: 'readyToMerge' }), row('g', { lane: 'unknown' })]), null);
    expect(list.waiting).toBe(0);
  });

  it('is loading before the first read, and while projects in view still load with nothing to show', () => {
    expect(cohorteList(null, null)).toMatchObject({ status: 'loading', waiting: 0, groups: [] });
    expect(cohorteList(snapshot([], [project('p1', 'loading')]), null).status).toBe('loading');
  });

  it('is loading, never "no Cohorte", until the core has worked out which projects use it', () => {
    const unplanned = { ...snapshot([], []), planned: false };
    expect(cohorteList(unplanned, null).status).toBe('loading');
    expect(cohorteList(unplanned, 'p1').status).toBe('loading');
  });

  it('shows the tickets already read while another project still loads', () => {
    const list = cohorteList(snapshot([row('c')], [project('p1'), project('p2', 'loading')]), null);
    expect(list.status).toBe('list');
  });

  it('says when no project in view uses Cohorte, and is empty when a read one holds no ticket', () => {
    expect(cohorteList(snapshot([], []), null).status).toBe('noCohorte');
    expect(cohorteList(SNAP, 'not-cohorte').status).toBe('noCohorte');
    expect(cohorteList(snapshot([]), null).status).toBe('empty');
    expect(cohorteList(snapshot([]), 'p1').status).toBe('empty');
  });

  it('keeps an unreadable project out of the list and the count, beside the healthy one', () => {
    const snap = snapshot(
      [need('a'), need('b', { projectId: 'p2' })],
      [project('p1'), project('p2', 'unavailable')],
    );
    const list = cohorteList(snap, null);
    expect(list.status).toBe('list');
    expect(list.problems.map((p) => p.projectId)).toEqual(['p2']);
    expect(list.waiting).toBe(1);
    expect(list.groups.flatMap((g) => g.rows.map((r) => (isTalk(r) ? r.runId : r.id)))).toEqual(['a']);
  });

  it('shows the problems, not an empty state, when there is nothing to list', () => {
    const newer = { kind: 'newer' as const, schema: 'x/2' };
    const snap = snapshot([], [{ ...project('p1', 'unavailable'), problem: newer }, project('p2')]);
    expect(cohorteList(snap, null)).toMatchObject({ status: 'problems', problems: [{ projectId: 'p1', problem: newer }] });
    expect(cohorteList(snap, 'p1').status).toBe('problems');
  });

  it('lists tickets above which another account’s project is reported', () => {
    const other = { kind: 'otherAccount' as const, accountId: 'perso' };
    const snap = snapshot([row('c')], [project('p1'), { ...project('p2'), problem: other }]);
    expect(cohorteList(snap, null)).toMatchObject({ status: 'list', problems: [{ projectId: 'p2', problem: other }] });
    expect(cohorteList(snap, 'p2')).toMatchObject({ status: 'problems' });
  });

  it('shows a known problem rather than the loader, and the loader only without one', () => {
    const loading = project('p2', 'loading');
    const broken = { ...project('p1', 'unavailable'), problem: { kind: 'noAnswer' as const } };
    expect(cohorteList(snapshot([], [broken, loading]), null).status).toBe('problems');
    expect(cohorteList(snapshot([], [project('p1'), loading]), null).status).toBe('loading');
  });

  it('never reads an unavailable project without a problem as empty', () => {
    expect(cohorteList(snapshot([], [project('p1', 'unavailable')]), null).problems).toEqual([{ projectId: 'p1', problem: { kind: 'unreadable' } }]);
  });

  it('only reports problems of projects in view', () => {
    const snap = snapshot([], [project('p1'), project('p2', 'unavailable')]);
    expect(cohorteList(snap, 'p1').problems).toEqual([]);
  });

  it('counts a lost ticket as waiting', () => {
    expect(cohorteList(snapshot([need('a', { ask: 'lost' })]), null).waiting).toBe(1);
  });
});

describe('lost ticket row', () => {
  const lost = need('a', { ask: 'lost', state: 'autopilot', detail: 'The terminal was closed' });

  it('says nobody is driving it, with Cohorte’s reason', () => {
    expect(askLabel(lost)).toBe('Lost · nobody is driving it');
    expect(rowDetail(lost)).toBe('The terminal was closed');
  });
});

describe('badge', () => {
  it('is hidden at zero and caps at 99+', () => {
    expect(badgeLabel(0)).toBeNull();
    expect(badgeLabel(1)).toBe('1');
    expect(badgeLabel(99)).toBe('99');
    expect(badgeLabel(100)).toBe('99+');
  });

  it('says what it counts', () => {
    expect(badgeTitle(1)).toBe('1 Cohorte ticket waiting on you');
    expect(badgeTitle(3)).toBe('3 Cohorte tickets waiting on you');
  });
});

describe('row', () => {
  it('names what is asked, else Cohorte’s own word', () => {
    expect((['validate', 'checkpoint', 'question', 'lead', 'failed'] as const).map((ask) => askLabel(need('a', { ask })))).toEqual([
      'To validate',
      'Checkpoint',
      'Question',
      'Lead waits for your reply',
      'Failed',
    ]);
    expect(askLabel(row('g', { lane: 'unknown', state: 'teleporting' }))).toBe('teleporting');
  });

  it('words a permission and draws it as an approval (FR-11)', () => {
    const row = need('a', { ask: 'permission' });
    expect([askLabel(row), rowStateKind(row), rowTone(row)]).toEqual(['Permission', 'approval', 'attention']);
  });

  it('names the PR on the second line of a ready-to-merge row', () => {
    expect(askLabel(row('d', { lane: 'readyToMerge', state: 'pr', pr: 123 }))).toBe('PR #123');
    expect(askLabel(row('d', { lane: 'readyToMerge', state: 'pr' }))).toBe('pr');
  });

  it('puts only the waiting time on the right', () => {
    const now = 10_000_000;
    expect(rowFigure(need('a', { waitingSince: now - 7_200_000 }), now)).toBe('2h');
    expect(rowFigure(need('a'), now)).toBeNull();
  });
});

const checkpoint = (over: Partial<CohorteTicketRow> = {}) => need('a', { ask: 'checkpoint', state: 'autopilot', ...over });

describe('checkpoint wording', () => {
  it('says checkpoint 1 and 3 in fixed words, with no detail after them', () => {
    const one = checkpoint({ checkpoint: 1, detail: 'Plan written' });
    const three = checkpoint({ checkpoint: 3, detail: 'All checks green' });
    expect(askLabel(one)).toBe('Checkpoint 1 · the plan is ready');
    expect(askLabel(three)).toBe('Checkpoint 3 · ready to ship');
    expect(rowDetail(one)).toBeNull();
    expect(rowDetail(three)).toBeNull();
  });

  it('keeps the fixed words’ reason as their tooltip', () => {
    expect(askTooltip(checkpoint({ checkpoint: 1, detail: 'Plan written' }))).toBe('Plan written');
    expect(askTooltip(checkpoint({ checkpoint: 3, detail: 'All checks green' }))).toBe('All checks green');
    expect(askTooltip(checkpoint({ checkpoint: 2, detail: 'Does not converge' }))).toBeUndefined();
    expect(askTooltip(checkpoint({ detail: 'Stopped' }))).toBeUndefined();
    expect(askTooltip(need('a', { detail: 'x' }))).toBeUndefined();
  });

  it('quotes Cohorte at checkpoint 2, when there is a reason', () => {
    const two = checkpoint({ checkpoint: 2, detail: 'Does not converge' });
    expect(askLabel(two)).toBe('Checkpoint 2');
    expect(rowDetail(two)).toBe('Does not converge');
    expect(rowDetail(checkpoint({ checkpoint: 2 }))).toBeNull();
  });

  it('guesses no number when Cohorte gives none', () => {
    expect(askLabel(checkpoint({ detail: 'Stopped' }))).toBe('Checkpoint');
    expect(rowDetail(checkpoint({ detail: 'Stopped' }))).toBe('Stopped');
    expect(rowDetail(checkpoint())).toBeNull();
  });

  it('draws the detail of the other waits as before, and of no other row', () => {
    expect(rowDetail(need('a', { ask: 'question', detail: 'Which mode?' }))).toBe('Which mode?');
    expect(rowDetail(row('c', { detail: 'ignored' }))).toBeNull();
  });
});

describe('state word', () => {
  it('is not drawn when it repeats the group’s name, whatever its case', () => {
    expect(askLabel(row('a', { lane: 'backlog', state: 'backlog' }))).toBeNull();
    expect(askLabel(row('a', { lane: 'done', state: 'Done' }))).toBeNull();
    expect(askLabel(row('a', { lane: 'done', state: 'done', pr: 4 }))).toBeNull();
    expect(askLabel(row('a', { lane: 'running', state: 'RUNNING' }))).toBeNull();
  });

  it('is not drawn when blank', () => {
    expect(askLabel(row('a', { state: '  ' }))).toBeNull();
    expect(askLabel(row('a', { state: '' }))).toBeNull();
  });

  it('stays when it adds something', () => {
    expect(askLabel(row('a', { lane: 'backlog', state: 'discussion' }))).toBe('discussion');
    expect(askLabel(row('a', { lane: 'done', state: 'rejected' }))).toBe('rejected');
    expect(askLabel(row('a', { lane: 'done', state: 'abandoned' }))).toBe('abandoned');
    expect(askLabel(row('a', { state: 'autopilot' }))).toBe('autopilot');
  });
});

describe('in progress in the tracker, never taken by Cohorte', () => {
  const tracker = (state: string) => row('t', { lane: 'backlog', state });

  it.each(['building', 'framing'])('says so on a %s row of the backlog, neutral and static', (state) => {
    const one = tracker(state);
    expect([askLabel(one), rowTone(one), rowStateKind(one)]).toEqual(['in progress in the tracker', 'neutral', 'pending']);
    expect(inTracker(one)).toBe(true);
  });

  it('keeps Cohorte’s word outside the backlog', () => {
    const framing = row('f', { lane: 'running', state: 'framing' });
    expect(inTracker(framing)).toBe(false);
    expect(askLabel(framing)).toBe('framing');
    expect(askLabel(row('b', { lane: 'running', state: 'building' }))).toBe('building');
  });

  it('is left out of the running count', () => {
    const list = cohorteList(snapshot([row('c'), tracker('building')]), null);
    expect(list.running).toBe(1);
    expect(list.groups.map((g) => g.lane)).toEqual(['running', 'backlog']);
    expect(cohorteList(snapshot([tracker('framing')]), null).groups.map((g) => g.lane)).toEqual(['backlog']);
  });
});

describe('header', () => {
  it('counts the running tickets in view', () => {
    expect(cohorteList(SNAP, null).running).toBe(1);
    expect(cohorteList(SNAP, 'p2').running).toBe(0);
    expect(cohorteList(null, null).running).toBe(0);
  });

  it('says how many wait for you', () => {
    expect(waitingLabel(1)).toBe('1 waits for you');
    expect(waitingLabel(3)).toBe('3 wait for you');
  });

  it('shortens a Windows home', () => {
    expect(headerScope('C:\\Users\\ada\\code\\clinic', 1, 'C:\\Users\\ada')).toBe('~\\code\\clinic');
  });

  it('shortens a macOS home and a Linux home', () => {
    expect(headerScope('/Users/ada/code/clinic', 1, '/Users/ada')).toBe('~/code/clinic');
    expect(headerScope('/home/ada/code/clinic', 1, '/home/ada')).toBe('~/code/clinic');
  });

  it('shows a root outside the home whole', () => {
    expect(headerScope('C:\\code\\clinic', 1, 'C:\\Users\\ada')).toBe('C:\\code\\clinic');
  });

  it('does not shorten a sibling whose name starts like the home', () => {
    expect(headerScope('C:\\Users\\ada2\\clinic', 1, 'C:\\Users\\ada')).toBe('C:\\Users\\ada2\\clinic');
  });

  it('shows the root whole when the home is unknown', () => {
    expect(headerScope('/Users/ada/code/clinic', 1, '')).toBe('/Users/ada/code/clinic');
  });

  it('says how many projects have a pipeline when all are shown', () => {
    expect(headerScope(null, 3, '/Users/ada')).toBe('All projects · 3 with a pipeline');
  });

  it('gives no all-projects count while it is unknown, and still names a chosen folder', () => {
    expect(headerScope(null, null, '/Users/ada')).toBeNull();
    expect(headerScope('/Users/ada/code/clinic', null, '/Users/ada')).toBe('~/code/clinic');
  });
});

describe('folding', () => {
  it('starts with Done folded, and toggles one lane without touching the others', () => {
    expect([...DEFAULT_FOLDED]).toEqual(['done']);
    const opened = toggleLane(DEFAULT_FOLDED, 'done');
    expect(opened.has('done')).toBe(false);
    expect(DEFAULT_FOLDED.has('done')).toBe(true);
    expect(toggleLane(opened, 'running').has('running')).toBe(true);
  });
});
