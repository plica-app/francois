// Pure helpers for the decisions of a ticket and its terminal: the words, what shows when, and
// when *Close* asks. Nothing here decides anything; the user types it in the terminal.

import type { CohorteDecision, CohorteTerminal, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import type { ButtonKind } from '../../ui/Button';

const DECISION_LABELS: Record<CohorteDecision, string> = {
  validate: 'Validate…',
  reject: 'Reject…',
  ship: 'Ship…',
  merge: 'Merge…',
  defer: 'Defer…',
  reframe: 'Reframe…',
  abandon: 'Abandon…',
  takeOver: 'Take over…',
  answer: 'Open the terminal',
};

export const DECISIONS_HINT = 'Opens a terminal, where you type the decision';
export const ANSWER_ELSEWHERE = 'Answer in the terminal that runs this ticket';
export const CLOSING_QUESTION = 'Closing stops what runs here';

/** `attention`: inside an ask. `quiet`: beside an answer, which holds the filled button.
    `neutral`: the pull request block, or no block of its own. */
export type DecisionTone = 'attention' | 'quiet' | 'neutral';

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
    label: DECISION_LABELS[decision],
    variant: i === 0 ? leadVariant(decision, tone) : 'ghost',
  }));
}

/** FR-12: asked, but nothing to choose or to type here: another terminal runs the ticket. A
    `terminalOnly` ask already has its own sentence. */
export function answeredElsewhere(detail: CohorteTicketDetail): boolean {
  const ask = detail.ask;
  if (!ask || (ask.kind !== 'question' && ask.kind !== 'permission' && ask.kind !== 'checkpoint')) return false;
  return ask.answers.length === 0 && !ask.terminalOnly && detail.decisions.length === 0 && !detail.terminal;
}

/** The box of a ticket with neither an ask nor a pull request block to hold it (FR-7). A refusal
    alone opens it too: the reread after it may leave nothing else to show (FR-10). */
export function showsDecisionBox(detail: CohorteTicketDetail, error: string | null, inPr: boolean): boolean {
  return !detail.ask && !inPr && (detail.decisions.length > 0 || !!detail.terminal || error !== null);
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

/** §8: 6 rows to confirm, 10 for a reframe, which asks for words, 16 to answer. */
export function terminalRows(terminal: CohorteTerminal): number {
  if (terminal.decision === 'answer') return 16;
  return terminal.decision === 'reframe' ? 10 : 6;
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
