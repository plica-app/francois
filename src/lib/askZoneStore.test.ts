// PLIC-31 — one request at a time, the first one first, and nothing that arrives takes its place.

import { beforeEach, describe, expect, it } from 'vitest';
import type { PermissionAsk, SessionMeta } from '../../contract/common';
import { LOST_MS, nextShown, pickItem, useAskZone, zoneItems, type ZoneShown } from './askZoneStore';
import { observeRequestEvent } from './request-replies';

const meta = (id: string) => ({ id, agentRuntime: 'claude-code', status: 'awaiting_approval' }) as SessionMeta;
const ask = { toolName: 'Bash' } as PermissionAsk;
const questions = [{ question: 'q', header: 'h', multiSelect: false, options: [] }];
let n = 0;
/** A session where the given requests arrived, in that order; `?` starts the name of a question. */
function parked(ids: string[], unseen: string[] = []) {
  const m = meta(`s${n++}`);
  for (const blockId of ids) {
    observeRequestEvent(blockId[0] === '?' ? { type: 'question.asked', sessionId: m.id, blockId, questions } : { type: 'permission.asked', sessionId: m.id, blockId, ask }, m);
  }
  const all = [...ids, ...unseen];
  return {
    id: m.id,
    meta: m,
    s: {
      sessions: [m],
      pendingAsks: new Map([[m.id, all.filter((i) => i[0] !== '?').map((blockId) => ({ blockId, ask }))]]),
      pendingQuestions: new Map([[m.id, all.filter((i) => i[0] === '?').map((blockId) => ({ blockId, text: 'q', questions }))]]),
    },
  };
}
const ids = (items: { id: string }[]) => items.map((i) => i.id);

describe('what waits', () => {
  it('is in the order it came, approvals and questions together, the plan last', () => {
    const p = parked(['a', '?b', 'c']);
    expect(ids(zoneItems(p.s, p.id, 'plan'))).toEqual(['a', '?b', 'c', 'plan']);
  });

  it('starts with what was there before the window', () => {
    const p = parked(['a'], ['old']);
    expect(ids(zoneItems(p.s, p.id, undefined))).toEqual(['old', 'a']);
  });

  it('leaves out what was answered, and a question whose choices are not known', () => {
    const p = parked(['a', 'b', '?c']);
    observeRequestEvent({ type: 'permission.resolved', sessionId: p.id, blockId: 'a', state: 'allowed' }, p.meta);
    p.s.pendingQuestions = new Map([[p.id, [{ blockId: '?c', text: 'q' } as never]]]);
    expect(ids(zoneItems(p.s, p.id, undefined))).toEqual(['b']);
  });

  it('is nothing without a session', () => {
    expect(zoneItems(parked(['a']).s, null, undefined)).toEqual([]);
  });
});

describe('the one shown', () => {
  beforeEach(() => useAskZone.setState({ target: null, later: new Set(), heldPlans: new Set() }));
  const state = () => useAskZone.getState();
  const items = () => zoneItems(p.s, p.id, undefined);
  let p: ReturnType<typeof parked>;
  beforeEach(() => {
    p = parked(['a', 'b'], []);
  });

  it('is the oldest, and stays while others come, even one that sorts before it', () => {
    expect(pickItem(items(), state(), null, false)?.id).toBe('a');
    const more = parked(['b'], ['older']);
    expect(pickItem(zoneItems(more.s, more.id, undefined), state(), 'b', false)?.id).toBe('b');
  });

  it('is the one the person asked for, once: then it stays like any other', () => {
    state().openAsk(p.id, 'b');
    expect(pickItem(items(), state(), 'a', true)?.id).toBe('b');
    expect(pickItem(items(), state(), 'a', false)?.id).toBe('a');
  });

  it('put off, leaves its place to the next, and comes back when asked for', () => {
    state().postpone('a');
    expect(pickItem(items(), state(), 'a', false)?.id).toBe('b');
    state().postpone('b');
    expect(pickItem(items(), state(), 'b', false)).toBeNull();
    state().openAsk(p.id, 'a');
    expect(pickItem(items(), state(), null, true)?.id).toBe('a');
  });
});

describe('a request that takes the place of another (V10-1)', () => {
  const start: ZoneShown = { id: null, replaces: false, lostAt: null };
  /** `[id, at]` in turn; those of `gone` left without the person's answer. */
  const play = (steps: [string | null, number][], gone: string[]) => steps.reduce((s, [id, at]) => nextShown(s, id, at, (x) => gone.includes(x)), start);

  it('is known at once, and through an empty zone', () => {
    expect(play([['a', 0], ['b', 100]], ['a']).replaces).toBe(true);
    expect(play([['a', 0], [null, 100], ['b', 115]], ['a']).replaces).toBe(true);
    expect(play([['a', 0], ['b', 100], ['b', 5000]], ['a']).replaces).toBe(true);
  });

  it('is not one that comes first, after an answer, or much later', () => {
    expect(play([['a', 0]], []).replaces).toBe(false);
    expect(play([['a', 0], ['b', 100]], []).replaces).toBe(false);
    expect(play([['a', 0], [null, 100], ['b', 115]], []).replaces).toBe(false);
    expect(play([['a', 0], [null, 100], ['b', 100 + LOST_MS]], ['a']).replaces).toBe(false);
  });

  it('ends with the next answer', () => {
    expect(play([['a', 0], ['b', 100], ['c', 200]], ['a']).replaces).toBe(false);
  });
});
