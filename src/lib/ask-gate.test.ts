// PLIC-31 — the one rule of every yes, and that there is only one place that asks it.

import { describe, expect, it } from 'vitest';
import { statusLine } from '../ui/AskFrame';
import { askBar, type AskLook } from './ask-gate';

const seen = { since: 0, spots: [{ top: 0, left: 0 }], at: 1000 };
const look = (over: Partial<AskLook> = {}): AskLook => ({ sight: seen, whole: true, unread: false, ...over });

describe('a yes', () => {
  it('needs the request whole, settled on screen, and read', () => {
    expect(askBar('grant', look(), 1000)).toBeNull();
    expect(askBar('grant', look({ whole: false }), 1000)).toBe('cut');
    expect(askBar('grant', look({ sight: null }), 1000)).toBe('soon');
    expect(askBar('grant', look({ sight: { ...seen, since: 300 } }), 1000)).toBe('soon');
    expect(askBar('grant', look({ unread: true }), 1000)).toBe('unread');
  });

  it('waits 2 s when the request took the place of one that was taken back (V10-1)', () => {
    const at = (now: number) => look({ replaces: true, sight: { ...seen, at: now } });
    expect(askBar('grant', at(1900), 1900)).toBe('soon');
    expect(askBar('refuse', at(1900), 1900)).toBe('soon');
    expect(askBar('grant', at(2000), 2000)).toBeNull();
  });
});

describe('a no', () => {
  it('needs only that the card did not just arrive under the key', () => {
    expect(askBar('refuse', look({ whole: false, unread: true }), 1000)).toBeNull();
    expect(askBar('refuse', look({ sight: null }), 1000)).toBe('soon');
  });
});

describe('what the card says of it', () => {
  it('is what is left to read, or that the window is too small, never a word about the ordinary wait', () => {
    expect(statusLine('soon', [null, null], false, true)).toBeNull();
    expect(statusLine('soon', [null, '4 more lines hidden below'], false, true)).toBe('4 more lines hidden below');
    expect(statusLine('soon', [null], true, true)).toMatch(/make the window larger/);
    expect(statusLine('soon', [null], true, false)).toMatch(/active window/);
    expect(statusLine(null, ['This is the end'], true, true)).toBeNull();
  });
});

describe('one way to a yes', () => {
  const sources = import.meta.glob<string>('../**/*.{ts,tsx}', { query: '?raw', import: 'default', eager: true });
  const files = (re: RegExp) =>
    Object.entries(sources)
      .filter(([file, source]) => !/\.test\.|\/demo\/|\/api\.ts$/.test(file) && re.test(source))
      .map(([file]) => file.replace('../', '').replace('./', 'lib/'))
      .sort();

  it('only the card of the zone asks the gate', () => {
    expect(files(/useAskGate\(/)).toEqual(['lib/hooks/useAskGate.ts', 'ui/AskFrame.tsx']);
  });

  it('what grants is called from a body of that card, and from nowhere else', () => {
    expect(files(/\bpermissionsDecide\(/)).toEqual(['features/permissions/PermissionZone.tsx', 'lib/hooks/useInlineDeny.ts']);
    expect(files(/\bsessionAnswerQuestion\(/)).toEqual(['features/questions/QuestionZone.tsx']);
    expect(files(/\bsessionOpenRequestUrl\(/)).toEqual(['features/permissions/PermissionZone.tsx']);
    expect(files(/\borchestratorDecide\(/)).toEqual(['features/orchestrator/usePlanDecision.ts']);
    expect(files(/decide\([^)]*'approve'\)/)).toEqual(['features/orchestrator/PlanZone.tsx']);
    expect(files(/\bmissionAccept\(/)).toEqual(['features/missions/MissionCardHost.tsx']);
    expect(files(/\bextensionsConsent\(/)).toEqual(['features/extensions/ConsentDialog.tsx']);
    for (const file of ['features/permissions/PermissionZone.tsx', 'features/questions/QuestionZone.tsx', 'features/orchestrator/PlanZone.tsx', 'features/missions/MissionCardHost.tsx', 'features/extensions/ConsentDialog.tsx']) {
      expect(sources[`../${file}`], file).toContain('<AskFrame');
      // Its own buttons are the frame's; a <Button> beside it would not be asked anything.
      expect(sources[`../${file}`], file).toMatch(/grants: (true|a\.allow)/);
    }
  });
});
