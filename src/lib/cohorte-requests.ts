// The drafts of a stage's request (FR-12, FR-14, FR-15): what counts as the answer to a question,
// what is sent, and what a later read leaves of a draft. Pure; the store holds the drafts.

import {
  COHORTE_WORDS_MAX,
  type CohorteQuestionAnswer,
  type CohorteStageQuestion,
  type CohorteStageRequest,
  type CohorteTicketAsk,
} from '../../contract/cohorte-tickets';
import { canSend, SETTLE_MS, wordsProblem, type CohorteAnswerFailure } from './cohorte-answers';

export const GONE_MESSAGE = 'This question was answered elsewhere, or its stage has ended. Nothing was sent.';
const CHANGES_NOT_SENT = 'This question no longer waits. What you changed after sending was not sent.';
export const NOT_CONFIRMED ='Cohorte did not confirm. The ticket shows what it reports.';

export const STILL_WAITS: CohorteAnswerFailure = {
  code: 'STILL_WAITS',
  message: 'Cohorte took your answer, but the question still waits here.',
};

export interface QuestionDraft {
  /** Indexes in `options`. */
  chosen: number[];
  /** Exactly what the field holds. */
  words: string;
  /** With one choice possible: the words were touched after the choice. */
  ownLast: boolean;
}

export interface RequestDraft {
  /** The request as it was on screen, so its texts outlive it. */
  request: CohorteStageRequest;
  /** One per question. */
  answers: QuestionDraft[];
  status: 'editing' | 'busy' | 'sent';
  /** When Cohorte took the answers. */
  sentAt?: number;
  /** Cohorte already took an answer for this request, which still waited: kept through edits. */
  taken?: boolean;
  /** Edited since Cohorte took it: those changes were not sent. */
  changed?: boolean;
  failure?: CohorteAnswerFailure;
}

export interface GoneEntry {
  question: string;
  chosen: string[];
  words: string;
}

export interface GoneNotice {
  message: string;
  entries: GoneEntry[];
}

export const newDraft = (request: CohorteStageRequest): RequestDraft => ({
  request,
  answers: request.questions.map(() => ({ chosen: [], words: '', ownLast: false })),
  status: 'editing',
});

/** *Still waits* stops being true of words the user has changed. */
function edited(draft: RequestDraft, index: number, change: (a: QuestionDraft) => QuestionDraft): RequestDraft {
  const next = change(draft.answers[index]);
  if (next === draft.answers[index]) return draft;
  const failure = draft.failure?.code === STILL_WAITS.code ? undefined : draft.failure;
  return { ...draft, failure, changed: draft.taken, answers: draft.answers.map((a, i) => (i === index ? next : a)) };
}

export function chooseOption(draft: RequestDraft, index: number, option: number): RequestDraft {
  const multi = draft.request.questions[index].multiSelect;
  return edited(draft, index, (a) => {
    // A click on the radio that is already the answer changes nothing.
    if (!multi) return a.chosen[0] === option && !a.ownLast ? a : { ...a, chosen: [option], ownLast: false };
    const chosen = a.chosen.includes(option) ? a.chosen.filter((c) => c !== option) : [...a.chosen, option];
    return { ...a, chosen: chosen.sort((x, y) => x - y) };
  });
}

export const writeWords = (draft: RequestDraft, index: number, words: string): RequestDraft =>
  edited(draft, index, (a) => ({ ...a, words, ownLast: words !== '' }));

/** The answer to one question, or `null` while there is none that can be sent. */
export function answerFor(question: CohorteStageQuestion, draft: QuestionDraft): CohorteQuestionAnswer | null {
  const { chosen, words, ownLast } = draft;
  const own = question.options.length === 0 || (!question.multiSelect && ownLast);
  if (own) return canSend(words) ? { chosen: [], words } : null;
  if (!question.multiSelect) return chosen.length === 1 ? { chosen } : null;
  if (words.trim() === '') return chosen.length > 0 ? { chosen } : null;
  return wordsProblem(words) === null ? { chosen, words } : null;
}

/** With one choice possible and both touched: which of the two is not the answer. */
export function unusedPart(question: CohorteStageQuestion, draft: QuestionDraft): 'choice' | 'words' | null {
  if (question.multiSelect || question.options.length === 0 || draft.chosen.length === 0 || draft.words === '') return null;
  return draft.ownLast ? 'choice' : 'words';
}

export const left = (draft: RequestDraft): number =>
  draft.request.questions.filter((q, i) => answerFor(q, draft.answers[i]) === null).length;

const sentLength = (draft: RequestDraft): number =>
  draft.request.questions.reduce((n, q, i) => n + (answerFor(q, draft.answers[i])?.words?.length ?? 0), 0);

/** What `francois:cohorte:answerQuestion` takes, or `null` while it cannot be sent. */
export function payload(draft: RequestDraft): CohorteQuestionAnswer[] | null {
  const answers = draft.request.questions.map((q, i) => answerFor(q, draft.answers[i]));
  if (answers.some((a) => a === null) || sentLength(draft) > COHORTE_WORDS_MAX) return null;
  return answers as CohorteQuestionAnswer[];
}

/** Why the words under question `index` cannot be sent. */
export function questionProblem(draft: RequestDraft, index: number): string | null {
  const { words } = draft.answers[index];
  if (words === '' || unusedPart(draft.request.questions[index], draft.answers[index]) === 'words') return null;
  const own = wordsProblem(words);
  if (own) return own;
  const over = sentLength(draft) - COHORTE_WORDS_MAX;
  return over > 0 ? `Too long by ${over} character${over === 1 ? '' : 's'}.` : null;
}

export function noticeOf(draft: RequestDraft, message: string): GoneNotice {
  const entries = draft.request.questions.flatMap((q, i) => {
    const { chosen, words } = draft.answers[i];
    if (chosen.length === 0 && words === '') return [];
    return [{ question: q.question, chosen: chosen.map((c) => q.options[c]?.label ?? ''), words }];
  });
  return { message, entries };
}

export const mergeNotice = (prev: GoneNotice | undefined, next: GoneNotice): GoneNotice => ({
  message: next.message,
  entries: [...(prev?.entries ?? []), ...next.entries],
});

/** Whether a failed send may have been taken: then "nothing was sent" cannot be said. */
const unconfirmed = ({ code, message }: CohorteAnswerFailure) => code === 'INTERNAL' || message === NOT_CONFIRMED;

export interface Settled {
  /** `null`: the draft is dropped. */
  draft: RequestDraft | null;
  notice?: GoneNotice;
}

/** What a read of the ticket, started at `readAt`, leaves of its draft. */
export function settleRequest(draft: RequestDraft, ask: CohorteTicketAsk | undefined, readAt: number): Settled {
  if (draft.status === 'busy') return { draft };
  const question = ask?.kind === 'question' ? ask : undefined;
  // The second read failed: nothing says the request is gone.
  if (question && !question.request) return { draft };
  if (question?.request?.id === draft.request.id) {
    if (draft.status !== 'sent' || readAt - (draft.sentAt ?? 0) < SETTLE_MS) return { draft };
    return { draft: { ...draft, status: 'editing', sentAt: undefined, taken: true, changed: false, failure: STILL_WAITS } };
  }
  if (draft.status === 'sent' || (draft.taken && !draft.changed)) return { draft: null };
  const failed = draft.failure;
  const gone = draft.taken ? CHANGES_NOT_SENT : GONE_MESSAGE;
  const notice = noticeOf(draft, failed && unconfirmed(failed) ? failed.message : gone);
  return notice.entries.length > 0 ? { draft: null, notice } : { draft: null };
}
