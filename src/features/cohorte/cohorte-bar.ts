// The order of the bottom bar (FR-10) and what a click on an answer does (FR-11).

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { canSend } from '../../lib/cohorte-answers';
import { left, newDraft, payload, type RequestDraft } from '../../lib/cohorte-requests';
import { WORDS } from './cohorte-actions';
import { decisionButtons, type DecisionButton } from './cohorte-decisions';

export interface BarDecisions {
  /** Left, quiet. */
  quiet: DecisionButton[];
  /** Right: the core's first, when there is no answer and it is not *Abandon*. */
  main: DecisionButton | null;
}

export function barDecisions(detail: CohorteTicketDetail, terminalLive: boolean): BarDecisions {
  const buttons = terminalLive ? [] : decisionButtons(detail.decisions, detail.ask ? 'attention' : 'neutral');
  // A request answered from here is an answer too: the terminal stays quiet, on the left.
  const answered = (detail.ask?.answers.length ?? 0) > 0 || detail.ask?.request?.answerable === true;
  const main = !answered && buttons[0] && buttons[0].decision !== 'abandon' ? buttons[0] : null;
  return { quiet: buttons.filter((b) => b !== main).map((b) => ({ ...b, variant: 'ghost' })), main };
}

export interface QuestionButton {
  busy: boolean;
  disabled: boolean;
  /** *2 of 3 left*; only with several questions. */
  count: string | null;
}

/** The *Answer* button of a stage's request (FR-13). From another tab it only leads there. */
export function questionButton(
  detail: CohorteTicketDetail,
  draft: RequestDraft | undefined,
  inView: boolean,
  acting: boolean,
): QuestionButton | null {
  const ask = detail.ask;
  const request = ask?.kind === 'question' && ask.request?.answerable ? ask.request : undefined;
  if (!request) return null;
  const held = draft?.request.id === request.id ? draft : newDraft(request);
  const busy = held.status === 'busy';
  const total = request.questions.length;
  const remaining = left(held);
  return {
    busy,
    disabled: !busy && (held.status !== 'editing' || acting || (inView && payload(held) === null)),
    count: total > 1 ? (remaining > 0 ? `${remaining} of ${total} left` : `All ${total} answered`) : null,
  };
}

/** What became of the last send of a stage's request (FR-14), or `null` with nothing to say. */
export function questionMessages(draft: RequestDraft | undefined): { sent: boolean; failure: string | null } | null {
  if (!draft) return null;
  const { status, failure } = draft;
  if (status !== 'sent' && !failure) return null;
  const text = failure?.code === 'COHORTE_REFUSED' ? `${WORDS.refused} ${failure.message}` : failure?.message;
  return { sent: status === 'sent', failure: text ?? null };
}

/** SEC-1: words are sent only when the user has them in view; else the click leads to the field. */
export function answerClick(inView: boolean, words: string): { send: true } | { send: false; blank: boolean } {
  return inView && canSend(words) ? { send: true } : { send: false, blank: words.trim() === '' };
}
