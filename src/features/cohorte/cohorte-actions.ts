// What the ticket panel offers under its line in hand, and the words of spec §8. The core decides
// which actions exist (`detail.actions`); this only says how they, and their absence, are shown.

import type { CohorteLineId, CohorteSnapshot, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { lateResume, MOVED_ON } from '../../lib/cohorte-late-resume';
import type { CohorteFailure } from '../../lib/cohorteStore';
import { inTracker } from './cohorte-list';

export const WORDS = {
  takeNote: 'Cohorte writes a plan, then waits for your approval.',
  unfinished: 'Not finished yet:',
  runsNote: 'Runs in the background. Closing this view stops nothing.',
  confirm: 'Stop now? The work of this stage is lost.',
  pausing: 'Pauses when this stage ends.',
  stopping: 'Stopping…',
  onlyDuring: 'A ticket can be paused or stopped only during build, review and verify.',
  notOffered: 'Cohorte does not offer to pause or stop this ticket.',
  discussion: 'Still in discussion. It can be taken once it is in the backlog.',
  inTracker: 'In progress in the tracker. Cohorte can take it once it is back in the backlog.',
  refused: 'Cohorte refused:',
  movedOn: MOVED_ON,
  alreadyPaused: 'The ticket has already paused.',
} as const;

export type ActionsBlock =
  | { kind: 'take'; unfinished: string[] }
  | { kind: 'running'; pause: boolean; stop: boolean }
  | { kind: 'confirm' }
  | { kind: 'pausing'; resume: boolean; stop: boolean }
  | { kind: 'stopping' }
  | { kind: 'reason'; text: string };

/** The dependencies the list shows in this project and not finished (FR-8). */
function unfinished(detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null): string[] {
  return detail.dependsOn.flatMap((id) => {
    const row = snapshot?.tickets.find((t) => t.projectId === detail.projectId && t.id === id);
    return row && row.lane !== 'done' && row.lane !== 'unknown' ? [row.key ?? row.title] : [];
  });
}

const listed = (detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null) =>
  snapshot?.tickets.find((t) => t.projectId === detail.projectId && t.id === detail.id);

/** The detail's own state too: the list may be older, from before Cohorte took the ticket. */
function untaken(detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null): boolean {
  const row = listed(detail, snapshot);
  return row !== undefined && inTracker({ lane: row.lane, state: detail.state });
}

/** Why a ticket the list shows as running, or as in progress elsewhere, has nothing to offer. */
function reason(detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null): ActionsBlock | null {
  if (detail.state === 'discussion') return { kind: 'reason', text: WORDS.discussion };
  if (untaken(detail, snapshot)) return { kind: 'reason', text: WORDS.inTracker };
  const lane = listed(detail, snapshot)?.lane;
  if (detail.ask || lane !== 'running') return null;
  const stage = detail.current;
  const holdable = stage === undefined || stage === 'build' || stage === 'review' || stage === 'verify';
  return { kind: 'reason', text: holdable ? WORDS.notOffered : WORDS.onlyDuring };
}

export function actionsBlock(detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null, confirming: boolean): ActionsBlock | null {
  const { actions, pending } = detail;
  const has = (a: (typeof actions)[number]) => actions.includes(a);
  if (has('take')) return { kind: 'take', unfinished: unfinished(detail, snapshot) };
  if (pending === 'stop') return { kind: 'stopping' };
  if (confirming && has('stop')) return { kind: 'confirm' };
  if (pending === 'pause') return { kind: 'pausing', resume: has('resume'), stop: has('stop') };
  if (has('pause') || has('stop')) return { kind: 'running', pause: has('pause'), stop: has('stop') };
  return reason(detail, snapshot);
}

/** The line the block sits under: the one in hand, or *Ticket* for one still discussed or never taken. */
export function actionsLine(detail: CohorteTicketDetail, snapshot: CohorteSnapshot | null): CohorteLineId | undefined {
  return detail.state === 'discussion' || untaken(detail, snapshot) ? 'ticket' : detail.current;
}

/**
 * Where the keyboard goes as the confirmation opens or closes. Once the stop is sent, *Stop now*
 * is disabled and takes no focus, so the block holds it.
 */
export function confirmationFocus(open: boolean, acting: boolean): 'cancel' | 'stopNow' | 'block' {
  if (open) return 'cancel';
  return acting ? 'block' : 'stopNow';
}

export type FailureView ={ kind: 'alert'; title: string | null; text: string } | { kind: 'paused' };

export function failureView(failure: CohorteFailure, detail: CohorteTicketDetail): FailureView | null {
  const { code, message } = failure;
  // FR-10: *Keep going* that lost the race with the pause is not an error.
  const late = lateResume(failure, detail);
  if (late) return late === 'paused' ? { kind: 'paused' } : null;
  return { kind: 'alert', title: code === 'COHORTE_REFUSED' ? WORDS.refused : null, text: message };
}
