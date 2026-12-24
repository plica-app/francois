// PLIC-31 V6-1 — one key press answers one request at most, and only the one in front of the person.

import { describe, expect, it, vi } from 'vitest';
import { routeAskKey, type AskKeyCard, type AskKeyContext } from './ask-keys';
import { ASK_ARM_MS } from './ask-sight';

const NOW = 100_000;
const seenAt = (since: number) => ({ since, trail: [{ at: since, top: 0, left: 0 }] });
const card = (blockId: string, over: Partial<AskKeyCard> = {}) => {
  const run = vi.fn();
  const c: AskKeyCard = { sessionId: 's', blockId, sight: () => seenAt(0), act: (key) => (key === '1' || key === '2' ? run : null), ...over };
  return { c, run };
};
const ctx = (over: Partial<AskKeyContext> = {}): AskKeyContext => ({ key: '1', repeat: false, sessionId: 's', pending: [], changedAt: 0, now: NOW, ...over });
/** What the listener does with the verdict; true when the key was taken. */
const press = (cards: AskKeyCard[], c: AskKeyContext) => {
  const verdict = routeAskKey(cards, c);
  verdict?.run?.();
  return verdict !== null;
};

describe('a key that answers a request', () => {
  it('answers the one request on screen', () => {
    const a = card('a');
    expect(press([a.c], ctx({ pending: ['a'] }))).toBe(true);
    expect(a.run).toHaveBeenCalledTimes(1);
  });

  it.each(['1', '2'])('two cards, one press of %s: nothing is answered', (key) => {
    const [a, b] = [card('a'), card('b')];
    expect(press([a.c, b.c], ctx({ key, pending: ['a', 'b'] }))).toBe(true);
    expect(a.run).not.toHaveBeenCalled();
    expect(b.run).not.toHaveBeenCalled();
  });

  it('a question and a command together: neither is answered', () => {
    const [q, p] = [card('question'), card('command')];
    press([q.c, p.c], ctx({ pending: ['question', 'command'] }));
    expect(q.run).not.toHaveBeenCalled();
    expect(p.run).not.toHaveBeenCalled();
  });

  it('counts a request that has no card on screen', () => {
    const a = card('a');
    press([a.c], ctx({ pending: ['a', 'scrolled-out-of-the-window'] }));
    expect(a.run).not.toHaveBeenCalled();
  });

  it('a card that is not on screen is not answered, and the key goes on its way', () => {
    const a = card('a', { sight: () => null });
    expect(press([a.c], ctx({ pending: ['a'] }))).toBe(false);
    expect(a.run).not.toHaveBeenCalled();
  });

  it('a key held down answers nothing, but does not leak to the app either', () => {
    const a = card('a');
    expect(press([a.c], ctx({ repeat: true }))).toBe(true);
    expect(a.run).not.toHaveBeenCalled();
  });

  it('a card that has just arrived, or a screen that has just changed, is not answered', () => {
    const fresh = card('a', { sight: () => seenAt(NOW - ASK_ARM_MS + 1) });
    press([fresh.c], ctx());
    expect(fresh.run).not.toHaveBeenCalled();
    const a = card('a');
    press([a.c], ctx({ changedAt: NOW - 1 }));
    expect(a.run).not.toHaveBeenCalled();
  });

  it('the same request shown twice is one request: the copy on screen answers, once', () => {
    const [hidden, shown] = [card('a', { sight: () => null }), card('a')];
    press([hidden.c, shown.c], ctx({ pending: ['a'] }));
    expect(hidden.run).not.toHaveBeenCalled();
    expect(shown.run).toHaveBeenCalledTimes(1);
    const twin = card('a');
    press([shown.c, twin.c], ctx({ pending: ['a'] }));
    expect(shown.run.mock.calls.length + twin.run.mock.calls.length).toBe(2);
  });

  it('another session’s card is left alone, and so is a key no card uses', () => {
    const other = card('a', { sessionId: 'other' });
    expect(press([other.c], ctx())).toBe(false);
    const a = card('b');
    expect(press([a.c], ctx({ key: 'x' }))).toBe(false);
  });
});

describe('the cards themselves', () => {
  it('install no key listener of their own: two cards would then both hear one press', async () => {
    const sources = import.meta.glob<string>(['../features/permissions/*.tsx', '../features/questions/*.tsx'], { query: '?raw', import: 'default', eager: true });
    expect(Object.keys(sources).some((f) => f.endsWith('/PermissionCard.tsx'))).toBe(true);
    for (const [file, source] of Object.entries(sources)) {
      if (/(PermissionCard|QuestionCard)\.tsx$/.test(file)) expect(source, file).not.toMatch(/addEventListener\(\s*['"]key/);
    }
  });
});
