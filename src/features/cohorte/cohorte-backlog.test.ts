// The Backlog under its epics (FR-6 to FR-8, FR-11): pure, over the rows the list already holds.
import { describe, expect, it } from 'vitest';
import type { CohorteEpicRow, CohorteSnapshot, CohorteTalk, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { epicFoldKey, restFoldKey } from './cohorte-backlog';
import { cohorteList, laneCount, toggleLane } from './cohorte-list';

const ticket = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'new',
  title: `Title ${id}`,
  lane: 'backlog',
  state: 'backlog',
  ...over,
});
const epic = (id: string, over: Partial<CohorteEpicRow> = {}): CohorteEpicRow => ({
  id,
  projectId: 'new',
  title: `Epic ${id}`,
  lane: 'backlog',
  state: 'backlog',
  progress: { done: 3, total: 6 },
  ...over,
});
const snapshot = (tickets: CohorteTicketRow[], epics: CohorteEpicRow[], talks: CohorteTalk[] = []): CohorteSnapshot => ({
  planned: true,
  projects: [
    { projectId: 'new', read: 'ready', revision: 1, source: 1, grouped: true },
    { projectId: 'old', read: 'ready', revision: 1, source: 2 },
  ],
  tickets,
  epics,
  talks,
});
const backlog = (s: CohorteSnapshot, project: string | null = null) => cohorteList(s, project).groups.find((g) => g.lane === 'backlog')!;
const tree = (s: CohorteSnapshot, project: string | null = null) => backlog(s, project).tree!;

describe('the backlog under its epics', () => {
  it('puts each ticket under its epic, in the order given, and the others last', () => {
    const t = tree(snapshot([ticket('a', { epic: 'e2' }), ticket('b'), ticket('c', { epic: 'e1' }), ticket('d', { epic: 'e2' })], [epic('e1'), epic('e2')]));
    expect(t.epics.map((e) => [e.row.id, e.tickets.map((l) => l.row.id)])).toEqual([
      ['e1', ['c']],
      ['e2', ['a', 'd']],
    ]);
    expect(t.rest.map((l) => l.row.id)).toEqual(['b']);
    expect(t.restHeading).toBe(true);
  });

  it('keeps an epic with nothing left in the backlog, with nothing under it', () => {
    const t = tree(snapshot([ticket('a', { lane: 'running', epic: 'e1' })], [epic('e1')]));
    expect(t.epics.map((e) => [e.row.id, e.tickets])).toEqual([['e1', []]]);
    expect(t.rest).toEqual([]);
    expect(t.restHeading).toBe(false);
  });

  it('lists the tickets without the heading when no epic is in view', () => {
    const t = tree(snapshot([ticket('a')], []));
    expect(t.rest.map((l) => l.row.id)).toEqual(['a']);
    expect(t.restHeading).toBe(false);
  });

  it('puts under no epic a ticket whose epic has no line in the backlog, or is another project’s', () => {
    const t = tree(snapshot([ticket('a', { epic: 'gone' }), ticket('b', { epic: 'e1' })], [epic('e1', { projectId: 'other' }), epic('e2')]));
    expect(t.rest.map((l) => l.row.id)).toEqual(['a', 'b']);
  });

  it('draws the projects that are not grouped first, as today, and never under Without an epic', () => {
    const old = ticket('o', { projectId: 'old' });
    const oldEpic = epic('oe', { projectId: 'old', progress: undefined });
    const g = backlog(snapshot([ticket('a'), old], [oldEpic, epic('e1')]));
    expect(g.tree!.plainEpics.map((e) => e.id)).toEqual(['oe']);
    expect(g.tree!.plainRows).toEqual([old]);
    expect(g.tree!.epics.map((e) => e.row.id)).toEqual(['e1']);
    expect(g.tree!.rest.map((l) => l.row.id)).toEqual(['a']);
    // `epics` and `rows` stay whole, so a folded or chosen row is still found.
    expect(g.epics.map((e) => e.id)).toEqual(['oe', 'e1']);
    expect(g.rows.map((r) => (r as CohorteTicketRow).id)).toEqual(['a', 'o']);
  });

  it('keeps a conversation among the plain rows', () => {
    const talk: CohorteTalk = { runId: 'r', projectId: 'new', title: 'need', need: 'need', state: 'writing', lane: 'backlog', questions: [], tickets: [] };
    expect(tree(snapshot([ticket('a')], [epic('e1')], [talk])).plainRows).toEqual([talk]);
  });

  it('builds no tree for projects that are not grouped, nor for another lane', () => {
    const old = snapshot([ticket('o', { projectId: 'old' })], [epic('oe', { projectId: 'old' })]);
    expect(backlog(old).tree).toBeUndefined();
    expect(backlog(snapshot([ticket('a')], []), 'old' as string)).toBeUndefined();
    const s = snapshot([ticket('a', { lane: 'done' })], [epic('e1', { lane: 'done' })]);
    expect(cohorteList(s, null).groups.every((g) => g.tree === undefined)).toBe(true);
  });

  it('counts the lane’s tickets, folded or not, and never a grouped epic (FR-8)', () => {
    const oldEpic = epic('oe', { projectId: 'old' });
    const g = backlog(snapshot([ticket('a', { epic: 'e1' }), ticket('b'), ticket('o', { projectId: 'old' })], [oldEpic, epic('e1'), epic('e2')]));
    // Three tickets and the older project's epic, counted as today.
    expect(laneCount(g)).toBe(4);
    expect(laneCount(backlog(snapshot([], [epic('e1')])))).toBe(0);
  });

  it('keys the folds per project and epic, and the rest per scope', () => {
    expect(epicFoldKey({ projectId: 'p', id: 'e' })).not.toBe(epicFoldKey({ projectId: 'q', id: 'e' }));
    expect(restFoldKey('p')).not.toBe(restFoldKey(null));
    // The lanes' own folds are untouched.
    expect(toggleLane(new Set(), 'backlog').has('backlog')).toBe(true);
  });
});

describe('a ticket’s line', () => {
  const line = (over: Partial<CohorteTicketRow>, others: CohorteTicketRow[] = []) =>
    tree(snapshot([ticket('a', over), ...others], [])).rest[0];

  it('is named by its key, else its id', () => {
    expect(line({ key: 'AGD-1' }).name).toBe('AGD-1');
    expect(line({}).name).toBe('a');
  });

  it('is muted while it waits, and says for which by name', () => {
    const waited = [ticket('w', { key: 'AGD-44', lane: 'running' }), ticket('x', { lane: 'needsYou' })];
    expect(line({ waitsFor: ['w', 'x'] }, waited)).toMatchObject({ muted: true, waits: 'Waits for AGD-44, x' });
    expect(line({})).toMatchObject({ muted: false, waits: null });
  });

  it('keeps the words it has of its own, short, the long ones in the tooltip', () => {
    expect(line({ state: 'discussion' }).words).toEqual({ text: 'discussion', title: 'discussion' });
    expect(line({ state: 'building' }).words).toEqual({ text: 'in tracker', title: 'In progress in the tracker' });
    expect(line({}).words).toBeNull();
  });

  it('takes a name from its own project only', () => {
    const other = ticket('w', { key: 'OLD-1', projectId: 'old', lane: 'running' });
    expect(line({ waitsFor: ['w'] }, [other]).waits).toBe('Waits for w');
  });
});
