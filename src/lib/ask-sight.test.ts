// PLIC-31 V6-1, V6-3, V6-6 — what a person has really had in front of them before an answer counts.

import { describe, expect, it } from 'vitest';
import { ASK_ARM_MS, ASK_STILL_MS, isArmed, isStill, nextRegion, nextSight, regionNote, type Region, type RegionMeasure } from './ask-sight';

const at = (top: number, left = 0) => ({ top, left });

describe('an Allow is armed a short while after its request arrived on screen', () => {
  it('counts from the first moment it was visible, and starts again when it was hidden', () => {
    let s = nextSight(null, null, 0);
    expect(isArmed(s, 0, 10_000)).toBe(false);
    s = nextSight(s, at(10), 10_000);
    expect(isArmed(s, 0, 10_000 + ASK_ARM_MS - 1)).toBe(false);
    expect(isArmed(s, 0, 10_000 + ASK_ARM_MS)).toBe(true);
    s = nextSight(nextSight(s, null, 20_000), at(10), 20_100);
    expect(isArmed(s, 0, 20_200)).toBe(false);
  });

  it('starts again when nobody looked for a while: the window may have been stuck, nothing drawn', () => {
    const s = nextSight(nextSight(null, at(10), 0), at(10), 5000);
    expect(isArmed(s, 0, 5000)).toBe(false);
  });

  it('starts again when any request arrived or was settled: the screen may have moved', () => {
    const s = nextSight(null, at(10), 0);
    expect(isArmed(s, 5000, 5000 + ASK_ARM_MS - 1)).toBe(false);
    expect(isArmed(s, 5000, 5000 + ASK_ARM_MS)).toBe(true);
  });

  it('refuses a click on a button that has just slid under the pointer', () => {
    let s = nextSight(null, at(100), 0);
    s = nextSight(s, at(400), 5000);
    expect(isStill(s, 5000 + ASK_STILL_MS - 1)).toBe(false);
    s = nextSight(s, at(400), 5000 + ASK_STILL_MS + 1);
    expect(isStill(s, 5000 + ASK_STILL_MS + 1)).toBe(true);
  });

  it('tolerates a transcript that grows line by line', () => {
    let s = nextSight(null, at(400), 0);
    for (let t = 100; t <= 3000; t += 100) s = nextSight(s, at(400 - t / 20), t);
    expect(isStill(s, 3000)).toBe(true);
  });
});

/** Its whole box on screen, unless `shown` says less. */
const box = (over: Partial<RegionMeasure> = {}): RegionMeasure => {
  const m = { top: 0, left: 0, scrollTop: 0, clientHeight: 100, scrollHeight: 100, clientWidth: 300, scrollWidth: 300, lineHeight: 20, ...over };
  return { ...m, shown: over.shown ?? [{ from: m.scrollTop, to: m.scrollTop + m.clientHeight }] };
};
/** One look every 100 ms, as the app does; `rest` repeats the first look for as long as it says. */
const looks = (measures: Partial<RegionMeasure>[], from: { region: Region | null; at: number } = { region: null, at: 0 }) =>
  measures.reduce<{ region: Region | null; at: number }>((s, m) => ({ region: nextRegion(s.region, box(m), s.at + 100), at: s.at + 100 }), from);
const rest = (ms: number, m: Partial<RegionMeasure> = {}) => Array.from({ length: ms / 100 + 1 }, () => m);
/** The first look, then the wait. */
const SETTLE = ASK_ARM_MS + 100;
/** Opened, left alone for the wait, then scrolled inside. */
const scrolled = (scrollHeight: number, tops: number[]) =>
  looks([...rest(SETTLE, { scrollHeight }), ...tops.map((scrollTop) => ({ scrollHeight, scrollTop }))]).region!;

describe('a block of a request counts once every line of it was on screen, its box standing still', () => {
  it('after the wait when it fits, never before', () => {
    expect(looks(rest(SETTLE - 100)).region!.seen).toBe(false);
    expect(looks(rest(SETTLE)).region).toMatchObject({ seen: true, below: 0 });
  });

  it('never when it has no height: an inline element measures as nothing', () => {
    expect(looks(rest(3000, { clientHeight: 0, scrollHeight: 0 })).region!.seen).toBe(false);
  });

  it('not while its end is under the fold, however few lines it has', () => {
    const r = looks(rest(3000, { scrollHeight: 255 })).region;
    expect(r).toMatchObject({ seen: false, scrolls: true, below: 8 });
    expect(regionNote(r)).toBe('8 more lines hidden below — scroll to read them all');
  });

  it('once it was scrolled through, and it stays read when scrolled back or away', () => {
    const r = scrolled(200, [50, 100, 100]);
    expect(r.seen).toBe(true);
    const back = nextRegion(r, box({ scrollHeight: 200, top: -500, shown: [] }), 1e6);
    expect(back.seen).toBe(true);
    expect(regionNote(back)).toContain('5 more lines');
  });

  // PLIC-31 V7-2: the End key, on a command whose middle line is the one that matters.
  it('not when it jumped to its end: the middle was never shown, and the block says so', () => {
    const r = scrolled(6000, [5900, 5900, 5900]);
    expect(r.seen).toBe(false);
    expect(regionNote(r)).toBe('290 lines were not on screen long enough — scroll back up to read them');
    // Nor when the jump is drawn: what flies past was not there at two looks running.
    expect(scrolled(6000, [1500, 3000, 4500, 5900, 5900]).seen).toBe(false);
  });

  it('once the missing part was read too, in any order', () => {
    const up = Array.from({ length: 119 }, (_, i) => 5900 - i * 50);
    expect(scrolled(6000, [5900, ...up]).seen).toBe(true);
  });

  it('not when a part of it was off screen or covered, nor when it is cut on the side', () => {
    for (const shown of [[{ from: 30, to: 100 }], [{ from: 0, to: 70 }], [{ from: 0, to: 40 }, { from: 60, to: 100 }], []]) {
      expect(looks(rest(3000, { shown })).region!.seen).toBe(false);
    }
    const side = looks(rest(3000, { scrollWidth: 900 })).region;
    expect(side!.seen).toBe(false);
    expect(regionNote(side)).toContain('cut on the side');
  });

  it('starts again when a resize lays it out anew', () => {
    const s = looks(rest(SETTLE));
    expect(looks([{ clientWidth: 120, scrollWidth: 120 }], s).region!.seen).toBe(false);
  });
});

// PLIC-31 V8-1: the card is laid out in sight, and the conversation then goes to its end.
describe('what the conversation scrolled past does not count', () => {
  const gone = { top: -400, shown: [] };

  it('when it jumps before anything is drawn', () => {
    expect(looks([{}, ...rest(3000, gone)]).region!.seen).toBe(false);
  });

  it('when it glides there, the block being in sight at several looks', () => {
    expect(looks([{ top: 300 }, { top: 220 }, { top: 120 }, { top: 40 }, ...rest(3000, gone)]).region!.seen).toBe(false);
    // However slowly: a box that moves all the time is not one that stands still.
    expect(looks(Array.from({ length: 30 }, (_, i) => ({ top: 600 - i * 20 }))).region!.seen).toBe(false);
  });

  it('when it was in sight for less than the wait', () => {
    expect(looks([...rest(SETTLE - 100), ...rest(3000, gone)]).region!.seen).toBe(false);
  });

  it('when the wait is broken: hidden for one look, or nobody looked for a while', () => {
    expect(looks([...rest(500), { shown: [] }, ...rest(500)]).region!.seen).toBe(false);
    const s = looks(rest(300));
    expect(nextRegion(s.region, box(), s.at + 5000).seen).toBe(false);
  });

  it('only the part that stayed in sight counts, and the rest adds up', () => {
    const top = { top: -60, shown: [{ from: 60, to: 100 }] };
    const s = looks(rest(SETTLE, top));
    expect(s.region!.read).toEqual([{ from: 60, to: 100 }]);
    expect(looks(rest(SETTLE), s).region!.seen).toBe(true);
  });

  it('a conversation that grows by a line does not stop the reading', () => {
    expect(looks(Array.from({ length: 12 }, (_, i) => ({ top: 300 - i * 3 }))).region!.seen).toBe(true);
  });
});
