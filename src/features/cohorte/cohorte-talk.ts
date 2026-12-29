// Pure words and rules of a conversation with the product owner (spec §8, FR-5, FR-7, FR-8,
// FR-9). The core decides lanes and states; this only says how they are shown.

import type { CohorteLeadQuestion, CohorteProjectState, CohorteTalk } from '../../../contract/cohorte-tickets';
import type { CohorteFailureText, TalkDraft, TalkPick } from '../../lib/cohorte-talks';
import { isTypingTarget, type KeyTargetLike } from '../../app/shortcut-guard';

export const TALK_WORDS = {
  field: 'Your reply to the product owner',
  need: 'Describe the idea or the bug, in your own words',
  quiet: "The product owner may ask questions, then writes the ticket. It runs on this project's Claude account.",
  chooseFirst: 'Choose the project first.',
  writing: 'The product owner is writing…',
  then: 'The product owner writes the ticket. It comes back here for your validation before anything is built.',
  lost: 'The process that ran this conversation is gone. A reply starts it again.',
  multi: 'Several answers are possible',
  own: 'Your own words…',
  cut: 'Shortened. The rest is in Cohorte.',
  confirm: 'Drop this ticket? The conversation ends and nothing is written.',
  sent: 'Sent. Waiting for Cohorte to report it.',
} as const;

const questions = (n: number) => `${n} question${n === 1 ? '' : 's'}`;

/** A row's coloured words; `null` draws nothing. */
export function talkTitleWords(talk: CohorteTalk): string | null {
  switch (talk.state) {
    case 'asks':
      return talk.questions.length > 0 ? `the product owner · ${questions(talk.questions.length)}` : 'the product owner waits for your reply';
    case 'waits':
      return 'the product owner waits for your reply';
    case 'failed':
      return 'the product owner stopped on an error';
    case 'lost':
      return 'lost · nobody is driving it';
    case 'writing':
      return 'the product owner is writing';
    case 'filed':
      return 'filed';
    case 'unknown':
      return null;
  }
}

/** *Product owner · 1 of 2*; no count for one question, or when the reply is not question by question. */
export function ownerLabel(talk: CohorteTalk, step: number, mode: ReplyMode): string {
  const n = talk.questions.length;
  return mode === 'questions' && n > 1 ? `Product owner · ${step + 1} of ${n}` : 'Product owner';
}

/** Why a project cannot take a new ticket; `null`: it can. */
export function projectBlock(state: CohorteProjectState): string | null {
  if (state.problem?.kind === 'otherAccount') return 'Its tickets are kept by another account. Use "Read them with" first.';
  if (state.read === 'loading') return 'Reading Cohorte';
  if (state.read === 'unavailable') return 'Its tickets cannot be read';
  return state.talks === false ? 'Needs Cohorte 1.12 or later' : null;
}

export function hasAnswer(question: CohorteLeadQuestion, pick: TalkPick | undefined, own: string): boolean {
  const typed = own.trim() !== '';
  if (question.options.length === 0) return typed;
  return !!pick && (pick.chosen.length > 0 || (pick.own && typed));
}

/**
 * FR-8, the one exception to "only the words the user typed": each question, its chosen labels one
 * per line, then the typed words untouched; a blank line between questions.
 */
export function composeReply(asked: CohorteLeadQuestion[], picks: (TalkPick | undefined)[], own: string[]): string {
  return asked
    .map((q, i) => {
      const pick = picks[i];
      const labels = q.options.filter((_, at) => pick?.chosen.includes(at)).map((o) => o.label);
      const typed = (q.options.length === 0 || pick?.own) && own[i]?.trim() ? [own[i]] : [];
      return [q.question, ...labels, ...typed].join('\n');
    })
    .join('\n\n');
}

export type ReplyMode = 'questions' | 'field' | 'writing' | 'none';

/** What a conversation offers to reply with. Only `field` has one answer button (FR-14). */
export function replyMode(talk: CohorteTalk, draft: TalkDraft | undefined): ReplyMode {
  if (talk.state === 'writing') return 'writing';
  if (talk.state === 'filed' || talk.state === 'unknown') return 'none';
  return talk.state === 'asks' && talk.questions.length > 0 && !draft?.free ? 'questions' : 'field';
}

export function failureText({ code, message }: CohorteFailureText): string {
  return code === 'COHORTE_REFUSED' ? `Cohorte refused: ${message}` : message;
}

/** Nothing is typed: the need is blank, or no field is drawn. Escape closes the form only then. */
export function formIsEmpty(need: string, fieldDrawn: boolean): boolean {
  return !fieldDrawn || need.trim() === '';
}

export type FormEscapeKey = Pick<
  KeyboardEvent,
  'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'keyCode' | 'defaultPrevented'
>;

export interface FormEscapeContext {
  need: string;
  fieldDrawn: boolean;
  /** The palette, a modal or Settings is open. */
  overlayOpen: boolean;
  /** Where the focus is, and whether that is inside the form. */
  target: KeyTargetLike | null;
  inForm: boolean;
}

/** FR-2, FR-3: whether this keydown closes the new ticket form. */
export function escapeClosesForm(e: FormEscapeKey, ctx: FormEscapeContext): boolean {
  if (e.key !== 'Escape' || e.defaultPrevented) return false;
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return false;
  // 229: the key code a webview gives a keydown that belongs to an IME composition.
  if (e.isComposing || e.keyCode === 229) return false;
  if (ctx.overlayOpen || !formIsEmpty(ctx.need, ctx.fieldDrawn)) return false;
  const { target, inForm } = ctx;
  if (!target || inForm) return true;
  return !isTypingTarget(target) && target.closest('[role="dialog"], [role="menu"], [role="listbox"]') === null;
}

/** A local `HH:MM`. */
export function talkClock(at: number): string {
  const date = new Date(at);
  return [date.getHours(), date.getMinutes()].map((n) => String(n).padStart(2, '0')).join(':');
}
