// The roster's open-PR marker — I/O half. Every POLL_MS: resolve each checkout's
// branch (project_repo_brief, so a main-checkout session works as
// well as a worktree one), then one `gh pr list --state open` per repo. gh
// missing / unauthenticated / not a GitHub remote ⇒ that repo has no markers,
// never an error.

import { useEffect, useState } from 'react';
import type { SessionMeta } from '../../../contract/common';
import type { PullSummary } from '../../../contract/github-page';
import { githubListPulls, projectRepoBrief } from '../../lib/api';
import { rosterProbe } from './roster-probes';
import { readRosterPulls } from './roster-pulls';

const POLL_MS = 60_000;

const EMPTY: ReadonlyMap<string, PullSummary> = new Map();

export function useRosterPulls(sessions: readonly SessionMeta[]): ReadonlyMap<string, PullSummary> {
  const [pulls, setPulls] = useState(EMPTY);
  // Re-probe when the set of sessions or where they live changes, not on every meta tick.
  const key = sessions.map((s) => `${s.id}\0${s.cwd}\0${s.worktree?.branch ?? ''}`).join('\n');

  useEffect(() => {
    let live = true;
    let loading = false;
    const load = async (): Promise<void> => {
      if (loading) return; // a slow round is not joined by the next tick
      loading = true;
      try {
        const next = await readRosterPulls(
          sessions,
          {
            repoBrief: projectRepoBrief,
            listPulls: (cwd) => githubListPulls({ cwd, state: 'open' }),
            run: rosterProbe,
          },
          () => live,
        );
        if (next) setPulls(next);
      } finally {
        loading = false;
      }
    };
    void load();
    const timer = window.setInterval(() => void load(), POLL_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `key` stands for `sessions`
  }, [key]);

  return pulls;
}
