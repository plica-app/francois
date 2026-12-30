// The demo's Activity tab: a running ticket whose log grows, a stopped one, a finished one with
// findings left aside, and one with no run yet.
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CohorteEvent, CohorteLog } from '../../contract/cohorte-tickets';
import { demoActivity, demoFollowLog, demoUnfollowLog } from './cohorte-activity-demo';

const logs: CohorteLog[] = [];
const emit = (_channel: string, event: CohorteEvent) => {
  if (event.type === 'cohorte.log') logs.push(event.log);
};
const follow = (id: string, followId = 'f') => demoFollowLog({ projectId: 'p', id, followId }, emit);
const last = () => logs[logs.length - 1];

afterEach(() => {
  demoUnfollowLog({ followId: 'f' });
  logs.length = 0;
  vi.useRealTimers();
});

describe('the demo Activity tab', () => {
  it('grows the log of the running ticket until the follow is ended', () => {
    vi.useFakeTimers();
    follow('virtual-roster');
    vi.advanceTimersByTime(0);
    const first = last();
    expect(first.run?.running).toBe(true);
    expect(demoActivity('virtual-roster')?.runs.map((r) => r.id)).toContain(first.run?.id);
    vi.advanceTimersByTime(3000);
    expect(last().lines.length).toBeGreaterThan(first.lines.length);
    demoUnfollowLog({ followId: 'other' });
    demoUnfollowLog({ followId: 'f' });
    const count = logs.length;
    vi.advanceTimersByTime(10_000);
    expect(logs).toHaveLength(count);
  });

  it('has a stopped ticket, a finished one with findings left aside, and one with no run', () => {
    vi.useFakeTimers();
    follow('retry-webhooks');
    vi.advanceTimersByTime(0);
    expect(last().run?.running).toBe(false);
    expect(demoActivity('manual-entry-audit')?.leftAside.length).toBeGreaterThan(0);
    follow('freeze-contract');
    vi.advanceTimersByTime(0);
    expect(last()).toEqual({ lines: [] });
    expect(demoActivity('freeze-contract')?.runs).toEqual([]);
    expect(demoActivity('csv-export')).toBeUndefined();
  });
});
