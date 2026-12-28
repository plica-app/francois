// FR-3: one rule for "waits for me", read by the view, both counts and the sessions list.
import { describe, expect, it } from 'vitest';
import type { CohorteSnapshot, CohorteTalk, CohorteTicketRow } from '../../contract/cohorte-tickets';
import { cohorteList } from '../features/cohorte/cohorte-list';
import { fleetPulse } from '../features/sessions/fleet-pulse';
import { filterTickets, ticketLine, ticketTooltip, withWaitingTickets } from '../features/sessions/roster-tickets';
import { isTalk, itemCursorId, rowName, rowStateKind, rowTone, rowsInScope, waitingRows, type CohorteTalkRow } from './cohorte-rows';

const talk = (runId: string, over: Partial<CohorteTalk> = {}): CohorteTalkRow => ({
  runId,
  projectId: 'p1',
  title: `Talk ${runId}`,
  need: 'x',
  state: 'asks',
  lane: 'needsYou',
  questions: [
    { question: 'a', multiSelect: false, options: [] },
    { question: 'b', multiSelect: false, options: [] },
  ],
  tickets: [],
  ...(over as Partial<CohorteTalkRow>),
});

const ticket = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `Ticket ${id}`,
  lane: 'needsYou',
  ask: 'validate',
  state: 'validate',
  ...over,
});

const snap: CohorteSnapshot = {
  planned: true,
  projects: [
    { projectId: 'p1', read: 'ready', revision: 1, source: 1, talks: true },
    { projectId: 'p2', read: 'unavailable', revision: 1, source: 2 },
  ],
  tickets: [ticket('t1'), ticket('t2', { lane: 'running', ask: undefined })],
  talks: [talk('r1'), talk('r2', { state: 'writing', lane: 'running' }), talk('r3', { state: 'filed', lane: undefined }), talk('r4', { projectId: 'p2' })],
  epics: [],
};

describe('rows in scope', () => {
  it('puts conversations before tickets, drops those with no row and unavailable projects', () => {
    expect(rowsInScope(snap, null).map((r) => (isTalk(r) ? r.runId : r.id))).toEqual(['r1', 'r2', 't1', 't2']);
    expect(rowsInScope(snap, 'p2')).toEqual([]);
    expect(rowsInScope(null, null)).toEqual([]);
  });

  it('the view counts and the sessions list agree', () => {
    for (const scope of [null, 'p1', 'p2']) {
      const list = cohorteList(snap, scope);
      expect(waitingRows(snap, scope).length).toBe(list.waiting);
    }
    expect(cohorteList(snap, null)).toMatchObject({ waiting: 2, running: 2 });
    expect(cohorteList(snap, null).groups[0].rows.map((r) => (isTalk(r) ? r.runId : r.id))).toEqual(['r1', 't1']);
    expect(fleetPulse([], {}, waitingRows(snap, null))[0].count).toBe(2);
  });

  it('a talk and a ticket have distinct cursor ids', () => {
    expect(itemCursorId(talk('a'))).toBe('cohorte-talk:p1/a');
    expect(itemCursorId(ticket('a'))).toBe('cohorte:p1/a');
    expect(rowName(talk('a'))).toBe('new ticket');
  });

  it('colours a conversation by its state', () => {
    expect(rowTone(talk('a'))).toBe('attention');
    expect(rowTone(talk('a', { state: 'failed' }))).toBe('danger');
    expect(rowTone(talk('a', { state: 'lost' }))).toBe('danger');
    expect(rowTone(talk('a', { state: 'writing', lane: 'running' }))).toBe('running');
    expect(rowStateKind(talk('a'))).toBe('question');
    expect(rowStateKind(talk('a', { state: 'writing' }))).toBe('running');
  });
});

describe('the sessions list', () => {
  it('words a conversation after “Cohorte ·”', () => {
    expect(ticketLine(talk('a'))).toEqual({ text: 'Cohorte · the product owner asks 2 questions', tone: 'attention' });
    expect(ticketLine(talk('a', { questions: [{ question: 'a', multiSelect: false, options: [] }] })).text).toBe(
      'Cohorte · the product owner asks 1 question',
    );
    expect(ticketLine(talk('a', { state: 'waits' })).text).toBe('Cohorte · the product owner waits for your reply');
    expect(ticketLine(talk('a', { state: 'failed' }))).toEqual({ text: 'Cohorte · the product owner stopped on an error', tone: 'danger' });
    expect(ticketLine(talk('a', { state: 'lost' })).text).toBe('Cohorte · lost, nobody is driving it');
    expect(ticketTooltip(talk('a'), 'clinic')).toBe('Talk a · new ticket · clinic');
  });

  it('is filtered by title and joins NEEDS YOU with the tickets', () => {
    expect(filterTickets([talk('a'), ticket('b')], 'talk')).toHaveLength(1);
    expect(withWaitingTickets([], [talk('a')])[0].count).toBe(1);
  });
});
