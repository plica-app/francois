// Pure facts about one Cohorte row, a ticket or a conversation with the product owner, read by the
// Cohorte screen, the app bar's count and the sessions list alike: the one rule for "waits for me"
// (write-a-new-ticket FR-3). It lives in lib so that `sessions` takes no import from `cohorte`.

import type {
  CohorteAsk,
  CohorteEpicRow,
  CohorteLane,
  CohorteSnapshot,
  CohorteTalk,
  CohorteTalkState,
  CohorteTicketRow,
} from '../../contract/cohorte-tickets';
import type { ProjectId } from '../../contract/common';
import type { StateKind } from '../ui/state-kind';

/** A conversation that has a row: the core gave it a lane. */
export type CohorteTalkRow = CohorteTalk & { lane: CohorteLane };

export type CohorteRowItem = CohorteTicketRow | CohorteTalkRow;

export function isTalk<T extends CohorteRowItem | CohorteTalk>(row: T): row is Extract<T, CohorteTalk> {
  return 'runId' in row;
}

/** Those of the projects in view (`null`: every project), in the order given, without those of a
    project whose read is `unavailable`. */
function inScope<T extends { projectId: ProjectId }>(snapshot: CohorteSnapshot, rows: T[], activeProjectId: ProjectId | null): T[] {
  const unavailable = new Set(snapshot.projects.filter((p) => p.read === 'unavailable').map((p) => p.projectId));
  return rows.filter((r) => (activeProjectId === null || r.projectId === activeProjectId) && !unavailable.has(r.projectId));
}

/**
 * The rows of the projects in view, conversations before tickets and each in the core's order. A
 * missing or unplanned snapshot gives none. A conversation without a lane has no row.
 */
export function rowsInScope(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteRowItem[] {
  if (!snapshot?.planned) return [];
  const talks = snapshot.talks.filter((t): t is CohorteTalkRow => t.lane !== undefined);
  return inScope(snapshot, [...talks, ...snapshot.tickets], activeProjectId);
}

/** The epics in view, by the same rule. They are never counted, notified or listed with the sessions. */
export function epicsInScope(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteEpicRow[] {
  return snapshot?.planned ? inScope(snapshot, snapshot.epics, activeProjectId) : [];
}

/** The rows that wait for the developer: what the app bar counts and the sessions list draws. */
export function waitingRows(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteRowItem[] {
  return rowsInScope(snapshot, activeProjectId).filter((r) => r.lane === 'needsYou');
}

/** A ticket id is only unique inside its project. */
export function isTicket(row: CohorteRowItem | CohorteEpicRow, ref: { projectId: ProjectId; id: string }): boolean {
  return !('runId' in row) && row.projectId === ref.projectId && row.id === ref.id;
}

export function isTalkOf(row: CohorteRowItem, ref: { projectId: ProjectId; runId: string }): boolean {
  return isTalk(row) && row.projectId === ref.projectId && row.runId === ref.runId;
}

/** The sessions list's cursor id for a ticket. No session id carries the prefix. */
export function ticketCursorId(ref: { projectId: ProjectId; id: string }): string {
  return `cohorte:${ref.projectId}/${ref.id}`;
}

export function talkCursorId(ref: { projectId: ProjectId; runId: string }): string {
  return `cohorte-talk:${ref.projectId}/${ref.runId}`;
}

export const itemCursorId = (row: CohorteRowItem): string => (isTalk(row) ? talkCursorId(row) : ticketCursorId(row));

/** The tracker key, else the ticket's id (FR-5). A conversation is a new ticket. */
export function rowName(row: CohorteRowItem): string {
  return isTalk(row) ? 'new ticket' : row.key || row.id;
}

export type CohorteTone = 'attention' | 'danger' | 'running' | 'success' | 'neutral';

export function rowTone(row: CohorteRowItem): CohorteTone {
  const gone = isTalk(row) ? row.state : row.ask;
  if (gone === 'failed' || gone === 'lost') return 'danger';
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

const TALK_KINDS: Record<CohorteTalkState, StateKind> = {
  writing: 'running',
  asks: 'question',
  waits: 'question',
  filed: 'done',
  failed: 'failed',
  lost: 'failed',
  unknown: 'idle',
};

const LANE_KINDS: Record<CohorteLane, StateKind> = {
  needsYou: 'approval',
  running: 'running',
  readyToMerge: 'done',
  backlog: 'pending',
  done: 'done',
  unknown: 'idle',
};

export function rowStateKind(row: CohorteRowItem | CohorteTalk): StateKind {
  if (isTalk(row)) return TALK_KINDS[row.state];
  return row.ask ? ASK_KINDS[row.ask] : LANE_KINDS[row.lane];
}
