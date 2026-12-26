// write-a-new-ticket FR-4 — which conversations just started waiting for the user, by the rules of a
// ticket: silent first read, silent change of source. In memory only; gating is each sink's job.

import type { CohorteSnapshot, CohorteTalk } from '../../../contract/cohorte-tickets';
import type { NotifyTrigger } from '../../../contract/notifications';
import type { ProjectId } from '../../../contract/common';

type WaitingState = Extract<NotifyTrigger, { kind: 'talk' }>['state'];

/** Per project: the stream it was read from, and its waiting conversations at the last ready read. */
export type TalkDeriveState = Map<ProjectId, { source: number; talks: Map<string, { state: WaitingState; since?: number }> }>;

const WAITING: readonly string[] = ['asks', 'waits', 'failed', 'lost'];

const isWaiting = (talk: CohorteTalk): talk is CohorteTalk & { state: WaitingState } => WAITING.includes(talk.state);

export function deriveTalkTriggers(snapshot: CohorteSnapshot, state: TalkDeriveState): NotifyTrigger[] {
  if (!snapshot.planned) return [];

  const present = new Set(snapshot.projects.map((p) => p.projectId));
  for (const projectId of state.keys()) if (!present.has(projectId)) state.delete(projectId);

  const triggers: NotifyTrigger[] = [];
  for (const { projectId, read, source, talks: publishes } of snapshot.projects) {
    let known = state.get(projectId);
    if (known && known.source !== source) {
      state.delete(projectId);
      known = undefined;
    }
    if (read !== 'ready') continue;
    // An older Cohorte publishes none: the first read that does is a first read.
    if (publishes === false) {
      state.delete(projectId);
      continue;
    }

    const talks = new Map<string, { state: WaitingState; since?: number }>();
    for (const talk of snapshot.talks) {
      if (talk.projectId !== projectId || !isWaiting(talk)) continue;
      const previous = known?.talks.get(talk.runId);
      const later = previous?.since !== undefined && talk.since !== undefined && talk.since > previous.since;
      if (known && (!previous || previous.state !== talk.state || later)) {
        triggers.push({ class: 'attention', kind: 'talk', projectId, runId: talk.runId, title: talk.title, state: talk.state });
      }
      // a date that goes missing is not forgotten
      talks.set(talk.runId, { state: talk.state, since: talk.since ?? (previous?.state === talk.state ? previous.since : undefined) });
    }
    state.set(projectId, { source, talks });
  }
  return triggers;
}
