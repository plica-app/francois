// contract/cohorte-tickets.ts — read-only list of the tickets Cohorte handles.
// Authored from specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md §5.
// Imports shared vocabulary from common.ts; never redefines it.
//
// Physical Tauri binding: francois:cohorte:tickets → command cohorte_tickets;
// francois:cohorte:event → event francois://cohorte/event.

import type { ProjectId, Result } from './common';

/** Display order. `unknown` comes last and is never counted. */
export const COHORTE_LANES = ['needsYou', 'running', 'readyToMerge', 'backlog', 'done', 'unknown'] as const;
export type CohorteLane = (typeof COHORTE_LANES)[number];

/** What a `needsYou` ticket asks. */
export type CohorteAsk = 'validate' | 'checkpoint' | 'question' | 'lead' | 'failed';

/** The checkpoint a ticket waits at. */
export type CohorteCheckpoint = 1 | 2 | 3;

export interface CohorteTicketRow {
  id: string;
  /** Francois's project. */
  projectId: ProjectId;
  /** Sanitized by the core, ≤ 200 chars. */
  title: string;
  lane: CohorteLane;
  /** Present iff lane === 'needsYou'. */
  ask?: CohorteAsk;
  /**
   * Cohorte's own word for where the ticket is (its phase, else its status), sanitized,
   * ≤ 40 chars. Shown as is on an `unknown` row.
   */
  state: string;
  /** The ticket's key in the tracker ("FRAN-133"), sanitized, ≤ 40 chars. Absent when it has none. */
  key?: string;
  /** Present only when ask === 'checkpoint' and Cohorte says which one. */
  checkpoint?: CohorteCheckpoint;
  /**
   * The reason Cohorte gives for a wait, sanitized, ≤ 300 chars. At a checkpoint: the checkpoint's own
   * reason first, else the wait's.
   */
  detail?: string;
  pr?: number;
  /** epoch ms, when Cohorte says it. */
  waitingSince?: number;
}

export type CohorteProjectRead = 'loading' | 'ready' | 'unavailable';

export interface CohorteProjectState {
  projectId: ProjectId;
  read: CohorteProjectRead;
}

/** Only projects that use Cohorte appear in `projects`. The whole state, every time. */
export interface CohorteSnapshot {
  projects: CohorteProjectState[];
  /** Sorted: lane order, then FR-8. */
  tickets: CohorteTicketRow[];
}

// ---------- francois:cohorte:tickets — frontend -> core ----------

/** No payload. Last known state; spawns nothing, never waits. ok:false codes: 'INTERNAL'. */
export type CohorteTicketsResponse = Result<CohorteSnapshot>;

// ---------- francois:cohorte:event — core -> frontend ----------

export type CohorteEvent = { type: 'cohorte.snapshot'; snapshot: CohorteSnapshot };
