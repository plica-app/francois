import { describe, expect, it } from 'vitest';
import type { CohorteSnapshot, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import {
  askLabel,
  badgeLabel,
  badgeTitle,
  cohorteList,
  headerScope,
  rowFigure,
  rowStateKind,
  rowTone,
  toggleLane,
  waitingLabel,
  DEFAULT_FOLDED,
} from './cohorte-list';

const row = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `Ticket ${id}`,
  lane: 'running',
  state: 'autopilot',
  ...over,
});

const need = (id: string, over: Partial<CohorteTicketRow> = {}) => row(id, { lane: 'needsYou', ask: 'validate', state: 'validate', ...over });

const snapshot = (tickets: CohorteTicketRow[], projects: CohorteSnapshot['projects'] = [{ projectId: 'p1', read: 'ready' }, { projectId: 'p2', read: 'ready' }]): CohorteSnapshot => ({ projects, tickets });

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
    expect(list.groups[0].rows.map((r) => r.id)).toEqual(['b', 'a']);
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
    expect(one.groups.flatMap((g) => g.rows.map((r) => r.id))).toEqual(['b', 'd']);
  });

  it('counts nothing for unknown, running or ready-to-merge tickets', () => {
    const list = cohorteList(snapshot([row('c'), row('d', { lane: 'readyToMerge' }), row('g', { lane: 'unknown' })]), null);
    expect(list.waiting).toBe(0);
  });

  it('is loading before the first read, and while projects in view still load with nothing to show', () => {
    expect(cohorteList(null, null)).toMatchObject({ status: 'loading', waiting: 0, groups: [] });
    expect(cohorteList(snapshot([], [{ projectId: 'p1', read: 'loading' }]), null).status).toBe('loading');
  });

  it('shows the tickets already read while another project still loads', () => {
    const list = cohorteList(snapshot([row('c')], [{ projectId: 'p1', read: 'ready' }, { projectId: 'p2', read: 'loading' }]), null);
    expect(list.status).toBe('list');
  });

  it('is empty when no project uses Cohorte, or a read one holds no ticket', () => {
    expect(cohorteList(snapshot([], []), null).status).toBe('empty');
    expect(cohorteList(SNAP, 'not-cohorte').status).toBe('empty');
  });

  it('keeps an unreadable project out of the list and the count, beside the healthy one', () => {
    const snap = snapshot(
      [need('a'), need('b', { projectId: 'p2' })],
      [{ projectId: 'p1', read: 'ready' }, { projectId: 'p2', read: 'unavailable' }],
    );
    const list = cohorteList(snap, null);
    expect(list.unavailable).toEqual(['p2']);
    expect(list.waiting).toBe(1);
    expect(list.groups.flatMap((g) => g.rows.map((r) => r.id))).toEqual(['a']);
  });

  it('claims no empty state when every project in view is unreadable', () => {
    const list = cohorteList(snapshot([], [{ projectId: 'p1', read: 'unavailable' }]), null);
    expect(list.status).toBe('unreadable');
  });

  it('only reports unreadable projects in view', () => {
    const snap = snapshot([], [{ projectId: 'p1', read: 'ready' }, { projectId: 'p2', read: 'unavailable' }]);
    expect(cohorteList(snap, 'p1').unavailable).toEqual([]);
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

  it('colours by state only', () => {
    expect(rowTone(need('a'))).toBe('attention');
    expect(rowTone(need('a', { ask: 'failed' }))).toBe('danger');
    expect(rowTone(row('c'))).toBe('running');
    expect(rowTone(row('d', { lane: 'readyToMerge' }))).toBe('success');
    expect(rowTone(row('g', { lane: 'unknown' }))).toBe('neutral');
    expect(rowTone(row('f', { lane: 'done' }))).toBe('neutral');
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

  it('picks the state glyph from what is asked, else from the lane', () => {
    expect((['validate', 'checkpoint', 'question', 'lead', 'failed'] as const).map((ask) => rowStateKind(need('a', { ask })))).toEqual([
      'pending',
      'approval',
      'question',
      'question',
      'failed',
    ]);
    expect((['running', 'readyToMerge', 'backlog', 'done', 'unknown'] as const).map((lane) => rowStateKind(row('a', { lane })))).toEqual([
      'running',
      'done',
      'pending',
      'done',
      'idle',
    ]);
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
