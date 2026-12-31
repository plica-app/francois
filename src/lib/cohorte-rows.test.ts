import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohorteLane, CohorteSnapshot, CohorteTicketRow } from '../../contract/cohorte-tickets';
import { cohorteList } from '../features/cohorte/cohorte-list';
import { cohorteName, cohorteNamer, epicsInScope, inTracker, isTalk, isTicket, rowName, rowsInScope, rowStateKind, rowTone, ticketCursorId, waitingRows, type CohorteRowItem } from './cohorte-rows';

describe('names', () => {
  it('is the key, else the id', () => {
    expect(cohorteName({ id: 'long-id', key: 'AGD-4' })).toBe('AGD-4');
    expect(cohorteName({ id: 'long-id', key: '' })).toBe('long-id');
  });

  it('finds a ticket by id in the lists given, the first key winning, else the id', () => {
    const name = cohorteNamer([{ id: 'a' }, { id: 'b', key: 'B-1' }], [{ id: 'a', key: 'A-1' }]);
    expect(['a', 'b', 'c'].map(name)).toEqual(['A-1', 'B-1', 'c']);
  });

  it('knows a ticket in progress in the tracker', () => {
    expect(inTracker({ lane: 'backlog', state: 'framing' })).toBe(true);
    expect(inTracker({ lane: 'running', state: 'framing' })).toBe(false);
  });
});

const names = (rows: CohorteRowItem[]) => rows.map((r) => (isTalk(r) ? r.runId : r.id));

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

const epic = (id: string, projectId = 'p1') => ({ id, projectId, title: id, lane: 'running' as const, state: 'running' });

describe('epicsInScope', () => {
  const snap = { ...snapshot([], [project('p1'), project('p2', 'unavailable')]), epics: [epic('a'), epic('b', 'p2')] };

  it('gives those of the projects in view, without an unavailable project’s', () => {
    expect(epicsInScope(snap, null).map((e) => e.id)).toEqual(['a']);
    expect(epicsInScope(snap, 'p2')).toEqual([]);
    expect(epicsInScope(null, null)).toEqual([]);
    expect(epicsInScope({ ...snap, planned: false }, null)).toEqual([]);
  });

  it('changes no count and no row of the sessions list', () => {
    expect(rowsInScope(snap, null)).toEqual([]);
    expect(waitingRows(snap, null)).toEqual([]);
  });
});

const SNAP = snapshot([need('a'), need('b', { projectId: 'p2' }), row('c'), row('d', { lane: 'readyToMerge' })]);

describe('rowsInScope', () => {
  it('gives every project with none selected, and only the selected one’s', () => {
    expect(names(rowsInScope(SNAP, null))).toEqual(['a', 'b', 'c', 'd']);
    expect(names(rowsInScope(SNAP, 'p2'))).toEqual(['b']);
  });

  it('leaves out a project whose read is unavailable', () => {
    const snap = snapshot([need('a'), need('b', { projectId: 'p2' })], [project('p1'), project('p2', 'unavailable')]);
    expect(names(rowsInScope(snap, null))).toEqual(['a']);
    expect(rowsInScope(snap, 'p2')).toEqual([]);
  });

  it('gives none for a missing or unplanned snapshot', () => {
    expect(rowsInScope(null, null)).toEqual([]);
    expect(rowsInScope({ ...SNAP, planned: false }, null)).toEqual([]);
  });
});

describe('waitingRows', () => {
  it('keeps the core’s order and only the needsYou tickets', () => {
    expect(names(waitingRows(SNAP, null))).toEqual(['a', 'b']);
  });

  it.each<CohorteLane>(['running', 'readyToMerge', 'backlog', 'done', 'unknown'])('gives no row for the %s lane', (lane) => {
    expect(waitingRows(snapshot([row('x', { lane })]), null)).toEqual([]);
  });

  it('counts exactly what the app bar counts, for each scope', () => {
    const snap = snapshot([need('a'), need('b', { projectId: 'p2' }), row('c')], [project('p1'), project('p2', 'unavailable')]);
    for (const scope of [null, 'p1', 'p2']) {
      expect(waitingRows(snap, scope).length).toBe(cohorteList(snap, scope).waiting);
    }
  });

  it('drops a ticket the next snapshot no longer has waiting', () => {
    expect(waitingRows(snapshot([row('a', { lane: 'done' })]), null)).toEqual([]);
    expect(waitingRows(snapshot([]), null)).toEqual([]);
  });
});

describe('ticketCursorId', () => {
  it('is prefixed and unique across projects', () => {
    expect(ticketCursorId({ projectId: 'p1', id: 'a' })).toBe('cohorte:p1/a');
  });
});

describe('isTicket', () => {
  it('needs both the project and the id (FR-10)', () => {
    expect(isTicket(row('a'), { projectId: 'p1', id: 'a' })).toBe(true);
    expect(isTicket(row('a'), { projectId: 'p2', id: 'a' })).toBe(false);
  });
});

describe('row name', () => {
  it('is the tracker key when there is one, else the id', () => {
    expect(rowName(row('retry-webhooks', { key: 'FRAN-133' }))).toBe('FRAN-133');
    expect(rowName(row('retry-webhooks'))).toBe('retry-webhooks');
  });
});

describe('row tone', () => {
  it('colours by state only', () => {
    expect(rowTone(need('a'))).toBe('attention');
    expect(rowTone(need('a', { ask: 'failed' }))).toBe('danger');
    expect(rowTone(need('a', { ask: 'lost' }))).toBe('danger');
    expect(rowTone(row('c'))).toBe('running');
    expect(rowTone(row('d', { lane: 'readyToMerge' }))).toBe('success');
    expect(rowTone(row('g', { lane: 'unknown' }))).toBe('neutral');
    expect(rowTone(row('f', { lane: 'done' }))).toBe('neutral');
  });

  it('stays violet at every checkpoint', () => {
    expect(([1, 2, 3] as const).map((n) => rowTone(need('a', { ask: 'checkpoint', checkpoint: n })))).toEqual(['attention', 'attention', 'attention']);
  });
});

describe('row state glyph', () => {
  it('follows what is asked, else the lane', () => {
    expect((['validate', 'checkpoint', 'question', 'lead', 'failed', 'lost'] as CohorteAsk[]).map((ask) => rowStateKind(need('a', { ask })))).toEqual([
      'pending',
      'approval',
      'question',
      'question',
      'failed',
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
