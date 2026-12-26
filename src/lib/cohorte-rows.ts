// Pure facts about one Cohorte ticket row, read by the Cohorte screen, the app bar's count and the
// sessions list alike. It lives in lib so that `sessions` takes no import from `cohorte`.

import type { CohorteAsk, CohorteLane, CohorteSnapshot, CohorteTicketRow } from '../../contract/cohorte-tickets';
import type { ProjectId } from '../../contract/common';
import type { StateKind } from '../ui/state-kind';

/**
 * The tickets of the projects in view (`null`: every project), in the core's order, without those of
 * a project whose read is `unavailable`. A missing or unplanned snapshot gives none.
 */
export function ticketsInScope(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteTicketRow[] {
  if (!snapshot?.planned) return [];
  const unavailable = new Set(snapshot.projects.filter((p) => p.read === 'unavailable').map((p) => p.projectId));
  return snapshot.tickets.filter(
    (t) => (activeProjectId === null || t.projectId === activeProjectId) && !unavailable.has(t.projectId),
  );
}

/** The tickets that wait for the developer: what the app bar counts and the sessions list draws. */
export function waitingTickets(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteTicketRow[] {
  return ticketsInScope(snapshot, activeProjectId).filter((t) => t.lane === 'needsYou');
}

/** A ticket id is only unique inside its project. */
export function isTicket(row: CohorteTicketRow, ref: { projectId: ProjectId; id: string }): boolean {
  return row.projectId === ref.projectId && row.id === ref.id;
}

/** The sessions list's cursor id for a ticket. No session id carries the prefix. */
export function ticketCursorId(ref: { projectId: ProjectId; id: string }): string {
  return `cohorte:${ref.projectId}/${ref.id}`;
}

/** The tracker key, else the ticket's id (FR-5). */
export function rowName(row: CohorteTicketRow): string {
  return row.key || row.id;
}

export type CohorteTone = 'attention' | 'danger' | 'running' | 'success' | 'neutral';

export function rowTone(row: CohorteTicketRow): CohorteTone {
  if (row.ask === 'failed' || row.ask === 'lost') return 'danger';
  if (row.lane === 'needsYou') return 'attention';
  if (row.lane === 'readyToMerge') return 'success';
  return row.lane === 'running' ? 'running' : 'neutral';
}

const ASK_KINDS: Record<CohorteAsk, StateKind> = {
  validate: 'pending',
  checkpoint: 'approval',
  question: 'question',
  permission: 'approval',
  lead: 'question',
  failed: 'failed',
  lost: 'failed',
};

const LANE_KINDS: Record<CohorteLane, StateKind> = {
  needsYou: 'approval',
  running: 'running',
  readyToMerge: 'done',
  backlog: 'pending',
  done: 'done',
  unknown: 'idle',
};

export function rowStateKind(row: CohorteTicketRow): StateKind {
  return row.ask ? ASK_KINDS[row.ask] : LANE_KINDS[row.lane];
}
