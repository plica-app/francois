// *Keep going* that lost the race with the pause (FR-10). Read by the panel's words and by the
// store, which forgets such a failure once it has nothing left to say.

import type { CohorteTicketDetail } from '../../contract/cohorte-tickets';
import type { CohorteFailure } from './cohorteStore';

export const MOVED_ON = 'The ticket has moved on. Nothing was done.';

/**
 * `paused`: the pause happened first. `gone`: nothing left to say. `null`: not a late resume, or
 * the pause is still pending, so the failure shows as any other.
 */
export function lateResume({ action, code, message }: CohorteFailure, detail: CohorteTicketDetail): 'paused' | 'gone' | null {
  const late = action === 'resume' && (code === 'COHORTE_REFUSED' || (code === 'COHORTE_ACTION_FAILED' && message === MOVED_ON));
  if (!late) return null;
  if (detail.ask?.kind === 'checkpoint' && detail.ask.checkpoint === 2) return 'paused';
  return detail.pending === 'pause' ? null : 'gone';
}
