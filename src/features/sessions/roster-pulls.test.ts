import { describe, expect, it } from 'vitest';
import type { SessionMeta } from '../../../contract/common';
import type { PullSummary } from '../../../contract/github-page';
import { createLimiter } from '../../lib/limiter';
import { joinRosterPulls, pullMarkerTitle, pullScope, readRosterPulls, type RosterPullsIo } from './roster-pulls';

const session = (id: string, cwd: string, worktree?: Partial<SessionMeta['worktree']>): SessionMeta =>
  ({ id, cwd, worktree: worktree as SessionMeta['worktree'] }) as SessionMeta;

const pull = (number: number, head: string, state: PullSummary['state'] = 'open'): PullSummary =>
  ({ number, head, state, title: `t${number}`, updatedAt: number }) as PullSummary;

describe('pullScope', () => {
  it('reads a worktree session from its source repo', () => {
    expect(pullScope(session('a', '/wt/feat', { sourceRepoRoot: '/repo' }))).toBe('/repo');
  });
  it('reads a main-checkout session from its cwd', () => {
    expect(pullScope(session('a', '/repo'))).toBe('/repo');
  });
});

describe('joinRosterPulls', () => {
  const pulls = new Map([['/repo', [pull(1, 'feat/a'), pull(2, 'feat/b', 'draft'), pull(3, 'feat/c', 'merged')]]]);

  it('matches each session to the open or draft PR on its branch', () => {
    const sessions = [session('a', '/repo'), session('b', '/wt/b', { sourceRepoRoot: '/repo' })];
    const branches = new Map([
      ['a', 'feat/a'],
      ['b', 'feat/b'],
    ]);
    const out = joinRosterPulls(sessions, branches, pulls);
    expect(out.get('a')?.number).toBe(1);
    expect(out.get('b')?.number).toBe(2);
  });

  it('leaves out merged PRs, unknown branches and unprobed repos', () => {
    const sessions = [session('c', '/repo'), session('d', '/repo'), session('e', '/other')];
    const branches = new Map([
      ['c', 'feat/c'],
      ['e', 'feat/a'],
    ]);
    expect(joinRosterPulls(sessions, branches, pulls).size).toBe(0);
  });
});

describe('readRosterPulls', () => {
  /** Branch per cwd; counts calls and the most commands ever in flight together. */
  const fakeIo = (sessions: SessionMeta[], branchOf: (cwd: string) => string, max = 4) => {
    const seen = { briefs: [] as string[], lists: [] as string[], peak: 0 };
    let active = 0;
    const command = async <T>(data: T) => {
      active += 1;
      seen.peak = Math.max(seen.peak, active);
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
      active -= 1;
      return { ok: true as const, data };
    };
    const io: RosterPullsIo = {
      repoBrief: (id) => {
        const cwd = sessions.find((s) => s.id === id)?.cwd ?? '';
        seen.briefs.push(cwd);
        return command({ git: { branch: branchOf(cwd), detached: false } });
      },
      listPulls: (cwd) => {
        seen.lists.push(cwd);
        return command([pull(1, 'feat/1'), pull(2, 'feat/2')]);
      },
      run: createLimiter(max),
    };
    return { io, seen };
  };

  it('caps the commands in flight for a large fleet', async () => {
    const sessions = Array.from({ length: 72 }, (_, i) => session(`s${i}`, `/repo${i}`));
    const { io, seen } = fakeIo(sessions, () => 'feat/1');
    const out = await readRosterPulls(sessions, io, () => true);
    expect(seen.briefs).toHaveLength(72);
    expect(seen.peak).toBe(4);
    expect(out?.size).toBe(72);
  });

  it('asks once per checkout, and keeps worktrees of one repo on their own branch', async () => {
    const sessions = [
      session('a', '/wt/1', { sourceRepoRoot: '/repo' }),
      session('b', '/wt/1', { sourceRepoRoot: '/repo' }),
      session('c', '/wt/2', { sourceRepoRoot: '/repo' }),
    ];
    const { io, seen } = fakeIo(sessions, (cwd) => (cwd === '/wt/1' ? 'feat/1' : 'feat/2'));
    const out = await readRosterPulls(sessions, io, () => true);
    expect(seen.briefs).toEqual(['/wt/1', '/wt/2']);
    expect(seen.lists).toEqual(['/repo']);
    expect(['a', 'b', 'c'].map((id) => out?.get(id)?.number)).toEqual([1, 1, 2]);
  });

  it('drops what is still queued once the load is stale', async () => {
    const sessions = Array.from({ length: 10 }, (_, i) => session(`s${i}`, `/repo${i}`));
    const { io, seen } = fakeIo(sessions, () => 'feat/1', 2);
    let live = true;
    const pending = readRosterPulls(sessions, io, () => live);
    live = false;
    expect(await pending).toBeNull();
    expect(seen.briefs).toHaveLength(2);
    expect(seen.lists).toHaveLength(0);
  });
});

describe('pullMarkerTitle', () => {
  it('names the PR and flags drafts', () => {
    expect(pullMarkerTitle(pull(42, 'x'))).toBe('PR #42 · t42');
    expect(pullMarkerTitle(pull(7, 'x', 'draft'))).toBe('Draft PR #7 · t7');
  });
});
