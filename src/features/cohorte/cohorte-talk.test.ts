// The words and rules of a conversation with the product owner (spec §8, FR-5, FR-7, FR-8, FR-14).
import { describe, expect, it, vi } from 'vitest';
import type { CohorteLeadQuestion, CohorteProjectState, CohorteTalk, CohorteTalkState } from '../../../contract/cohorte-tickets';
import { notificationBody, talkReason } from '../../../contract/notifications';
import type { TalkDraft } from '../../lib/cohorte-talks';
import { takeEscape } from '../../lib/take-escape';
import {
  composeReply,
  escapeClosesForm,
  failureText,
  formIsEmpty,
  type FormEscapeContext,
  type FormEscapeKey,
  hasAnswer,
  ownerLabel,
  projectBlock,
  replyMode,
  talkTitleWords,
} from './cohorte-talk';

const q = (question: string, over: Partial<CohorteLeadQuestion> = {}): CohorteLeadQuestion => ({
  question,
  multiSelect: false,
  options: [{ label: 'One' }, { label: 'Two' }],
  ...over,
});

const talk = (state: CohorteTalkState, over: Partial<CohorteTalk> = {}): CohorteTalk => ({
  runId: 'r1',
  projectId: 'p1',
  title: 'Block a slot',
  need: 'Block a slot',
  state,
  questions: state === 'asks' ? [q('Who?'), q('When?')] : [],
  tickets: [],
  ...over,
});

describe('row words (§8)', () => {
  it('says what the product owner does, with the number of questions', () => {
    expect(talkTitleWords(talk('asks'))).toBe('the product owner · 2 questions');
    expect(talkTitleWords(talk('asks', { questions: [q('Who?')] }))).toBe('the product owner · 1 question');
    expect(talkTitleWords(talk('waits'))).toBe('the product owner waits for your reply');
    expect(talkTitleWords(talk('failed'))).toBe('the product owner stopped on an error');
    expect(talkTitleWords(talk('lost'))).toBe('lost · nobody is driving it');
    expect(talkTitleWords(talk('writing'))).toBe('the product owner is writing');
  });

  it('keeps Cohorte’s word on a filed row and draws nothing for an unknown one', () => {
    expect(talkTitleWords(talk('filed'))).toBe('filed');
    expect(talkTitleWords(talk('unknown'))).toBeNull();
  });

  it('counts questions in the block label, but not for one', () => {
    expect(ownerLabel(talk('asks'), 0, 'questions')).toBe('Product owner · 1 of 2');
    expect(ownerLabel(talk('asks'), 1, 'questions')).toBe('Product owner · 2 of 2');
    expect(ownerLabel(talk('asks', { questions: [q('Who?')] }), 0, 'questions')).toBe('Product owner');
    expect(ownerLabel(talk('waits'), 0, 'field')).toBe('Product owner');
  });

  it('drops the count while replying freely: the reply is for all the questions', () => {
    expect(ownerLabel(talk('asks'), 1, 'field')).toBe('Product owner');
  });

  it('the notification never carries the conversation’s texts', () => {
    expect((['asks', 'waits', 'failed', 'lost'] as const).map(talkReason)).toEqual([
      'the product owner has questions',
      'the product owner waits for your reply',
      'the product owner stopped on an error',
      'lost, nobody is driving it',
    ]);
    expect(notificationBody('Block a slot', { class: 'attention', kind: 'talk', projectId: 'p1', runId: 'r1', title: 'Block a slot', state: 'asks' })).toBe(
      'Block a slot · the product owner has questions',
    );
  });
});

describe('FR-5: a project that cannot be chosen says why', () => {
  const project = (over: Partial<CohorteProjectState>): CohorteProjectState => ({ projectId: 'p1', read: 'ready', revision: 1, source: 1, talks: true, ...over });

  it('is silent for a readable 1.12 project', () => {
    expect(projectBlock(project({}))).toBeNull();
  });

  it('gives each reason of §8', () => {
    expect(projectBlock(project({ talks: false }))).toBe('Needs Cohorte 1.12 or later');
    expect(projectBlock(project({ problem: { kind: 'otherAccount', accountId: 'a' } }))).toBe(
      'Its tickets are kept by another account. Use "Read them with" first.',
    );
    expect(projectBlock(project({ read: 'unavailable', talks: undefined, problem: { kind: 'unreadable' } }))).toBe('Its tickets cannot be read');
    expect(projectBlock(project({ read: 'loading', talks: undefined }))).toBe('Reading Cohorte');
  });

  it('reads an unavailable project kept by another account as the other account', () => {
    expect(projectBlock(project({ read: 'unavailable', talks: undefined, problem: { kind: 'otherAccount', accountId: 'a' } }))).toContain('another account');
  });
});

describe('FR-7: an answer', () => {
  it('single and multiple choices count as answered', () => {
    expect(hasAnswer(q('a'), { chosen: [0], own: false }, '')).toBe(true);
    expect(hasAnswer(q('a', { multiSelect: true }), { chosen: [0, 1], own: false }, '')).toBe(true);
    expect(hasAnswer(q('a'), undefined, '')).toBe(false);
  });

  it('own words count only when they are chosen and not blank', () => {
    expect(hasAnswer(q('a'), { chosen: [], own: true }, '   ')).toBe(false);
    expect(hasAnswer(q('a'), { chosen: [], own: true }, 'x')).toBe(true);
    expect(hasAnswer(q('a'), { chosen: [], own: false }, 'x')).toBe(false);
  });

  it('a question with no option is only its field', () => {
    expect(hasAnswer(q('a', { options: [] }), undefined, 'x')).toBe(true);
    expect(hasAnswer(q('a', { options: [] }), undefined, ' ')).toBe(false);
  });
});

describe('FR-8: the reply’s text', () => {
  const questions = [q('Who may block?'), q('Which channels?', { multiSelect: true }), q('Anything else?', { options: [] })];

  it('writes each question, its labels one per line, the typed words untouched, a blank line between', () => {
    const picks = [
      { chosen: [1], own: false },
      { chosen: [1, 0], own: true },
      { chosen: [], own: false },
    ];
    const own = ['', '  and  fax  ', 'no\nthanks'];
    expect(composeReply(questions, picks, own)).toBe(
      'Who may block?\nTwo\n\nWhich channels?\nOne\nTwo\n  and  fax  \n\nAnything else?\nno\nthanks',
    );
  });

  it('leaves out typed words that were not chosen, and blank ones', () => {
    expect(composeReply([questions[0]], [{ chosen: [0], own: false }], ['ignored'])).toBe('Who may block?\nOne');
    expect(composeReply([questions[0]], [{ chosen: [0], own: true }], ['  '])).toBe('Who may block?\nOne');
  });
});

describe('FR-9 / FR-14: which field a conversation offers', () => {
  const draft = (over: Partial<TalkDraft> = {}): TalkDraft => ({
    words: '',
    free: false,
    step: 0,
    asked: '',
    picks: [],
    own: {},
    status: 'editing',
    ...over,
  });

  it('questions, unless the user replies freely', () => {
    expect(replyMode(talk('asks'), undefined)).toBe('questions');
    expect(replyMode(talk('asks'), draft({ free: true }))).toBe('field');
  });

  it('waits, failed and lost have one field', () => {
    for (const state of ['waits', 'failed', 'lost'] as const) expect(replyMode(talk(state), undefined)).toBe('field');
  });

  it('asks with no question published falls back to the field', () => {
    expect(replyMode(talk('asks', { questions: [] }), undefined)).toBe('field');
  });

  it('writing, filed and unknown take no reply', () => {
    expect(replyMode(talk('writing'), undefined)).toBe('writing');
    expect(replyMode(talk('filed'), undefined)).toBe('none');
    expect(replyMode(talk('unknown'), undefined)).toBe('none');
  });
});

describe('failures', () => {
  it('only a refusal is prefixed', () => {
    expect(failureText({ code: 'COHORTE_REFUSED', message: 'No.' })).toBe('Cohorte refused: No.');
    expect(failureText({ code: 'COHORTE_ACTION_FAILED', message: 'Another message is being sent.' })).toBe('Another message is being sent.');
  });
});

describe('Escape on the new ticket form (FR-2, FR-3)', () => {
  const key: FormEscapeKey = {
    key: 'Escape',
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    isComposing: false,
    keyCode: 27,
    defaultPrevented: false,
  };
  const target = (tagName: string, inside?: string) => ({
    tagName,
    closest: (selector: string) => (inside && selector.includes(inside) ? {} : null),
  });
  const closes = (over: Partial<FormEscapeContext> = {}, event: Partial<FormEscapeKey> = {}) =>
    escapeClosesForm({ ...key, ...event }, { need: '', fieldDrawn: true, overlayOpen: false, target: null, inForm: false, ...over });

  it.each<[string, Partial<FormEscapeContext>]>([
    ['an empty field', {}],
    ['spaces and line breaks only', { need: '  \n\t ' }],
    ['no field drawn, whatever the draft holds', { need: 'kept', fieldDrawn: false }],
    ['the focus on a button of the view', { target: target('BUTTON') }],
    ['the focus in the field of the form', { target: target('TEXTAREA'), inForm: true }],
    ['the focus on a radio of the form', { target: target('INPUT'), inForm: true }],
  ])('closes with %s', (_name, over) => {
    expect(closes(over)).toBe(true);
  });

  it.each<[string, Partial<FormEscapeContext>]>([
    ['text typed', { need: 'x' }],
    ['text typed, in the field', { need: 'x', target: target('TEXTAREA'), inForm: true }],
    ['the palette, a modal or Settings', { overlayOpen: true }],
    ['a text field outside', { target: target('INPUT') }],
    ['a terminal outside', { target: target('DIV', '.xterm') }],
    ['a dialog outside', { target: target('BUTTON', '[role="dialog"]') }],
    ['a menu outside', { target: target('BUTTON', '[role="menu"]') }],
    ['a listbox outside', { target: target('DIV', '[role="listbox"]') }],
  ])('stays with %s', (_name, over) => {
    expect(closes(over)).toBe(false);
  });

  it.each<[string, Partial<FormEscapeKey>]>([
    ['another key', { key: 'Enter' }],
    ['an Escape already handled', { defaultPrevented: true }],
    ['⌘', { metaKey: true }],
    ['Ctrl', { ctrlKey: true }],
    ['Alt', { altKey: true }],
    ['Shift', { shiftKey: true }],
    ['an IME composition', { isComposing: true }],
    ['an IME key code', { keyCode: 229 }],
  ])('stays on %s', (_name, event) => {
    expect(closes({}, event)).toBe(false);
  });

  it('stays on an Escape another layer (Settings, the roster) took', () => {
    const event = { ...key, preventDefault: () => void (event.defaultPrevented = true) };
    const act = vi.fn();
    takeEscape(event, act);
    expect(act).toHaveBeenCalledOnce();
    expect(event.defaultPrevented).toBe(true);
    // The layer is gone by the time the form hears the event: only the flag stops it.
    expect(closes({}, event)).toBe(false);
  });

  it('takes no other key', () => {
    const act = vi.fn();
    const preventDefault = vi.fn();
    takeEscape({ key: 'Enter', preventDefault }, act);
    expect(act).not.toHaveBeenCalled();
    expect(preventDefault).not.toHaveBeenCalled();
  });

  it('says whether the form is empty, for the Esc hint', () => {
    expect(formIsEmpty(' \n', true)).toBe(true);
    expect(formIsEmpty('x', true)).toBe(false);
    expect(formIsEmpty('x', false)).toBe(true);
  });
});
