// A decision taken with a button (specs/decide-with-a-button-not-a-terminal.md FR-11 to FR-14):
// where it stands, who may act and when. Pure; the store holds the one in hand, in memory only.

import {
  COHORTE_CONFIRMED,
  type CohorteClickDecision,
  type CohorteDecisionStep,
  type CohorteStartDecisionRequest,
  type CohorteTicketDetail,
} from '../../contract/cohorte-tickets';
import { canSend, wordsProblem, type CohorteAnswerFailure } from './cohorte-answers';

/** How long the verb ignores clicks and keys: it sits where the first button was. */
export const CONFIRM_DELAY_MS = 800;

export type WordsDecision = 'reframe' | 'defer';

/** The decision in hand on the chosen ticket. `run` names the invoke awaited: a late result of another is dropped. */
export type DecisionHand =
  /** The field of a reframe or a defer is open; nothing runs. */
  | { phase: 'words'; decision: WordsDecision; failure?: CohorteAnswerFailure }
  | { phase: 'starting'; decision: CohorteClickDecision; run: number }
  | { phase: 'confirm'; decision: CohorteClickDecision; token: string; asks: string; shownAt: number }
  | { phase: 'sending'; decision: CohorteClickDecision; asks: string; run: number }
  | { phase: 'unexpected'; decision: CohorteClickDecision; says: string; confirmed: boolean }
  | { phase: 'failed'; decision: CohorteClickDecision; failure: CohorteAnswerFailure };

export const needsConfirmation = (d: CohorteClickDecision): boolean => (COHORTE_CONFIRMED as readonly string[]).includes(d);

export const takesWords = (d: CohorteClickDecision): d is WordsDecision => d === 'reframe' || d === 'defer';

export const inFlight = (hand: DecisionHand | null): boolean => hand?.phase === 'starting' || hand?.phase === 'sending';

/** A recognised confirmation as the bar shows it: the button is the yes, there is nothing to type.
    For display only; `asks` stays Cohorte's whole line. */
export const shownAsks = (asks: string): string => asks.replace(/ — type yes to confirm:\s*$/, '');

/** `approve` is never listed: the ask offers it. */
export function decisionOffered(detail: CohorteTicketDetail, decision: CohorteClickDecision): boolean {
  return decision === 'approve' ? (detail.ask?.answers.includes('approve') ?? false) : detail.decisions.includes(decision);
}

/** A reframe needs words, a defer does not; neither sends what the core would refuse. */
export function mayStartWords(decision: WordsDecision, words: string): boolean {
  return decision === 'reframe' ? canSend(words) : wordsProblem(words) === null;
}

/** The words go as they are, or not at all when blank: Francois writes no note of its own. */
export function startRequest(detail: CohorteTicketDetail, decision: CohorteClickDecision, words: string): CohorteStartDecisionRequest {
  const since = detail.ask?.since;
  return {
    projectId: detail.projectId,
    id: detail.id,
    decision,
    ...(takesWords(decision) && words.trim() !== '' ? { words } : {}),
    ...(since === undefined ? {} : { askedAt: since }),
  };
}

/** What a step leaves in hand; `shownAt` is when a confirmation appeared. */
export function handAfter(decision: CohorteClickDecision, step: CohorteDecisionStep, shownAt: number): DecisionHand | null {
  switch (step.kind) {
    case 'taken':
      return null;
    case 'confirm':
      return { phase: 'confirm', decision, token: step.token, asks: step.asks, shownAt };
    case 'unexpected':
      return { phase: 'unexpected', decision, says: step.says, confirmed: step.confirmed };
  }
}

export const mayConfirm = (hand: DecisionHand | null, now: number): boolean =>
  hand?.phase === 'confirm' && now - hand.shownAt >= CONFIRM_DELAY_MS;
