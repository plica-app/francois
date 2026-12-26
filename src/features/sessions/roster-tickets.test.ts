import { describe, expect, it } from 'vitest';
import type { SessionMeta, SessionStatus } from '../../../contract/common';
import type { CohorteAsk, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import type { ProjectGroup, ProjectMeta } from '../../../contract/projects';
import { isTalk } from '../../lib/cohorte-rows';
import { fleetPulse } from './fleet-pulse';
import { withGroupTiers } from './group-tier';
import { filterTickets, ticketLine, ticketTooltip, withWaitingTickets } from './roster-tickets';
import { flattenStateGroups, groupSessionsByState, rosterCursorRows } from './state-groups';

const ticket = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `Ticket ${id}`,
  lane: 'needsYou',
  ask: 'validate',
  state: 'validate',
  ...over,
});

const session = (id: string, status: SessionStatus, projectId = 'p1') => ({ id, name: id, cwd: '/tmp/repo', status, projectId, startedAt: 0, lastActivityAt: 0 }) as SessionMeta;

const project = (id: string, groupId?: string) => ({ id, name: id, root: `/r/${id}`, defaults: {}, groupId }) as unknown as ProjectMeta;
const group = (id: string, name: string): ProjectGroup => ({ id, name, createdAt: 0 });

describe('ticketLine (FR-6)', () => {
  const line = (over: Partial<CohorteTicketRow>) => ticketLine(ticket('a', over));

  it.each<[Partial<CohorteTicketRow>, string, 'attention' | 'danger']>([
    [{ ask: 'validate' }, 'Cohorte · to validate', 'attention'],
    [{ ask: 'checkpoint', checkpoint: 1 }, 'Cohorte · the plan is ready for you', 'attention'],
    [{ ask: 'checkpoint', checkpoint: 2 }, 'Cohorte · checkpoint 2', 'attention'],
    [{ ask: 'checkpoint', checkpoint: 3 }, 'Cohorte · ready to ship', 'attention'],
    [{ ask: 'checkpoint' }, 'Cohorte · checkpoint', 'attention'],
    [{ ask: 'question' }, 'Cohorte · asks a question', 'attention'],
    [{ ask: 'permission' }, 'Cohorte · an agent asks for a permission', 'attention'],
    [{ ask: 'lead' }, 'Cohorte · the lead waits for your reply', 'attention'],
    [{ ask: 'failed' }, 'Cohorte · failed', 'danger'],
    [{ ask: 'lost' }, 'Cohorte · lost, nobody is driving it', 'danger'],
    [{ ask: undefined }, 'Cohorte · waits for you', 'attention'],
  ])('says %o', (over, text, tone) => {
    expect(line(over)).toEqual({ text, tone });
  });

  it.each<CohorteAsk | undefined>(['validate', 'question', 'lead', 'failed', 'lost', 'checkpoint', undefined])('adds the detail after %s', (ask) => {
    expect(line({ ask, detail: 'why' }).text).toMatch(/ · why$/);
  });

  it('adds the detail at checkpoint 2', () => {
    expect(line({ ask: 'checkpoint', checkpoint: 2, detail: 'does not converge' }).text).toBe('Cohorte · checkpoint 2 · does not converge');
  });

  it.each([1, 3] as const)('keeps the words of checkpoint %i fixed', (checkpoint) => {
    expect(line({ ask: 'checkpoint', checkpoint, detail: 'why' }).text).not.toContain('why');
  });
});

describe('ticketTooltip (FR-5)', () => {
  it('gives the title, the key else the id, and the project', () => {
    expect(ticketTooltip(ticket('a', { key: 'FRAN-1' }), 'orbit')).toBe('Ticket a · FRAN-1 · orbit');
    expect(ticketTooltip(ticket('a'), null)).toBe('Ticket a · a');
  });
});

describe('filterTickets (FR-10)', () => {
  const tickets = [ticket('retry', { title: 'Export CSV', key: 'ORB-1' }), ticket('billing', { title: 'Remind patients' })];
  const ids = (q: string | null) => filterTickets(tickets, q).map((t) => (isTalk(t) ? t.runId : t.id));

  it('matches the title, the key or the id, whatever the case', () => {
    expect(ids('csv')).toEqual(['retry']);
    expect(ids('orb-1')).toEqual(['retry']);
    expect(ids('BILL')).toEqual(['billing']);
    expect(ids('nothing')).toEqual([]);
  });

  it('keeps everything with no query', () => {
    expect(ids(null)).toEqual(['retry', 'billing']);
    expect(ids('')).toEqual(['retry', 'billing']);
  });
});

describe('withWaitingTickets', () => {
  it('leaves the nodes as they are with no ticket', () => {
    const nodes = groupSessionsByState([session('a', 'idle')]);
    expect(withWaitingTickets(nodes, [])).toBe(nodes);
  });

  it('adds the tickets to NEEDS YOU after its sessions, and counts them', () => {
    const nodes = withWaitingTickets(groupSessionsByState([session('s', 'awaiting_approval'), session('r', 'running')]), [ticket('a'), ticket('b')]);
    expect(nodes.map((n) => n.state)).toEqual(['attention', 'running']);
    expect(nodes[0].count).toBe(3);
    expect(rosterCursorRows(nodes).map((r) => r.id)).toEqual(['s', 'cohorte:p1/a', 'cohorte:p1/b', 'r']);
  });

  it('creates the group first when it holds only tickets', () => {
    const nodes = withWaitingTickets(groupSessionsByState([session('r', 'running')]), [ticket('a')]);
    expect(nodes.map((n) => n.state)).toEqual(['attention', 'running']);
    expect(nodes[0]).toMatchObject({ key: 'state:attention', label: 'needs you', count: 1, sessions: [] });
  });

  it('carries the ticket on its cursor row, which opens no session', () => {
    const [first] = rosterCursorRows(withWaitingTickets([], [ticket('a')]));
    expect(first).toMatchObject({ session: null, fold: null, ticket: { id: 'a' } });
  });

  it('hides tickets from the cursor and the sessions list under a folded band', () => {
    const nodes = withWaitingTickets(groupSessionsByState([session('r', 'running')]), [ticket('a')]);
    expect(rosterCursorRows(nodes, new Set(['state:attention'])).map((r) => r.id)).toEqual(['r']);
    expect(flattenStateGroups(nodes).map((s) => s.id)).toEqual(['r']);
  });
});

describe('tickets in group tiers (FR-3)', () => {
  const projects = [project('p1', 'g1'), project('p2', 'g2')];
  const groups = [group('g1', 'alpha'), group('g2', 'beta')];
  const tiered = (sessions: SessionMeta[], tickets: CohorteTicketRow[]) =>
    withGroupTiers(withWaitingTickets(groupSessionsByState(sessions), tickets), projects, groups);

  it('a ticket alone in a second group makes two tiers, each after its own sessions', () => {
    const nodes = tiered([session('s', 'awaiting_input', 'p1')], [ticket('a', { projectId: 'p2' }), ticket('b')]);
    expect(nodes[0].tiers?.map((t) => [t.label, t.sessions.map((s) => s.id), t.tickets?.map((x) => (isTalk(x) ? x.runId : x.id))])).toEqual([
      ['alpha', ['s'], ['b']],
      ['beta', [], ['a']],
    ]);
    expect(rosterCursorRows(nodes).map((r) => r.id)).toEqual(['s', 'cohorte:p1/b', 'cohorte:p2/a']);
  });

  it('stays flat when tickets and sessions share one group', () => {
    expect(tiered([session('s', 'awaiting_input', 'p1')], [ticket('a')])[0].tiers).toBeNull();
  });

  it('hides a folded tier’s tickets from the cursor', () => {
    const nodes = tiered([], [ticket('a'), ticket('b', { projectId: 'p2' })]);
    const folded = nodes[0].tiers![0].key;
    expect(rosterCursorRows(nodes, new Set(), new Set([folded])).map((r) => r.id)).toEqual(['cohorte:p2/b']);
  });
});

describe('the pulse (FR-4)', () => {
  it('adds the tickets to the needs you figure only', () => {
    const nodes = groupSessionsByState([session('s', 'awaiting_input'), session('i', 'idle')]);
    const counts = Object.fromEntries(fleetPulse(nodes, {}, [ticket('a'), ticket('b')]).map((s) => [s.key, s.count]));
    expect(counts).toEqual({ attention: 3, running: 0, fresh: 0, idle: 1 });
  });
});
