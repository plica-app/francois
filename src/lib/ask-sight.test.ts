// PLIC-31 V6-1, V6-3, V6-6 — what a person has really had in front of them before an answer counts.

import { describe, expect, it } from 'vitest';
import { ASK_ARM_MS, ASK_STILL_MS, isArmed, isStill, nextRegion, nextSight, regionNote, type RegionMeasure } from './ask-sight';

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

const box = (over: Partial<RegionMeasure> = {}): RegionMeasure => ({
  scrollTop: 0, clientHeight: 100, scrollHeight: 100, clientWidth: 300, scrollWidth: 300, lineHeight: 20, topVisible: true, endVisible: true, ...over,
});

describe('a block of a request is read once its first and its last line were on screen', () => {
  it('at once when it fits', () => {
    expect(nextRegion(null, box())).toMatchObject({ seen: true, below: 0 });
  });

  it('not while its end is under the fold, however few lines it has', () => {
    const r = nextRegion(null, box({ scrollHeight: 255 }));
    expect(r).toMatchObject({ seen: false, scrolls: true, below: 8 });
    expect(regionNote(r)).toBe('8 more lines hidden below — scroll to read them all');
  });

  it('once it was scrolled to its end, and it stays read when scrolled back', () => {
    let r = nextRegion(null, box({ scrollHeight: 200 }));
    r = nextRegion(r, box({ scrollHeight: 200, scrollTop: 100 }));
    expect(r.seen).toBe(true);
    r = nextRegion(r, box({ scrollHeight: 200 }));
    expect(r.seen).toBe(true);
    expect(regionNote(r)).toContain('5 more lines');
  });

  it('not when its top was never on screen, nor when it is cut on the side', () => {
    expect(nextRegion(null, box({ topVisible: false })).seen).toBe(false);
    expect(nextRegion(null, box({ endVisible: false })).seen).toBe(false);
    const side = nextRegion(null, box({ scrollWidth: 900 }));
    expect(side.seen).toBe(false);
    expect(regionNote(side)).toContain('cut on the side');
  });

  it('starts again when a resize lays it out anew', () => {
    const r = nextRegion(null, box());
    expect(nextRegion(r, box({ clientWidth: 120, scrollWidth: 120, scrollHeight: 260 })).seen).toBe(false);
  });
});
