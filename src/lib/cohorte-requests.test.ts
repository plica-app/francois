// The drafts of a stage's request (FR-12, FR-14, FR-15): what counts as the answer to a question,
// how many are left, what is sent, and what a later read leaves of a draft.
import { describe, expect, it } from 'vitest';
import { COHORTE_WORDS_MAX, type CohorteStageRequest, type CohorteTicketAsk } from '../../contract/cohorte-tickets';
import {
  chooseOption,
  GONE_MESSAGE,
  left,
  mergeNotice,
  newDraft,
  NOT_CONFIRMED,
  noticeOf,
  payload,
  questionProblem,
  settleRequest,
  STILL_WAITS,
  unusedPart,
  writeWords,
  type RequestDraft,
} from './cohorte-requests';

const option = (label: string) => ({ label });
const SINGLE = { question: 'Which separator?', multiSelect: false, options: [option('Semicolon'), option('Comma')] };
const MULTI = { question: 'Which columns?', multiSelect: true, options: [option('Name'), option('Phone'), option('Notes')] };
const OPEN = { question: 'What title?', multiSelect: false, options: [] };
const REQUEST: CohorteStageRequest = { id: 'r1', questions: [SINGLE, MULTI, OPEN], answerable: true };
const one = (q = SINGLE): CohorteStageRequest => ({ id: 'r1', questions: [q], answerable: true });
const WORDS = '  "a" %PATH% & b\n\tc 🎉  ';

describe('what the answer to a question is (FR-12)', () => {
  it('chooses nothing beforehand', () => {
    expect(left(newDraft(REQUEST))).toBe(3);
    expect(payload(newDraft(REQUEST))).toBeNull();
  });

  it('takes the last one touched, a choice or the words, and keeps the other', () => {
    let d = chooseOption(newDraft(one()), 0, 1);
    expect(payload(d)).toEqual([{ chosen: [1] }]);
    d = writeWords(d, 0, WORDS);
    expect(payload(d)).toEqual([{ chosen: [], words: WORDS }]);
    expect(unusedPart(SINGLE, d.answers[0])).toBe('choice');
    d = chooseOption(d, 0, 0);
    expect(payload(d)).toEqual([{ chosen: [0] }]);
    expect(unusedPart(SINGLE, d.answers[0])).toBe('words');
    expect(d.answers[0].words).toBe(WORDS);
    d = writeWords(d, 0, 'x');
    expect(payload(d)).toEqual([{ chosen: [], words: 'x' }]);
  });

  it('gives the answer back to the choice when the field is emptied', () => {
    let d = writeWords(chooseOption(newDraft(one()), 0, 1), 0, 'x');
    d = writeWords(d, 0, '');
    expect(payload(d)).toEqual([{ chosen: [1] }]);
    expect(unusedPart(SINGLE, d.answers[0])).toBeNull();
  });

  it('does not send blank words that are the answer', () => {
    expect(payload(writeWords(chooseOption(newDraft(one()), 0, 1), 0, '  '))).toBeNull();
  });

  it('takes the checked ones in the order shown, plus the words that are not blank', () => {
    let d = chooseOption(chooseOption(newDraft(one(MULTI)), 0, 2), 0, 0);
    expect(payload(d)).toEqual([{ chosen: [0, 2] }]);
    d = writeWords(d, 0, '   ');
    expect(payload(d)).toEqual([{ chosen: [0, 2] }]);
    d = writeWords(d, 0, WORDS);
    expect(payload(d)).toEqual([{ chosen: [0, 2], words: WORDS }]);
    d = chooseOption(chooseOption(d, 0, 0), 0, 2);
    expect(payload(d)).toEqual([{ chosen: [], words: WORDS }]);
    expect(unusedPart(MULTI, d.answers[0])).toBeNull();
  });

  it('takes the words of a question with no choices', () => {
    expect(payload(writeWords(newDraft(one(OPEN)), 0, 'Agenda'))).toEqual([{ chosen: [], words: 'Agenda' }]);
    expect(payload(writeWords(newDraft(one(OPEN)), 0, ' '))).toBeNull();
  });

  it('counts the questions left and sends one answer each, in order', () => {
    let d = chooseOption(newDraft(REQUEST), 0, 0);
    expect(left(d)).toBe(2);
    d = chooseOption(d, 1, 1);
    expect(left(d)).toBe(1);
    expect(payload(d)).toBeNull();
    d = writeWords(d, 2, WORDS);
    expect(left(d)).toBe(0);
    expect(payload(d)).toEqual([{ chosen: [0] }, { chosen: [1] }, { chosen: [], words: WORDS }]);
  });

  it('refuses a hidden control character and words over the limit in total', () => {
    const bad = writeWords(newDraft(one(OPEN)), 0, 'a\u0007');
    expect(payload(bad)).toBeNull();
    expect(questionProblem(bad, 0)).toBe('The text holds a hidden control character. Remove it to send.');
    const half = 'a'.repeat(COHORTE_WORDS_MAX / 2 + 1);
    const two: CohorteStageRequest = { id: 'r', questions: [OPEN, { ...OPEN, question: 'Other?' }], answerable: true };
    const long = writeWords(writeWords(newDraft(two), 0, half), 1, half);
    expect(left(long)).toBe(0);
    expect(payload(long)).toBeNull();
    expect(questionProblem(long, 1)).toBe('Too long by 2 characters.');
    expect(questionProblem(newDraft(two), 0)).toBeNull();
  });

  it('shows no problem for words that are not used', () => {
    const d = chooseOption(writeWords(newDraft(one()), 0, 'a\u0007'), 0, 0);
    expect(unusedPart(SINGLE, d.answers[0])).toBe('words');
    expect(questionProblem(d, 0)).toBeNull();
  });
});

const ask = (request?: CohorteStageRequest): CohorteTicketAsk => ({ kind: 'question', questions: [], answers: [], request });
const sent = (at: number): RequestDraft => ({ ...chooseOption(newDraft(one()), 0, 0), status: 'sent', sentAt: at });

describe('what a read leaves of a draft (FR-14, FR-15)', () => {
  const typed = writeWords(chooseOption(newDraft(one()), 0, 1), 0, 'mine');

  it('keeps it while the request is there, or when the second read gave none', () => {
    expect(settleRequest(typed, ask(one()), 0)).toEqual({ draft: typed });
    expect(settleRequest(typed, ask(), 0)).toEqual({ draft: typed });
  });

  it('keeps a draft being sent whatever the read says', () => {
    const busy: RequestDraft = { ...typed, status: 'busy' };
    expect(settleRequest(busy, undefined, 0)).toEqual({ draft: busy });
  });

  it('gives a notice with what was typed when the request is gone or replaced', () => {
    for (const next of [undefined, ask({ ...one(), id: 'r2' }), { kind: 'checkpoint' as const, questions: [], answers: [] }]) {
      expect(settleRequest(typed, next, 0)).toEqual({
        draft: null,
        notice: { message: GONE_MESSAGE, entries: [{ question: 'Which separator?', chosen: ['Comma'], words: 'mine' }] },
      });
    }
  });

  it('gives none when nothing was chosen or typed', () => {
    const untouched = chooseOption(chooseOption(newDraft(one(MULTI)), 0, 0), 0, 0);
    expect(settleRequest(untouched, undefined, 0)).toEqual({ draft: null });
  });

  it('gives none for an answer that was sent and taken', () => {
    expect(settleRequest(sent(100), undefined, 200)).toEqual({ draft: null });
  });

  it('makes a sent answer editable once a read 10 s later still shows the request', () => {
    const d = sent(100);
    expect(settleRequest(d, ask(one()), 10_099)).toEqual({ draft: d });
    const later = settleRequest(d, ask(one()), 10_100).draft;
    expect(later).toMatchObject({ status: 'editing', failure: STILL_WAITS });
    expect(settleRequest(later!, undefined, 20_000)).toEqual({ draft: null });
  });

  it('never says nothing was sent once Cohorte took an answer, even edited since', () => {
    const later = settleRequest(sent(100), ask(one()), 10_100).draft!;
    const again = writeWords(later, 0, 'other');
    expect(again.failure).toBeUndefined();
    expect(settleRequest(again, undefined, 20_000).notice?.message).not.toBe(GONE_MESSAGE);
    expect(settleRequest(later, ask({ ...one(), id: 'r2' }), 20_000)).toEqual({ draft: null });
  });

  it('keeps what was changed after a taken answer when its request goes', () => {
    const later = settleRequest(sent(100), ask(one()), 10_100).draft!;
    const notice = {
      message: 'This question no longer waits. What you changed after sending was not sent.',
      entries: [{ question: 'Which separator?', chosen: ['Semicolon'], words: 'new words' }],
    };
    const changed = writeWords(later, 0, 'new words');
    expect(settleRequest(changed, undefined, 20_000)).toEqual({ draft: null, notice });
    expect(settleRequest(chooseOption(later, 0, 1), undefined, 20_000).notice?.entries[0].chosen).toEqual(['Comma']);
    const unconfirmed: RequestDraft = { ...changed, failure: { code: 'INTERNAL', message: NOT_CONFIRMED } };
    expect(settleRequest(unconfirmed, undefined, 20_000).notice?.message).toBe(NOT_CONFIRMED);
  });

  it('counts no change for a click on the choice that is already the answer', () => {
    const later = settleRequest(sent(100), ask(one()), 10_100).draft!;
    expect(chooseOption(later, 0, 0)).toBe(later);
  });

  it('starts again from not changed once the answer is taken again', () => {
    const changed = writeWords(settleRequest(sent(100), ask(one()), 10_100).draft!, 0, 'new');
    const again = settleRequest({ ...changed, status: 'sent', sentAt: 20_000 }, ask(one()), 30_000).draft!;
    expect(settleRequest(again, undefined, 40_000)).toEqual({ draft: null });
  });

  it('never says nothing was sent about a send Cohorte did not confirm', () => {
    const message = 'Cohorte did not confirm. The ticket shows what it reports.';
    const d: RequestDraft = { ...typed, failure: { code: 'COHORTE_ACTION_FAILED', message } };
    expect(settleRequest(d, undefined, 0).notice?.message).toBe(message);
    const refused: RequestDraft = { ...typed, failure: { code: 'COHORTE_REFUSED', message: 'no' } };
    expect(settleRequest(refused, undefined, 0).notice?.message).toBe(GONE_MESSAGE);
  });

  it('keeps the earlier words when a second notice arrives', () => {
    const first = noticeOf(typed, GONE_MESSAGE);
    expect(mergeNotice(first, noticeOf(typed, 'x')).entries).toHaveLength(2);
    expect(mergeNotice(undefined, first)).toEqual(first);
  });
});
