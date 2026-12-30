// A ticket's draft answer (specs/approve-a-plan-reply-to-the-lead-and-answer-chec.md FR-4, FR-8):
// which words can be sent, which ask is on screen, and what a later read does to a sent answer.
// Pure; the store holds the drafts.

import { COHORTE_WORDS_MAX, type CohorteAnswer, type CohorteTicketAsk } from '../../contract/cohorte-tickets';

/** Why the last send of a draft did not move the ticket. */
export interface CohorteAnswerFailure {
  code: string;
  message: string;
}

export interface CohorteDraft {
  /** Exactly what the field holds, and what is sent. */
  words: string;
  /** `busy`: being sent. `sent`: Cohorte took it, the ticket has not been seen to move. */
  status: 'editing' | 'busy' | 'sent';
  /** The button that sent. */
  answer?: CohorteAnswer;
  /** The ask that was answered, and when Cohorte took the answer. */
  sent?: { ask: string; at: number };
  failure?: CohorteAnswerFailure;
  /** The `askId` the words were refused on; cleared by editing them. */
  failedOn?: string;
}

export const STILL_WAITS: CohorteAnswerFailure = {
  code: 'STILL_WAITS',
  message: 'Cohorte took your answer, but the ticket still waits here.',
};

/** How long a sent answer waits before the same ask means it did not take. */
export const SETTLE_MS = 10_000;

// Any control character but a line break and a tab: what the core refuses.
// eslint-disable-next-line no-control-regex -- matching control characters is the whole point.
const CONTROL = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f]/;

export function wordsProblem(words: string): string | null {
  const over = words.length - COHORTE_WORDS_MAX;
  if (over > 0) return `Too long by ${over} character${over === 1 ? '' : 's'}.`;
  return CONTROL.test(words) ? 'The text holds a hidden control character. Remove it to send.' : null;
}

export const canSend = (words: string): boolean => words.trim() !== '' && wordsProblem(words) === null;

/** An ask is its kind, checkpoint, `since` and what a lead asks or which request a stage made (FR-8, FR-19). */
export const askId = ({ kind, checkpoint, since, lead, request }: CohorteTicketAsk): string =>
  JSON.stringify([kind, checkpoint ?? null, since ?? null, lead ?? null, request?.id ?? null]);

/** Refused words, unedited, now face another ask: the chord must not send them to it. */
export const heldBack = (draft: CohorteDraft | undefined, ask: CohorteTicketAsk | undefined): boolean =>
  draft?.failedOn !== undefined && (!ask || askId(ask) !== draft.failedOn);

/**
 * What a read of the ticket, started at `readAt`, leaves of its draft. `null`: dropped, the ticket
 * has moved.
 */
export function settledDraft(draft: CohorteDraft, ask: CohorteTicketAsk | undefined, readAt: number): CohorteDraft | null {
  if (draft.status !== 'sent' || !draft.sent) return draft;
  if (!ask || askId(ask) !== draft.sent.ask) return null;
  if (readAt - draft.sent.at < SETTLE_MS) return draft;
  return { words: draft.words, status: 'editing', failure: STILL_WAITS, failedOn: draft.sent.ask };
}
