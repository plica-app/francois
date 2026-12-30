// What the ask block shows to answer a ticket (spec §8): which field, buttons and words, and what
// the chord sends. The core decides which answers exist (`ask.answers`).

import type { CohorteAnswer, CohorteTicketAsk } from '../../../contract/cohorte-tickets';
import { heldBack, wordsProblem, type CohorteDraft } from '../../lib/cohorte-answers';
import type { ButtonKind } from '../../ui/Button';
import { WORDS } from './cohorte-actions';

export const ANSWER_WORDS = {
  field: 'Your words',
  optional: 'optional to approve',
  writeFirst: 'Write your words first.',
  planIntro: 'The lead wrote the plan. Approve it, or reply to the lead to change it. Your words are recorded as your decision.',
  terminalOnly: 'Cohorte takes this answer only in a terminal.',
  sent: 'Sent. Waiting for Cohorte to report it.',
} as const;

/**
 * What ⌘⏎ sends (FR-9), and the only place that knows it: the answer of a lone button. With two,
 * the user clicks the one they mean, so a correction is never sent as an approval by habit.
 */
export function chordAnswer(answers: CohorteAnswer[]): CohorteAnswer | null {
  return answers.length === 1 ? answers[0] : null;
}

/** `chordAnswer`, or nothing while refused words face another ask. */
export function chordToSend(ask: CohorteTicketAsk | undefined, draft: CohorteDraft | undefined): CohorteAnswer | null {
  return heldBack(draft, ask) ? null : chordAnswer(ask?.answers ?? []);
}

interface KeyPress {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  isComposing: boolean;
  keyCode: number;
  repeat: boolean;
}

/** ⌘⏎ or Ctrl+⏎, never from a key that is composing a character. */
export function isSendChord(e: KeyPress): boolean {
  if (e.key !== 'Enter' || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return false;
  return !e.isComposing && e.keyCode !== 229 && !e.repeat;
}

/** The command the words are relayed to, shown at checkpoint 1 only. */
export function relayLine(id: string, answers: CohorteAnswer[]): string | null {
  return answers.includes('approve') ? `Relayed as your words: cohorte checkpoint ${id} approve --detach --note "…"` : null;
}

function placeholder(ask: CohorteTicketAsk): string {
  if (ask.kind === 'lead') return 'Your reply to the lead';
  if (ask.answers.includes('approve')) return 'Say what to change, or what you agree to';
  if (ask.answers.includes('continue')) return 'Your words — required to continue or to correct';
  return 'Your words — required to correct';
}

const LABELS: Record<CohorteAnswer, string> = { reply: 'Reply to the lead', approve: 'Approve', correct: 'Correct', continue: 'Continue' };

export interface AnswerButton {
  answer: CohorteAnswer;
  label: string;
  variant: ButtonKind;
  shortcut: string | undefined;
  disabled: boolean;
  busy: boolean;
}

export interface AnswerView {
  terminalOnly: boolean;
  field: { placeholder: string; readOnly: boolean } | null;
  buttons: AnswerButton[];
  /** Why the words cannot be sent. */
  problem: string | null;
  sent: boolean;
  failure: string | null;
}

export function answerView(ask: CohorteTicketAsk | undefined, draft: CohorteDraft | undefined, acting: boolean): AnswerView {
  const answers = ask?.answers ?? [];
  const terminalOnly = ask?.terminalOnly === true;
  const words = draft?.words ?? '';
  const status = draft?.status ?? 'editing';
  const failure = draft?.failure;
  const chord = chordToSend(ask, draft);
  // A ticket that moved on leaves a failed draft with nothing to send: its text stays in reach.
  const orphaned = answers.length === 0 && !terminalOnly && !!failure;
  const field =
    ask && answers.length > 0
      ? { placeholder: placeholder(ask), readOnly: status !== 'editing' }
      : orphaned
        ? { placeholder: ANSWER_WORDS.field, readOnly: false }
        : null;
  return {
    terminalOnly,
    field,
    buttons: answers.map((answer, i) => ({
      answer,
      label: ask?.kind === 'lead' && answer === 'reply' ? 'Reply' : LABELS[answer],
      variant: i === answers.length - 1 ? 'attention' : 'secondary',
      shortcut: answer === chord ? '⌘⏎' : undefined,
      busy: status === 'busy' && draft?.answer === answer,
      // The busy button is not `disabled`: it keeps its own loader and `Button` disables it. Blank or
      // unsendable words do not disable: the click leads to the field (`answerClick`).
      disabled: !(status === 'busy' && draft?.answer === answer) && (status !== 'editing' || acting),
    })),
    problem: field ? wordsProblem(words) : null,
    sent: status === 'sent',
    failure: failure ? (failure.code === 'COHORTE_REFUSED' ? `${WORDS.refused} ${failure.message}` : failure.message) : null,
  };
}
