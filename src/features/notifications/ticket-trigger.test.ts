// notify-me-when-a-cohorte-ticket-starts-waiting-f FR-1..FR-4 — the pure derivation of
// "a ticket starts waiting for me", and the banner words of the contract (§5).

import { describe, expect, it } from 'vitest';
import type {
  CohorteAsk,
  CohorteCheckpoint,
  CohorteEpicRow,
  CohorteSnapshot,
  CohorteTicketRow,
} from '../../../contract/cohorte-tickets';
import { notificationBody, ticketReason } from '../../../contract/notifications';
import type { NotifyTrigger } from '../../../contract/notifications';
import { deriveTicketTriggers, type TicketDeriveState } from './ticket-trigger';

const row = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({
  id,
  projectId: 'p1',
  title: `title ${id}`,
  lane: 'needsYou',
  ask: 'validate',
  state: 'x',
  ...over,
});

interface ProjectSpec {
  id?: string;
  read?: CohorteSnapshot['projects'][number]['read'];
  source?: number;
}

const snap = (tickets: CohorteTicketRow[], projects: ProjectSpec[] = [{}], planned = true): CohorteSnapshot => ({
  planned,
  projects: projects.map((p) => ({ projectId: p.id ?? 'p1', read: p.read ?? 'ready', revision: 1, source: p.source ?? 1 })),
  tickets,
  talks: [],
  epics: [],
});

const fresh = (): TicketDeriveState => new Map();
const ids = (triggers: NotifyTrigger[]) => triggers.map((t) => (t.kind === 'ticket' ? t.ticketId : t.kind));

describe('deriveTicketTriggers', () => {
  it('FR-2: the first read remembers the waiting tickets and fires nothing', () => {
    const state = fresh();
    expect(deriveTicketTriggers(snap([row('a')]), state)).toEqual([]);
    expect(deriveTicketTriggers(snap([row('a')]), state)).toEqual([]);
  });

  it('FR-3.1: a ticket that starts waiting fires, carrying its project, id, title, ask and checkpoint', () => {
    const state = fresh();
    deriveTicketTriggers(snap([]), state);
    expect(deriveTicketTriggers(snap([row('a', { ask: 'checkpoint', checkpoint: 2 })]), state)).toEqual([
      { class: 'attention', kind: 'ticket', projectId: 'p1', ticketId: 'a', title: 'title a', ask: 'checkpoint', checkpoint: 2 },
    ]);
  });

  it('FR-1: every ask notifies, one to validate included; other lanes never do', () => {
    const state = fresh();
    deriveTicketTriggers(snap([]), state);
    const asks: CohorteAsk[] = ['validate', 'checkpoint', 'question', 'permission', 'lead', 'failed', 'lost'];
    const others = (['running', 'readyToMerge', 'backlog', 'done', 'unknown'] as const).map((lane) =>
      row(lane, { lane, ask: undefined }),
    );
    expect(ids(deriveTicketTriggers(snap([...asks.map((ask) => row(ask, { ask })), ...others]), state))).toEqual(asks);
  });

  it('FR-3.2: a changed ask fires', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a', { ask: 'question' })]), state);
    expect(ids(deriveTicketTriggers(snap([row('a', { ask: 'failed' })]), state))).toEqual(['a']);
  });

  it('FR-3.3: a changed checkpoint number fires only when both are known', () => {
    const state = fresh();
    const at = (checkpoint?: CohorteCheckpoint) => snap([row('a', { ask: 'checkpoint', checkpoint })]);
    deriveTicketTriggers(at(undefined), state);
    expect(deriveTicketTriggers(at(1), state)).toEqual([]);
    expect(ids(deriveTicketTriggers(at(2), state))).toEqual(['a']);
  });

  it('FR-3: a number that goes missing does not erase the remembered one', () => {
    const state = fresh();
    const at = (checkpoint?: CohorteCheckpoint) => snap([row('a', { ask: 'checkpoint', checkpoint })]);
    deriveTicketTriggers(at(1), state);
    deriveTicketTriggers(at(undefined), state);
    expect(deriveTicketTriggers(at(1), state)).toEqual([]);
    deriveTicketTriggers(at(undefined), state);
    expect(ids(deriveTicketTriggers(at(2), state))).toEqual(['a']);
  });

  it('FR-3.4: a later question fires, an unchanged, earlier or unknown date does not', () => {
    const state = fresh();
    const at = (waitingSince?: number) => snap([row('a', { ask: 'question', waitingSince })]);
    deriveTicketTriggers(at(100), state);
    expect(deriveTicketTriggers(at(100), state)).toEqual([]);
    expect(deriveTicketTriggers(at(undefined), state)).toEqual([]);
    // the date that went missing is still remembered
    expect(ids(deriveTicketTriggers(at(200), state))).toEqual(['a']);
    expect(deriveTicketTriggers(at(150), state)).toEqual([]);
  });

  it('FR-3.4: a first known date after none fires nothing; a later date on another ask fires nothing', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('q', { ask: 'question' }), row('f', { ask: 'failed', waitingSince: 1 })]), state);
    expect(
      deriveTicketTriggers(
        snap([row('q', { ask: 'question', waitingSince: 5 }), row('f', { ask: 'failed', waitingSince: 9 })]),
        state,
      ),
    ).toEqual([]);
  });

  it('FR-3: a new title, reason, key or order fires nothing', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a'), row('b')]), state);
    expect(
      deriveTicketTriggers(snap([row('b', { detail: 'why' }), row('a', { title: 'new', key: 'K-1' })]), state),
    ).toEqual([]);
  });

  it('FR-3: a ticket that stops waiting is forgotten, so it fires again', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a')]), state);
    deriveTicketTriggers(snap([row('a', { lane: 'running', ask: undefined })]), state);
    expect(ids(deriveTicketTriggers(snap([row('a')]), state))).toEqual(['a']);
  });

  it.each(['loading', 'unavailable'] as const)(
    'FR-4: a %s project with the same source keeps its memory and only what began waiting fires',
    (read) => {
      const state = fresh();
      deriveTicketTriggers(snap([row('a')]), state);
      expect(deriveTicketTriggers(snap([], [{ read }]), state)).toEqual([]);
      expect(ids(deriveTicketTriggers(snap([row('a'), row('b')]), state))).toEqual(['b']);
    },
  );

  it('FR-4: a snapshot with planned false is ignored', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a')]), state);
    expect(deriveTicketTriggers(snap([], [], false), state)).toEqual([]);
    expect(deriveTicketTriggers(snap([row('a')]), state)).toEqual([]);
  });

  it('FR-2: a changed source starts from a silent first read, even while the project is unread', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a')]), state);
    expect(deriveTicketTriggers(snap([row('b')], [{ source: 2 }]), state)).toEqual([]);
    deriveTicketTriggers(snap([], [{ read: 'loading', source: 3 }]), state);
    expect(deriveTicketTriggers(snap([row('c')], [{ source: 3 }]), state)).toEqual([]);
    expect(ids(deriveTicketTriggers(snap([row('c'), row('d')], [{ source: 3 }]), state))).toEqual(['d']);
  });

  it('FR-2: a project gone from the snapshot and back is read silently again', () => {
    const state = fresh();
    deriveTicketTriggers(snap([row('a')]), state);
    deriveTicketTriggers(snap([], []), state);
    expect(deriveTicketTriggers(snap([row('a'), row('b')]), state)).toEqual([]);
  });

  it('§6: an epic notifies nothing, appearing or changing its lane and run figures', () => {
    const state = fresh();
    const epic = (over: Partial<CohorteEpicRow> = {}): CohorteEpicRow => ({
      id: 'e1',
      projectId: 'p1',
      title: 'an epic',
      lane: 'backlog',
      state: 'backlog',
      ...over,
    });
    const withEpics = (...epics: CohorteEpicRow[]): CohorteSnapshot => ({ ...snap([]), epics });
    expect(deriveTicketTriggers(withEpics(), state)).toEqual([]);
    expect(deriveTicketTriggers(withEpics(epic()), state)).toEqual([]);
    const run = { running: true, total: 3, merged: 0, active: 1, waiting: 0 };
    expect(deriveTicketTriggers(withEpics(epic({ lane: 'running', state: 'running', run })), state)).toEqual([]);
    const waits = { ...run, merged: 1, active: 0, waiting: 2 };
    expect(deriveTicketTriggers(withEpics(epic({ lane: 'running', state: 'running', run: waits })), state)).toEqual([]);
  });

  it('keeps two projects apart, the same ticket id included', () => {
    const state = fresh();
    const p2 = (over: Partial<CohorteTicketRow> = {}) => row('a', { projectId: 'p2', ...over });
    deriveTicketTriggers(snap([row('a')], [{ id: 'p1' }, { id: 'p2', read: 'loading' }]), state);
    // p2's first ready read is silent while p1 is already known
    expect(deriveTicketTriggers(snap([row('a'), p2()], [{ id: 'p1' }, { id: 'p2' }]), state)).toEqual([]);
    const fired = deriveTicketTriggers(snap([row('a'), p2({ ask: 'failed' })], [{ id: 'p1' }, { id: 'p2' }]), state);
    expect(fired).toMatchObject([{ projectId: 'p2', ticketId: 'a' }]);
  });
});

describe('banner words (§5)', () => {
  it.each<[CohorteAsk, CohorteCheckpoint | undefined, string]>([
    ['validate', undefined, 'needs your validation'],
    ['checkpoint', 1, 'checkpoint 1, the plan is ready'],
    ['checkpoint', 2, 'checkpoint 2, needs your decision'],
    ['checkpoint', 3, 'checkpoint 3, ready to ship'],
    ['checkpoint', undefined, 'waits at a checkpoint'],
    ['question', undefined, 'needs an answer'],
    ['permission', undefined, 'an agent asks for a permission'],
    ['lead', undefined, 'the lead waits for your reply'],
    ['failed', undefined, 'failed'],
    ['lost', undefined, 'lost, nobody is driving it'],
  ])('%s %s reads "%s"', (ask, checkpoint, words) => {
    expect(ticketReason(ask, checkpoint)).toBe(words);
  });

  it('cuts a long title to 80 characters, ellipsis included', () => {
    const t: NotifyTrigger = { class: 'attention', kind: 'ticket', projectId: 'p1', ticketId: 'a', title: '', ask: 'failed' };
    expect(notificationBody('x'.repeat(80), t)).toBe(`${'x'.repeat(80)} · failed`);
    expect(notificationBody('x'.repeat(81), t)).toBe(`${'x'.repeat(79)}… · failed`);
  });
});
