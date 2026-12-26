import { describe, expect, it } from 'vitest';
import type { CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { fleetPulse } from './fleet-pulse';
import { gatedTickets, rosterGateState, type RosterGateFacts } from './roster-gate';
import { withWaitingTickets } from './roster-tickets';
import { rosterCursorRows } from './state-groups';

const facts = (over: Partial<RosterGateFacts> = {}): RosterGateFacts => ({
  hydrationError: null,
  hydrated: true,
  sessionCount: 0,
  activeProjectId: null,
  inProjectCount: 0,
  ticketCount: 0,
  visibleCount: 0,
  ...over,
});

describe('rosterGateState (FR-11)', () => {
  it('says there are no sessions yet with neither session nor ticket', () => {
    expect(rosterGateState(facts())).toBe('noSessions');
    expect(rosterGateState(facts({ sessionCount: 2, activeProjectId: 'p1', visibleCount: 0 }))).toBe('projectEmpty');
  });

  it('draws the list for a waiting ticket with no session at all, or none in the project', () => {
    expect(rosterGateState(facts({ ticketCount: 1, visibleCount: 1 }))).toBe('rows');
    expect(rosterGateState(facts({ sessionCount: 2, activeProjectId: 'p1', ticketCount: 1, visibleCount: 1 }))).toBe('rows');
  });

  it('says no matches when the filter leaves neither', () => {
    expect(rosterGateState(facts({ ticketCount: 1 }))).toBe('noMatches');
    expect(rosterGateState(facts({ sessionCount: 2, inProjectCount: 2 }))).toBe('noMatches');
  });

  it('changes nothing before the sessions are loaded, or when loading failed', () => {
    expect(rosterGateState(facts({ hydrated: false, ticketCount: 1, visibleCount: 1 }))).toBe('loading');
    expect(rosterGateState(facts({ hydrationError: { code: 'INTERNAL', message: 'x' }, ticketCount: 1, visibleCount: 1 }))).toBe('error');
  });
});

describe('gatedTickets (FR-11)', () => {
  const ticket: CohorteTicketRow = { id: 'a', projectId: 'p1', title: 'Ticket a', lane: 'needsYou', ask: 'validate', state: 'validate' };
  const reached = (over: Partial<RosterGateFacts>) => {
    const tickets = gatedTickets([ticket], facts(over));
    return {
      pulse: fleetPulse([], {}, tickets).find((s) => s.key === 'attention')?.count,
      rows: rosterCursorRows(withWaitingTickets([], tickets)).map((r) => r.id),
    };
  };
  const nothing = { pulse: 0, rows: [] };
  const error = { code: 'INTERNAL', message: 'x' } as const;

  it('keeps tickets out of the pulse and the cursor rows while the sessions load', () => {
    expect(reached({ hydrated: false })).toEqual(nothing);
  });

  it('keeps them out when loading failed, whatever is cached', () => {
    expect(reached({ hydrationError: error })).toEqual(nothing);
    expect(reached({ hydrationError: error, hydrated: false, sessionCount: 2 })).toEqual(nothing);
  });

  it('lets them in once hydrated, or with sessions already there', () => {
    const shown = { pulse: 1, rows: ['cohorte:p1/a'] };
    expect(reached({})).toEqual(shown);
    expect(reached({ hydrated: false, sessionCount: 2 })).toEqual(shown);
  });
});
