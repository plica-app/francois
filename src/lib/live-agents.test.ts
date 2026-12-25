import { describe, expect, it } from 'vitest';
import type { SessionMeta, SessionStatus } from '../../contract/common';
import { SESSION_STATUSES } from '../../contract/fleet-board';
import { runningAgentsLine, shownStatus, withShownStatus, workingSince } from './live-agents';

const session = (id: string, status: SessionStatus): SessionMeta => ({ id, name: id, status }) as SessionMeta;
const agents = (entries: Record<string, number>) => new Map(Object.entries(entries).map(([id, n]) => [id, { runningAgentCount: n }]));

describe('shownStatus', () => {
  it('reads an idle session with running subagents as running', () => {
    expect(shownStatus('idle', 1)).toBe('running');
    expect(shownStatus('idle', 0)).toBe('idle');
  });

  it('leaves every other status alone', () => {
    for (const status of SESSION_STATUSES.filter((s) => s !== 'idle')) expect(shownStatus(status, 2)).toBe(status);
  });
});

describe('withShownStatus', () => {
  it('changes only the sessions whose subagents work, and only while they do', () => {
    const sessions = [session('a', 'idle'), session('b', 'idle')];
    const statuses = (n: number) => withShownStatus(sessions, agents({ a: n })).map((s) => s.status);
    expect(statuses(2)).toEqual(['running', 'idle']);
    expect(statuses(0)).toEqual(['idle', 'idle']);
  });

  it('keeps the array when nothing changes, and never mutates its input', () => {
    const sessions = [session('a', 'idle'), session('b', 'running')];
    expect(withShownStatus(sessions, agents({ b: 3 }))).toBe(sessions);
    withShownStatus(sessions, agents({ a: 1 }));
    expect(sessions[0].status).toBe('idle');
  });

  it('drops a retry left over from the settled turn', () => {
    const stale = { ...session('a', 'idle'), retry: { attempt: 2 } } as SessionMeta;
    expect(withShownStatus([stale], agents({ a: 1 }))[0].retry).toBeUndefined();
  });
});

describe('runningAgentsLine', () => {
  it('counts the subagents, or says nothing', () => {
    expect([0, 1, 3].map(runningAgentsLine)).toEqual([null, '1 subagent running', '3 subagents running']);
  });
});

describe('workingSince', () => {
  it('keeps the clock from the turn to its subagents, and back', () => {
    expect(workingSince('running', 0, undefined, 10)).toBe(10);
    expect(workingSince('idle', 1, 10, 20)).toBe(10);
    expect(workingSince('running', 0, 10, 30)).toBe(10);
  });

  it('stops once neither works, and on a terminal status whatever the count', () => {
    expect(workingSince('idle', 0, 10, 20)).toBeNull();
    expect(workingSince('done', 1, 10, 20)).toBeNull();
    expect(workingSince('error', 1, 10, 20)).toBeNull();
  });
});
