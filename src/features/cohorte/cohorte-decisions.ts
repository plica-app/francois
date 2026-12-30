// Pure helpers for the decisions of a ticket and its terminal: the words, what shows when, and
// when *Close* asks. Nothing here decides anything: a button's click does, or the user in the terminal.

import type { CohorteClickDecision, CohorteDecision, CohorteTerminal, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import type { CohorteAnswerFailure } from '../../lib/cohorte-answers';
import { needsConfirmation, takesWords } from '../../lib/cohorte-confirm';
import type { ButtonKind } from '../../ui/Button';
import { WORDS } from './cohorte-actions';

/** The verb of each decision; `answer` and `correct` open the terminal. */
export const DECISION_VERBS: Record<CohorteDecision, string> = {
  validate: 'Validate',
  reject: 'Reject',
  ship: 'Ship',
  correct: 'Correct',
  merge: 'Merge',
  defer: 'Defer',
  reframe: 'Reframe',
  abandon: 'Abandon',
  takeOver: 'Take over',
  answer: 'Open the terminal',
  approve: 'Approve',
};

/** A `…` says that a step follows: a confirmation, a field, or a correction typed in the terminal. */
export function decisionLabel(decision: CohorteDecision): string {
  const follows = decision === 'correct' || (decision !== 'answer' && (needsConfirmation(decision) || takesWords(decision)));
  return follows ? `${DECISION_VERBS[decision]}…` : DECISION_VERBS[decision];
}

/** Francois's sentence over Cohorte's words. */
export const CONFIRM_SENTENCES: Partial<Record<CohorteClickDecision, string>> = {
  reject: 'Reject this ticket?',
  ship: 'Ship this ticket?',
  merge: 'Merge this ticket?',
  abandon: 'Abandon this ticket?',
  takeOver: 'Take over this ticket?',
};

export const UNEXPECTED = {
  title: 'Cohorte asked something Francois does not answer',
  untouched: 'Nothing was done',
  confirmed: 'Your confirmation was sent. The ticket shows what Cohorte reports',
} as const;

export const failureText = ({ code, message }: CohorteAnswerFailure): string =>
  code === 'COHORTE_REFUSED' ? `${WORDS.refused} ${message}` : message;

export const ANSWER_ELSEWHERE = 'Answer in the terminal that runs this ticket';
export const CLOSING_QUESTION = 'Closing stops what runs here';

/** `attention`: something is asked. `neutral`: nothing is, so nothing is filled. */
export type DecisionTone = 'attention' | 'neutral';

export interface DecisionButton {
  decision: CohorteDecision;
  label: string;
  variant: ButtonKind;
}

/** The first one's look; *Abandon* is never filled. */
function leadVariant(decision: CohorteDecision, tone: DecisionTone): ButtonKind {
  if (tone === 'neutral') return 'secondary';
  return tone === 'attention' && decision !== 'abandon' ? 'attention' : 'ghost';
}

/** The core's order; only the first one may stand out. */
export function decisionButtons(decisions: CohorteDecision[], tone: DecisionTone): DecisionButton[] {
  return decisions.map((decision, i) => ({
    decision,
    label: decisionLabel(decision),
    variant: i === 0 ? leadVariant(decision, tone) : 'ghost',
  }));
}

/** FR-12: asked, but nothing to choose or to type here: another terminal runs the ticket. A
    `terminalOnly` ask already has its own sentence. */
export function answeredElsewhere(detail: CohorteTicketDetail): boolean {
  const ask = detail.ask;
  if (!ask || (ask.kind !== 'question' && ask.kind !== 'permission' && ask.kind !== 'checkpoint')) return false;
  if (ask.request?.answerable) return false;
  return ask.answers.length === 0 && !ask.terminalOnly && detail.decisions.length === 0 && !detail.terminal;
}

/** An ended terminal takes no input: Tab moves on to *Close* and the decisions. */
export function leavesTerminal(e: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'altKey' | 'metaKey'>, ended: boolean): boolean {
  return ended && e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey;
}

/** *Keep it open* goes with its button, so the focus returns to the terminal. */
export function keepOpen(dismiss: () => void, term: { focus(): void } | null): void {
  dismiss();
  term?.focus();
}

/** A terminal still running: the other decisions are hidden (FR-6). */
export function isLive(terminal: CohorteTerminal | undefined, ended: boolean): boolean {
  return terminal !== undefined && !ended;
}

/** `typed` is `undefined` for a terminal this window did not open (a reload): it counts as typed.
    So does an answer that runs the ticket, from its opening (FR-8). */
export function countsAsTyped(terminal: CohorteTerminal, typed: boolean | undefined): boolean {
  return (terminal.decision === 'answer' && !terminal.follows) || (typed ?? true);
}

export function escapeCloses(terminal: CohorteTerminal, typed: boolean | undefined): boolean {
  return !countsAsTyped(terminal, typed);
}

export function asksBeforeClosing(terminal: CohorteTerminal, typed: boolean | undefined, ended: boolean): boolean {
  return !ended && !terminal.follows && countsAsTyped(terminal, typed);
}

/** The line under the terminal; `null` draws none. */
export function footLine(terminal: CohorteTerminal, typed: boolean | undefined, ended: boolean): string | null {
  if (ended) return 'Cohorte has finished';
  if (!countsAsTyped(terminal, typed)) return 'Esc closes the terminal and changes nothing';
  return terminal.follows ? null : 'What runs here stops if you close this terminal or quit Francois';
}

/** §8: 6 rows to confirm, 10 for a reframe or a correction, which ask for words, 16 to answer. */
export function terminalRows(terminal: CohorteTerminal): number {
  if (terminal.decision === 'answer') return 16;
  return terminal.decision === 'reframe' || terminal.decision === 'correct' ? 10 : 6;
}

/** Frame 87's row. */
const ROW_PX = 22;

/** xterm multiplies `lineHeight` by the measured character height, not by the font size, so the
    value that draws a 22px row comes from the screen as drawn at `lineHeight` 1. `null` while the
    terminal is hidden and measures nothing. */
export function rowLineHeight(screenHeight: number, rows: number, dpr: number): number | null {
  const cell = Math.round((screenHeight * dpr) / rows);
  if (!cell) return null;
  // xterm floors the product, so aim half a device pixel high; it refuses a line height under 1.
  return Math.max(1, (Math.round(ROW_PX * dpr) + 0.5) / cell);
}
