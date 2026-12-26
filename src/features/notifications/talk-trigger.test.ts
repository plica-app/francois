// FR-4 — a conversation that starts waiting notifies once, by the rules of a ticket.
import { describe, expect, it } from 'vitest';
import type { CohorteSnapshot, CohorteTalk, CohorteTalkState } from '../../../contract/cohorte-tickets';
import { deriveTalkTriggers, type TalkDeriveState } from './talk-trigger';

const talk = (state: CohorteTalkState, over: Partial<CohorteTalk> = {}): CohorteTalk => ({
  runId: 'r1',
  projectId: 'p1',
  title: 'Break slots',
  need: 'x',
  state,
  since: 100,
  questions: [],
  tickets: [],
  ...over,
});

interface Spec {
  source?: number;
  read?: 'ready' | 'loading';
  talks?: boolean;
  planned?: boolean;
}

const snap = (talks: CohorteTalk[], { source = 1, read = 'ready', talks: has = true, planned = true }: Spec = {}): CohorteSnapshot => ({
  planned,
  projects: [{ projectId: 'p1', read, revision: 1, source, talks: has }],
  tickets: [],
  talks,
  epics: [],
});

const fresh = (): TalkDeriveState => new Map();

describe('deriveTalkTriggers', () => {
  it('the first read is silent', () => {
    const state = fresh();
    expect(deriveTalkTriggers(snap([talk('asks')]), state)).toEqual([]);
    expect(deriveTalkTriggers(snap([talk('asks')]), state)).toEqual([]);
  });

  it('entering a waiting state notifies, carrying project, run, title and state', () => {
    const state = fresh();
    deriveTalkTriggers(snap([talk('writing')]), state);
    expect(deriveTalkTriggers(snap([talk('asks', { since: 200 })]), state)).toEqual([
      { class: 'attention', kind: 'talk', projectId: 'p1', runId: 'r1', title: 'Break slots', state: 'asks' },
    ]);
  });

  it('a change of waiting state or a later since notifies; the same one does not', () => {
    const state = fresh();
    deriveTalkTriggers(snap([talk('asks')]), state);
    expect(deriveTalkTriggers(snap([talk('lost')]), state)).toHaveLength(1);
    expect(deriveTalkTriggers(snap([talk('lost')]), state)).toEqual([]);
    expect(deriveTalkTriggers(snap([talk('lost', { since: 300 })]), state)).toHaveLength(1);
    expect(deriveTalkTriggers(snap([talk('lost', { since: undefined })]), state)).toEqual([]);
    expect(deriveTalkTriggers(snap([talk('lost', { since: 300 })]), state)).toEqual([]);
  });

  it('writing and filed never notify', () => {
    const state = fresh();
    deriveTalkTriggers(snap([]), state);
    expect(deriveTalkTriggers(snap([talk('writing'), talk('filed', { runId: 'r2' })]), state)).toEqual([]);
  });

  it('a change of source is silent', () => {
    const state = fresh();
    deriveTalkTriggers(snap([]), state);
    expect(deriveTalkTriggers(snap([talk('asks')], { source: 2 }), state)).toEqual([]);
  });

  it('a project that could not publish conversations starts silently', () => {
    const state = fresh();
    deriveTalkTriggers(snap([], { talks: false }), state);
    expect(deriveTalkTriggers(snap([talk('asks')]), state)).toEqual([]);
  });

  it('an unplanned snapshot and a loading project change nothing', () => {
    const state = fresh();
    deriveTalkTriggers(snap([]), state);
    expect(deriveTalkTriggers(snap([talk('asks')], { planned: false }), state)).toEqual([]);
    expect(deriveTalkTriggers(snap([], { read: 'loading' }), state)).toEqual([]);
    expect(deriveTalkTriggers(snap([talk('asks')]), state)).toHaveLength(1);
  });
});
