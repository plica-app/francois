// The order of the bottom bar (FR-10), what a click on an answer does (FR-11) and *Repair*
// (decide-tab spec FR-13, FR-15).

import type { CohorteAnswer, CohorteRedChecks, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { canSend } from '../../lib/cohorte-answers';
import { left, newDraft, payload, type RequestDraft } from '../../lib/cohorte-requests';
import type { ButtonKind } from '../../ui/Button';
import { WORDS } from './cohorte-actions';
import { decisionButtons, type DecisionButton } from './cohorte-decisions';

export interface BarDecisions {
  /** Left, quiet. */
  quiet: DecisionButton[];
  /** Right, in screen order: the core's first, when there is no answer and it is not *Abandon*,
      last; checkpoint 3's *Correct* just before it (FR-15). */
  main: DecisionButton[];
}

export function barDecisions(detail: CohorteTicketDetail, terminalLive: boolean): BarDecisions {
  const buttons = terminalLive ? [] : decisionButtons(detail.decisions, detail.ask ? 'attention' : 'neutral');
  // A request answered from here is an answer too: the terminal stays quiet, on the left.
  const answered = (detail.ask?.answers.length ?? 0) > 0 || detail.ask?.request?.answerable === true;
  const first = !answered && buttons[0] && buttons[0].decision !== 'abandon' ? buttons[0] : null;
  const correct = first ? buttons.find((b) => b.decision === 'correct') : undefined;
  const main: DecisionButton[] = first ? [first] : [];
  if (correct) main.unshift({ ...correct, variant: 'secondary' });
  return {
    quiet: buttons.filter((b) => b !== first && b !== correct).map((b) => ({ ...b, variant: 'ghost' })),
    main,
  };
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

/** `confirm`: *Repair* was clicked once for this pull request. `null`: not offered. */
export function repairBar(red: CohorteRedChecks | undefined, asked: number | null): 'offer' | 'confirm' | null {
  if (red?.repair !== 'start') return null;
  return asked === red.pr ? 'confirm' : 'offer';
}

/** One filled button: *Repair* is it only when nothing else is offered to the right. */
export const repairVariant = (main: boolean, answers: boolean): ButtonKind => (main || answers ? 'secondary' : 'primary');

/**
 * SEC-1: words are sent only when the user has them in view; else the click leads to the field.
 * *Approve* over a blank field approves the plan with no words, under the same condition (FR-13).
 */
export function answerClick(
  inView: boolean,
  words: string,
  answer?: CohorteAnswer,
): { approve: true } | { send: true } | { send: false; blank: boolean } {
  const blank = words.trim() === '';
  if (answer === 'approve' && blank) return inView ? { approve: true } : { send: false, blank: false };
  return inView && canSend(words) ? { send: true } : { send: false, blank };
}
