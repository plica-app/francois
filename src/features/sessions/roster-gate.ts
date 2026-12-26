// Which of the sessions list's states to paint (RosterGate.tsx draws them). Pure.

import type { AppError, ProjectId } from '../../../contract/common';

export interface RosterGateFacts {
  hydrationError: AppError | null;
  /** False until the fleet's first session_list settles — the main pane owns the
   *  boot loader then, so the roster paints nothing rather than "no sessions yet". */
  hydrated: boolean;
  /** Sessions in the cache, before any filtering. */
  sessionCount: number;
  activeProjectId: ProjectId | null;
  /** Sessions in the active project's scope, before the '/' filter. */
  inProjectCount: number;
  /** Waiting Cohorte tickets in that scope, before the '/' filter. */
  ticketCount: number;
  /** Rows the body would actually paint — 0 with a filter typed means "no matches". */
  visibleCount: number;
}

export type RosterGateState = 'error' | 'loading' | 'noSessions' | 'projectEmpty' | 'noMatches' | 'rows';

/** FR-11: while the sessions load, or after loading failed, no ticket reaches the pulse or the cursor either. */
export function gatedTickets<T>(tickets: T[], f: Pick<RosterGateFacts, 'hydrationError' | 'hydrated' | 'sessionCount'>): T[] {
  return f.hydrationError || (!f.hydrated && f.sessionCount === 0) ? [] : tickets;
}

/** A waiting ticket is something to show, like a session (FR-11). */
export function rosterGateState(f: RosterGateFacts): RosterGateState {
  if (f.hydrationError) return 'error';
  if (f.sessionCount === 0) {
    if (!f.hydrated) return 'loading';
    if (f.ticketCount === 0) return 'noSessions';
  } else if (f.activeProjectId !== null && f.inProjectCount === 0 && f.ticketCount === 0) {
    return 'projectEmpty';
  }
  return f.visibleCount === 0 ? 'noMatches' : 'rows';
}
