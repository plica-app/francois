// design 12b: the roster's live per-row signals — activity line, turn clock,
// and the parked ask a WAITING row answers inline.

import { beforeEach, describe, expect, it } from 'vitest';
import type { PermissionAsk } from '../../contract/common';
import { othersWaiting, othersWaitingText, type RosterAsk } from './rosterStore';
import { settleStep, startStep, stopSteps } from './session-steps';
import { useStore } from './store';

function ask(pattern: string): RosterAsk {
  const payload: PermissionAsk = {
    toolName: 'Bash',
    summary: 'git push --force',
    inputJson: '{}',
    cwd: '/repo',
    pattern,
    patternLabel: 'git push (any arguments)',
  };
  return { blockId: `blk-${pattern}`, ask: payload };
}

beforeEach(() => {
  useStore.setState({
    sessionActivity: new Map(),
    runningSince: new Map(),
    pendingAsks: new Map(),
    pendingQuestions: new Map(),
    waitingSince: new Map(),
  });
});

describe('roster slice', () => {
  it('sets, replaces and clears the activity line', () => {
    useStore.getState().setSessionActivity('s1', 'editing UsageBar.tsx');
    expect(useStore.getState().sessionActivity.get('s1')).toBe('editing UsageBar.tsx');
    useStore.getState().setSessionActivity('s1', 'running npm test');
    expect(useStore.getState().sessionActivity.get('s1')).toBe('running npm test');
    useStore.getState().setSessionActivity('s1', null);
    expect(useStore.getState().sessionActivity.has('s1')).toBe(false);
  });

  it('keeps the SAME map reference when nothing changed', () => {
    useStore.getState().setSessionActivity('s1', 'reading a.ts');
    const before = useStore.getState().sessionActivity;
    useStore.getState().setSessionActivity('s1', 'reading a.ts'); // same value
    expect(useStore.getState().sessionActivity).toBe(before);
    useStore.getState().setSessionActivity('s2', null); // clearing an absent id
    expect(useStore.getState().sessionActivity).toBe(before);
  });

  it('holds the turn start per session', () => {
    useStore.getState().markRunningSince('s1', 1_000);
    expect(useStore.getState().runningSince.get('s1')).toBe(1_000);
    useStore.getState().markRunningSince('s1', null);
    expect(useStore.getState().runningSince.has('s1')).toBe(false);
  });

  it('parks a second ask behind the first, which stays the one shown (PLIC-31 V6-6)', () => {
    const { parkAsk, settleAsk } = useStore.getState();
    const shown = () => useStore.getState().pendingAsks.get('s1')?.map((a) => a.blockId);
    parkAsk('s1', ask('1'));
    const before = useStore.getState().pendingAsks;
    parkAsk('s1', ask('1')); // same blockId
    expect(useStore.getState().pendingAsks).toBe(before);
    parkAsk('s1', ask('2'));
    parkAsk('s1', ask('3'));
    expect(shown()).toEqual(['blk-1', 'blk-2', 'blk-3']);
    expect(othersWaiting(useStore.getState(), 's1')).toBe(2);
    settleAsk('s1', 'blk-2'); // answered elsewhere, out of order
    settleAsk('s1', 'unknown');
    expect(shown()).toEqual(['blk-1', 'blk-3']);
    settleAsk('s1', 'blk-1');
    expect(shown()).toEqual(['blk-3']);
    settleAsk('s1', 'blk-3');
    expect(useStore.getState().pendingAsks.has('s1')).toBe(false);
  });

  it('counts a question and a command that wait together', () => {
    useStore.getState().parkAsk('s1', ask('1'));
    useStore.getState().parkQuestion('s1', { blockId: 'q', text: 'Which one?' });
    expect(othersWaitingText(othersWaiting(useStore.getState(), 's1'))).toBe('+1 more request waiting');
    expect(othersWaitingText(0)).toBeNull();
  });

  it('clearRosterSignals drops all three at once', () => {
    useStore.getState().setSessionActivity('s1', 'editing a.ts');
    useStore.getState().markRunningSince('s1', 5);
    useStore.getState().parkAsk('s1', ask('Bash(ls:*)'));
    useStore.getState().setSessionActivity('s2', 'reading b.ts');

    useStore.getState().clearRosterSignals('s1');

    expect(useStore.getState().sessionActivity.has('s1')).toBe(false);
    expect(useStore.getState().runningSince.has('s1')).toBe(false);
    expect(useStore.getState().pendingAsks.has('s1')).toBe(false);
    // …and leaves every other session alone.
    expect(useStore.getState().sessionActivity.get('s2')).toBe('reading b.ts');
  });

  it('clearRosterSignals on an unknown session is a no-op', () => {
    const activity = useStore.getState().sessionActivity;
    useStore.getState().clearRosterSignals('nobody');
    expect(useStore.getState().sessionActivity).toBe(activity);
  });
});

describe('roster slice — the pending question (FRAN-73)', () => {
  const q = { blockId: 'q1', text: 'Which base branch?' };

  it('asking sets the text, answering clears it', () => {
    useStore.getState().parkQuestion('s1', q);
    expect(useStore.getState().pendingQuestions.get('s1')).toEqual([q]);
    useStore.getState().settleQuestion('s1', 'q1');
    expect(useStore.getState().pendingQuestions.has('s1')).toBe(false);
  });

  it('keeps the same map when the question is re-sent', () => {
    useStore.getState().parkQuestion('s1', q);
    const before = useStore.getState().pendingQuestions;
    useStore.getState().parkQuestion('s1', { ...q });
    expect(useStore.getState().pendingQuestions).toBe(before);
  });

  it('goes with the session', () => {
    useStore.getState().parkQuestion('s1', q);
    useStore.getState().clearRosterSignals('s1');
    expect(useStore.getState().pendingQuestions.has('s1')).toBe(false);
  });
});

describe('roster slice — since when a session waits (FRAN-89)', () => {
  it('holds one start per session and clears it', () => {
    useStore.getState().markWaitingSince('s1', 1_000);
    useStore.getState().markWaitingSince('s2', 2_000);
    useStore.getState().markWaitingSince('s1', null);
    expect(useStore.getState().waitingSince).toEqual(new Map([['s2', 2_000]]));
  });

  it('keeps the same map when nothing changed', () => {
    useStore.getState().markWaitingSince('s1', 1_000);
    const before = useStore.getState().waitingSince;
    useStore.getState().markWaitingSince('s1', 1_000);
    useStore.getState().markWaitingSince('s2', null);
    expect(useStore.getState().waitingSince).toBe(before);
  });

  it('goes with the session', () => {
    useStore.getState().markWaitingSince('s1', 1_000);
    useStore.getState().markWaitingSince('s2', 2_000);
    useStore.getState().clearRosterSignals('s1');
    expect(useStore.getState().waitingSince).toEqual(new Map([['s2', 2_000]]));
  });
});

describe('roster slice — the steps of a session (FRAN-87)', () => {
  const began = (id: string, blockId: string) => useStore.getState().updateSessionSteps(id, (s) => startStep(s, { blockId, tool: 'Read', summary: `${blockId}.ts` }, 0));
  const ended = (id: string, blockId: string) => useStore.getState().updateSessionSteps(id, (s) => settleStep(s, { blockId, meta: '3 lines' }, 0));
  const steps = (id: string) => useStore.getState().sessionSteps.get(id);

  beforeEach(() => useStore.setState({ sessionSteps: new Map() }));

  it('keeps the last two finished, in order, per session', () => {
    for (const block of ['a', 'b', 'c']) {
      began('s1', block);
      ended('s1', block);
    }
    began('s2', 'z');
    expect(steps('s1')?.settled.map((s) => s.blockId)).toEqual(['b', 'c']);
    expect(steps('s2')?.settled).toEqual([]);
  });

  it("leaves every other session's steps untouched, so only one card redraws", () => {
    began('s1', 'a');
    const before = steps('s1');
    began('s2', 'z');
    ended('s2', 'z');
    expect(steps('s1')).toBe(before);
  });

  it('keeps the same map when nothing changed, and no entry for a session with nothing known', () => {
    began('s1', 'a');
    const before = useStore.getState().sessionSteps;
    ended('s1', 'unknown');
    ended('s2', 'unknown');
    expect(useStore.getState().sessionSteps).toBe(before);
    useStore.getState().updateSessionSteps('s1', stopSteps);
    expect(useStore.getState().sessionSteps.has('s1')).toBe(false);
  });

  it('goes with the session', () => {
    began('s1', 'a');
    ended('s1', 'a');
    began('s2', 'z');
    useStore.getState().clearRosterSignals('s1');
    expect([...useStore.getState().sessionSteps.keys()]).toEqual(['s2']);
  });
});
