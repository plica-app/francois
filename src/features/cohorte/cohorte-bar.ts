// The order of the bottom bar (FR-10) and what a click on an answer does (FR-11).

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { canSend } from '../../lib/cohorte-answers';
import { decisionButtons, type DecisionButton } from './cohorte-decisions';

export interface BarDecisions {
  /** Left, quiet. */
  quiet: DecisionButton[];
  /** Right: the core's first, when there is no answer and it is not *Abandon*. */
  main: DecisionButton | null;
}

export function barDecisions(detail: CohorteTicketDetail, terminalLive: boolean): BarDecisions {
  const buttons = terminalLive ? [] : decisionButtons(detail.decisions, detail.ask ? 'attention' : 'neutral');
  const main = (detail.ask?.answers.length ?? 0) === 0 && buttons[0] && buttons[0].decision !== 'abandon' ? buttons[0] : null;
  return { quiet: buttons.filter((b) => b !== main).map((b) => ({ ...b, variant: 'ghost' })), main };
}

/** SEC-1: words are sent only when the user has them in view; else the click leads to the field. */
export function answerClick(inView: boolean, words: string): { send: true } | { send: false; blank: boolean } {
  return inView && canSend(words) ? { send: true } : { send: false, blank: words.trim() === '' };
}
