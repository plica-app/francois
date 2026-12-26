// Pure helpers for the Cohorte screen and its app-bar count. One function derives both the
// rows and the count, so they cannot disagree (FR-9). The order inside a lane is the core's.

import {
  COHORTE_LANES,
  type CohorteAsk,
  type CohorteCheckpoint,
  type CohorteLane,
  type CohorteProblem,
  type CohorteSnapshot,
  type CohorteTicketRow,
} from '../../../contract/cohorte-tickets';
import type { ProjectId } from '../../../contract/common';
import { formatRelativeTime } from '../../../contract/fleet-board';
import { abbreviate } from '../../lib/path';
import type { StateKind } from '../../ui/state-kind';

export const LANE_LABELS: Record<CohorteLane, string> = {
  needsYou: 'Needs you',
  running: 'Running',
  readyToMerge: 'Ready to merge',
  backlog: 'Backlog',
  done: 'Done',
  unknown: 'Unknown',
};

const ASK_LABELS: Record<CohorteAsk, string> = {
  validate: 'To validate',
  checkpoint: 'Checkpoint',
  question: 'Question',
  lead: 'Lead waits for your reply',
  failed: 'Failed',
  lost: 'Lost · nobody is driving it',
};

/** `noCohorte`: no project in view uses Cohorte. `problems`: nothing to list, and a known reason. */
export type CohorteStatus = 'loading' | 'list' | 'noCohorte' | 'problems' | 'empty';

export interface CohorteProjectProblem {
  projectId: ProjectId;
  problem: CohorteProblem;
}

export interface CohorteList {
  status: CohorteStatus;
  groups: { lane: CohorteLane; rows: CohorteTicketRow[] }[];
  problems: CohorteProjectProblem[];
  waiting: number;
  running: number;
}

/** `activeProjectId === null` is every project (FR-10). */
export function cohorteList(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteList {
  // Unplanned: `projects` says nothing yet, so it is still the first read.
  if (!snapshot?.planned) return { status: 'loading', groups: [], problems: [], waiting: 0, running: 0 };
  const inScope = (id: ProjectId) => activeProjectId === null || id === activeProjectId;
  const projects = snapshot.projects.filter((p) => inScope(p.projectId));
  const unavailable = new Set(projects.filter((p) => p.read === 'unavailable').map((p) => p.projectId));
  const problems = projects.flatMap(({ projectId, read, problem }): CohorteProjectProblem[] => {
    if (problem) return [{ projectId, problem }];
    return read === 'unavailable' ? [{ projectId, problem: { kind: 'unreadable' } }] : [];
  });
  const tickets = snapshot.tickets.filter((t) => inScope(t.projectId) && !unavailable.has(t.projectId));
  const groups = COHORTE_LANES.map((lane) => ({ lane, rows: tickets.filter((t) => t.lane === lane) })).filter((g) => g.rows.length > 0);

  // FR-8: a known problem comes before the loader.
  let status: CohorteStatus = 'empty';
  if (tickets.length > 0) status = 'list';
  else if (problems.length > 0) status = 'problems';
  else if (projects.length === 0) status = 'noCohorte';
  else if (projects.some((p) => p.read === 'loading')) status = 'loading';

  const count = (lane: CohorteLane) => tickets.filter((t) => t.lane === lane).length;
  return { status, groups, problems, waiting: count('needsYou'), running: count('running') };
}

/** A ticket id is only unique inside its project. */
export function isTicket(row: CohorteTicketRow, ref: { projectId: ProjectId; id: string }): boolean {
  return row.projectId === ref.projectId && row.id === ref.id;
}

export function waitingLabel(waiting: number): string {
  return `${waiting} wait${waiting === 1 ? 's' : ''} for you`;
}

/** The header's second line (frames 85 / 88): the project's folder, or the all-projects count.
    `projectCount` is `null` while unknown: no count then. */
export function headerScope(rootPath: string | null, projectCount: number | null, home: string): string | null {
  if (rootPath !== null) return abbreviate(rootPath, home);
  return projectCount === null ? null : `All projects · ${projectCount} with a pipeline`;
}

/** The badge's text; `null` hides it (FR-9). */
export function badgeLabel(waiting: number): string | null {
  if (waiting <= 0) return null;
  return waiting > 99 ? '99+' : String(waiting);
}

export function badgeTitle(waiting: number): string {
  return `${waiting} Cohorte ticket${waiting === 1 ? '' : 's'} waiting on you`;
}

/** Checkpoints 1 and 3 always ask the same thing, so their words are fixed (FR-4). */
const FIXED_CHECKPOINTS: Partial<Record<CohorteCheckpoint, string>> = {
  1: 'Checkpoint 1 · the plan is ready',
  3: 'Checkpoint 3 · ready to ship',
};

const fixedCheckpoint = (row: CohorteTicketRow): string | undefined =>
  row.checkpoint === undefined ? undefined : FIXED_CHECKPOINTS[row.checkpoint];

/** The tracker key, else the ticket's id (FR-5). */
export function rowName(row: CohorteTicketRow): string {
  return row.key || row.id;
}

/** The coloured words of a row's second line: what is asked, the PR, else Cohorte's own word
    unless it only repeats the group's name (FR-6). `null` draws nothing. */
export function askLabel(row: CohorteTicketRow): string | null {
  if (row.ask === 'checkpoint') {
    return fixedCheckpoint(row) ?? (row.checkpoint === 2 ? 'Checkpoint 2' : ASK_LABELS.checkpoint);
  }
  if (row.ask) return ASK_LABELS[row.ask];
  if (row.lane === 'readyToMerge' && row.pr !== undefined) return `PR #${row.pr}`;
  const state = row.state.trim();
  return state === '' || state.toLowerCase() === LANE_LABELS[row.lane].toLowerCase() ? null : row.state;
}

/** What is drawn after the ask. Nothing where the words are fixed: it would repeat them. */
export function rowDetail(row: CohorteTicketRow): string | null {
  if (row.lane !== 'needsYou' || fixedCheckpoint(row) !== undefined) return null;
  return row.detail || null;
}

/** The reason behind fixed words, which the line does not draw. */
export function askTooltip(row: CohorteTicketRow): string | undefined {
  return fixedCheckpoint(row) === undefined ? undefined : row.detail;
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

/** The row's right-hand figure: how long it has waited, when Cohorte says. */
export function rowFigure(row: CohorteTicketRow, now: number): string | null {
  return row.waitingSince === undefined ? null : formatRelativeTime(row.waitingSince, now);
}

export const DEFAULT_FOLDED: ReadonlySet<CohorteLane> = new Set<CohorteLane>(['done']);

export function toggleLane(folded: ReadonlySet<CohorteLane>, lane: CohorteLane): Set<CohorteLane> {
  const next = new Set(folded);
  if (!next.delete(lane)) next.add(lane);
  return next;
}
