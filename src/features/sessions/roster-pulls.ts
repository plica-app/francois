// The roster's open-PR marker — pure half (useRosterPulls.ts is the I/O half).
// A session "has" a PR the same way the Changes panel card decides it
// (session-pull.ts): an open or draft PR whose head is the branch its cwd has
// checked out. The roster asks `gh` once per repo, not once per session.

import { providerFromRequestUrl, repositoryLabels } from '../../lib/repository-provider';
import type { Result, SessionMeta } from '../../../contract/common';
import type { PullSummary } from '../../../contract/github-page';
import type { RepoBrief } from '../../../contract/session-welcome';
import type { Limiter } from '../../lib/limiter';
import { pullForBranch } from '../github/session-pull';

/** The directory a session's PR list is read from — one `gh pr list` per distinct value. */
export function pullScope(session: SessionMeta): string {
  return session.worktree?.sourceRepoRoot ?? session.cwd;
}

export interface RosterPullsIo {
  repoBrief: (sessionId: string) => Promise<Result<RepoBrief>>;
  listPulls: (cwd: string) => Promise<Result<PullSummary[]>>;
  run: Limiter;
}

/**
 * One refresh: a repo brief per CHECKOUT, then a PR list per repo, all through `io.run`.
 * Sessions share a brief only when they share a cwd — two worktrees of one repo are on
 * different branches, so the repo is not a usable key. Once `isLive` says no, whatever is
 * still queued is skipped and the answer is null.
 */
export async function readRosterPulls(
  sessions: readonly SessionMeta[],
  io: RosterPullsIo,
  isLive: () => boolean,
): Promise<Map<string, PullSummary> | null> {
  const probe = <T>(read: () => Promise<Result<T>>): Promise<Result<T> | null> =>
    io.run(() => (isLive() ? read() : Promise.resolve(null)));

  const byCwd = new Map<string, SessionMeta[]>();
  for (const s of sessions) byCwd.set(s.cwd, [...(byCwd.get(s.cwd) ?? []), s]);

  const branches = new Map<string, string>();
  await Promise.all(
    [...byCwd.values()].map(async (group) => {
      const brief = await probe(() => io.repoBrief(group[0].id));
      const git = brief?.ok ? brief.data.git : undefined;
      if (!git || git.detached || !git.branch) return;
      for (const s of group) branches.set(s.id, git.branch);
    }),
  );

  const scopes = [...new Set(sessions.filter((s) => branches.has(s.id)).map(pullScope))];
  const byScope = new Map<string, readonly PullSummary[]>();
  await Promise.all(
    scopes.map(async (cwd) => {
      const res = await probe(() => io.listPulls(cwd));
      if (res?.ok) byScope.set(cwd, res.data);
    }),
  );
  return isLive() ? joinRosterPulls(sessions, branches, byScope) : null;
}

/** session id → its open/draft PR. Sessions with no branch or no matching PR are absent. */
export function joinRosterPulls(
  sessions: readonly SessionMeta[],
  branches: ReadonlyMap<string, string>,
  pullsByScope: ReadonlyMap<string, readonly PullSummary[]>,
): Map<string, PullSummary> {
  const out = new Map<string, PullSummary>();
  for (const s of sessions) {
    const pulls = pullsByScope.get(pullScope(s));
    if (!pulls) continue;
    const pull = pullForBranch(pulls, branches.get(s.id));
    if (pull) out.set(s.id, pull);
  }
  return out;
}

/** The icon's hover title: `PR #42 · Fix the thing` (draft PRs say so). */
export function pullMarkerTitle(pull: PullSummary): string {
  const label = repositoryLabels(providerFromRequestUrl(pull.url)).shortRequest;
  return `${pull.state === 'draft' ? `Draft ${label}` : label} #${pull.number} · ${pull.title}`;
}
