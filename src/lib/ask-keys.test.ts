// PLIC-31 V6-1 — one key press answers one request at most, and only the one of the zone on screen.

import { describe, expect, it, vi } from 'vitest';
import { routeAskKey, type AskKeyZone } from './ask-keys';

const zone = (over: Partial<AskKeyZone> = {}) => {
  const run = vi.fn();
  const z: AskKeyZone = { inSight: () => true, act: (key) => (key === '1' || key === '2' ? run : null), ...over };
  return { z, run };
};
/** What the listener does with the verdict; true when the key was taken. */
const press = (z: AskKeyZone | null, key = '1', repeat = false) => {
  const verdict = routeAskKey(z, { key, repeat });
  verdict?.run?.();
  return verdict !== null;
};

describe('a key that answers a request', () => {
  it.each(['1', '2'])('%s goes to the zone, once', (key) => {
    const { z, run } = zone();
    expect(press(z, key)).toBe(true);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it('goes on its way when the zone is not in sight, or is none', () => {
    const { z, run } = zone({ inSight: () => false });
    expect(press(z)).toBe(false);
    expect(press(null)).toBe(false);
    expect(run).not.toHaveBeenCalled();
  });

  it('a key held down answers nothing, but does not leak to the app either', () => {
    const { z, run } = zone();
    expect(press(z, '1', true)).toBe(true);
    expect(run).not.toHaveBeenCalled();
  });

  it('a key the zone does not use is left alone', () => {
    expect(press(zone().z, 'x')).toBe(false);
  });
});

describe('the cards themselves', () => {
  it('install no key listener of their own: two of them would then both hear one press', () => {
    const sources = import.meta.glob<string>(['../features/permissions/Permission{Card,Zone}.tsx', '../features/questions/Question{Card,Zone}.tsx', '../features/orchestrator/PlanZone.tsx', '../ui/AskFrame.tsx'], { query: '?raw', import: 'default', eager: true });
    expect(Object.keys(sources)).toHaveLength(6);
    for (const [file, source] of Object.entries(sources)) expect(source, file).not.toMatch(/addEventListener\(\s*['"]key/);
  });
});
