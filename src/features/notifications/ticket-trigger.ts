// notify-me-when-a-cohorte-ticket-starts-waiting-f FR-1..FR-4 — which tickets just started
// waiting for the user. Pure apart from `state`, which lives in memory only: a restart begins
// again from a silent first read. Gating (muted, DND) is each sink's job, so a muted ticket is
// still remembered here.

import type { CohorteSnapshot, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import type { NotifyTrigger } from '../../../contract/notifications';
import type { ProjectId } from '../../../contract/common';

type Waiting = Pick<CohorteTicketRow, 'ask' | 'checkpoint' | 'waitingSince'>;

/** Per project: the stream it was read from, and its waiting tickets at the last ready read. */
export type TicketDeriveState = Map<ProjectId, { source: number; tickets: Map<string, Waiting> }>;

/** FR-3. */
function startedWaiting(previous: Waiting | undefined, now: Waiting): boolean {
  if (!previous || previous.ask !== now.ask) return true;
  if (previous.checkpoint !== undefined && now.checkpoint !== undefined && previous.checkpoint !== now.checkpoint) return true;
  return (
    now.ask === 'question' &&
    previous.waitingSince !== undefined &&
    now.waitingSince !== undefined &&
    now.waitingSince > previous.waitingSince
  );
}

export function deriveTicketTriggers(snapshot: CohorteSnapshot, state: TicketDeriveState): NotifyTrigger[] {
  if (!snapshot.planned) return []; // FR-4

  const present = new Set(snapshot.projects.map((p) => p.projectId));
  for (const projectId of state.keys()) if (!present.has(projectId)) state.delete(projectId);

  const triggers: NotifyTrigger[] = [];
  for (const { projectId, read, source } of snapshot.projects) {
    let known = state.get(projectId);
    // FR-2: another stream, so nothing in it "just happened"
    if (known && known.source !== source) {
      state.delete(projectId);
      known = undefined;
    }
    if (read !== 'ready') continue; // FR-4

    const tickets = new Map<string, Waiting>();
    for (const t of snapshot.tickets) {
      if (t.projectId !== projectId || t.lane !== 'needsYou' || !t.ask) continue;
      const previous = known?.tickets.get(t.id);
      if (known && startedWaiting(previous, t)) {
        triggers.push({
          class: 'attention',
          kind: 'ticket',
          projectId,
          ticketId: t.id,
          title: t.title,
          ask: t.ask,
          ...(t.checkpoint !== undefined && { checkpoint: t.checkpoint }),
        });
      }
      // while the ask stays the same, a number or a date that goes missing is not forgotten
      const kept = previous?.ask === t.ask ? previous : undefined;
      tickets.set(t.id, {
        ask: t.ask,
        checkpoint: t.checkpoint ?? kept?.checkpoint,
        waitingSince: t.waitingSince ?? kept?.waitingSince,
      });
    }
    state.set(projectId, { source, tickets });
  }
  return triggers;
}
