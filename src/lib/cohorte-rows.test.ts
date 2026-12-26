import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohorteLane, CohorteSnapshot, CohorteTicketRow } from '../../contract/cohorte-tickets';
import { cohorteList } from '../features/cohorte/cohorte-list';
import { isTicket, rowName, rowStateKind, rowTone, ticketCursorId, ticketsInScope, waitingTickets } from './cohorte-rows';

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

const snapshot = (tickets: CohorteTicketRow[], projects: CohorteSnapshot['projects'] = [project('p1'), project('p2')]): CohorteSnapshot => ({ planned: true, projects, tickets });

const SNAP = snapshot([need('a'), need('b', { projectId: 'p2' }), row('c'), row('d', { lane: 'readyToMerge' })]);

describe('ticketsInScope', () => {
  it('gives every project with none selected, and only the selected one’s', () => {
    expect(ticketsInScope(SNAP, null).map((t) => t.id)).toEqual(['a', 'b', 'c', 'd']);
    expect(ticketsInScope(SNAP, 'p2').map((t) => t.id)).toEqual(['b']);
  });

  it('leaves out a project whose read is unavailable', () => {
    const snap = snapshot([need('a'), need('b', { projectId: 'p2' })], [project('p1'), project('p2', 'unavailable')]);
    expect(ticketsInScope(snap, null).map((t) => t.id)).toEqual(['a']);
    expect(ticketsInScope(snap, 'p2')).toEqual([]);
  });

  it('gives none for a missing or unplanned snapshot', () => {
    expect(ticketsInScope(null, null)).toEqual([]);
    expect(ticketsInScope({ ...SNAP, planned: false }, null)).toEqual([]);
  });
});

describe('waitingTickets', () => {
  it('keeps the core’s order and only the needsYou tickets', () => {
    expect(waitingTickets(SNAP, null).map((t) => t.id)).toEqual(['a', 'b']);
  });

  it.each<CohorteLane>(['running', 'readyToMerge', 'backlog', 'done', 'unknown'])('gives no row for the %s lane', (lane) => {
    expect(waitingTickets(snapshot([row('x', { lane })]), null)).toEqual([]);
  });

  it('counts exactly what the app bar counts, for each scope', () => {
    const snap = snapshot([need('a'), need('b', { projectId: 'p2' }), row('c')], [project('p1'), project('p2', 'unavailable')]);
    for (const scope of [null, 'p1', 'p2']) {
      expect(waitingTickets(snap, scope).length).toBe(cohorteList(snap, scope).waiting);
    }
  });

  it('drops a ticket the next snapshot no longer has waiting', () => {
    expect(waitingTickets(snapshot([row('a', { lane: 'done' })]), null)).toEqual([]);
    expect(waitingTickets(snapshot([]), null)).toEqual([]);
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
