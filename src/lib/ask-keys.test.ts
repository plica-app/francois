// PLIC-31 V6-1, V10-1 — one key press answers one request at most, only the one of the zone on screen,
// and only when the zone has the focus.

import { describe, expect, it, vi } from 'vitest';
import { routeAskKey, type AskKeyZone, type AskPress } from './ask-keys';

const zone = (over: Partial<AskKeyZone> = {}) => {
  const run = vi.fn();
  const z: AskKeyZone = { inSight: () => true, restart: () => {}, act: (key) => (['1', '2', 'Enter'].includes(key) ? run : null), ...over };
  return { z, run };
};
const press = (z: AskKeyZone | null, over: Partial<AskPress> = {}) =>
  routeAskKey(z, { key: '1', repeat: false, modified: false, inZone: true, typing: false, onButton: false, ...over });
const PASSES = { taken: false, run: null, restart: false };

describe('a key pressed in the zone', () => {
  it.each(['1', '2', 'Enter'])('%s answers', (key) => {
    const { z, run } = zone();
    expect(press(z, { key })).toEqual({ taken: true, run, restart: false });
  });

  it('goes on its way when the zone is not in sight, or is none', () => {
    expect(press(zone({ inSight: () => false }).z)).toEqual(PASSES);
    expect(press(null)).toEqual(PASSES);
  });

  it('held down, answers nothing, does not leak to the app, and starts the wait again', () => {
    expect(press(zone().z, { repeat: true })).toEqual({ taken: true, run: null, restart: true });
  });

  it('moves around in it without a new wait: Tab, arrows, a chord, Enter and Space on a button', () => {
    const { z } = zone();
    for (const over of [{ key: 'Tab' }, { key: 'ArrowDown' }, { key: ' ' }, { key: 'Enter', modified: true }, { key: 'Enter', onButton: true }, { key: ' ', onButton: true }]) {
      expect(press(z, over), over.key).toEqual(PASSES);
    }
  });

  it('starts the wait again when it was meant for a text', () => {
    expect(press(zone().z, { key: 'h' })).toEqual({ ...PASSES, restart: true });
  });

  it('is left to the field of the zone when it has the caret', () => {
    expect(press(zone().z, { typing: true })).toEqual(PASSES);
  });
});

describe('a key pressed elsewhere', () => {
  it('answers nothing, is no shortcut of the app either, and starts the wait again', () => {
    expect(press(zone().z, { inZone: false })).toEqual({ taken: true, run: null, restart: true });
  });

  it.each([
    ['typed in a text', { typing: true }],
    ['Enter', { key: 'Enter' }],
    ['a letter', { key: 'x' }],
    ['with Ctrl', { modified: true }],
  ])('goes where it was meant to, and starts the wait again: %s', (_, over) => {
    expect(press(zone().z, { inZone: false, ...over })).toEqual({ ...PASSES, restart: true });
  });

  it.each(['Tab', 'Shift', 'Control'])('%s changes nothing', (key) => {
    expect(press(zone().z, { inZone: false, key })).toEqual(PASSES);
  });
});

describe('the cards themselves', () => {
  it('install no key listener of their own: two of them would then both hear one press', () => {
    const sources = import.meta.glob<string>(['../features/permissions/Permission{Card,Zone}.tsx', '../features/questions/Question{Card,Zone}.tsx', '../features/orchestrator/PlanZone.tsx', '../ui/AskFrame.tsx'], { query: '?raw', import: 'default', eager: true });
    expect(Object.keys(sources)).toHaveLength(6);
    for (const [file, source] of Object.entries(sources)) expect(source, file).not.toMatch(/addEventListener\(\s*['"]key/);
  });
});
