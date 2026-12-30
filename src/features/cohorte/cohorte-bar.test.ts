// The order of the bottom bar (FR-10) and what a click on an answer does (FR-11).
import { describe, expect, it } from 'vitest';
import type {
  CohorteAsk,
  CohorteDecision,
  CohorteRedChecks,
  CohorteRepair,
  CohorteTicketAsk,
  CohorteTicketDetail,
} from '../../../contract/cohorte-tickets';
import { chooseOption, newDraft, type RequestDraft } from '../../lib/cohorte-requests';
import { answerClick, barDecisions, questionButton, questionMessages, repairBar, repairVariant } from './cohorte-bar';

const ask = (kind: CohorteAsk, over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({ kind, questions: [], answers: [], ...over });
const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});

const split = (over: Partial<CohorteTicketDetail>, live = false) => {
  const { quiet, main } = barDecisions(detail(over), live);
  return { quiet: quiet.map((b) => `${b.decision}:${b.variant}`), main: main.map((b) => `${b.decision}:${b.variant}`) };
};

describe('barDecisions', () => {
  it.each<[CohorteAsk, CohorteDecision]>([
    ['validate', 'validate'],
    ['checkpoint', 'ship'],
    ['question', 'answer'],
    ['permission', 'answer'],
    ['lead', 'reframe'],
    ['failed', 'takeOver'],
    ['lost', 'takeOver'],
  ])('fills the first decision of a %s ask, on the right, with the others quiet', (kind, first) => {
    expect(split({ ask: ask(kind), decisions: [first, 'abandon'] })).toEqual({ quiet: ['abandon:ghost'], main: [`${first}:attention`] });
  });

  it('never makes Abandon the main one', () => {
    expect(split({ ask: ask('failed'), decisions: ['abandon'] })).toEqual({ quiet: ['abandon:ghost'], main: [] });
    expect(split({ ask: ask('failed'), decisions: ['abandon', 'defer'] })).toEqual({ quiet: ['abandon:ghost', 'defer:ghost'], main: [] });
  });

  it('keeps every decision quiet beside answers', () => {
    expect(split({ ask: ask('checkpoint', { answers: ['reply', 'approve'] }), decisions: ['defer', 'abandon'] })).toEqual({
      quiet: ['defer:ghost', 'abandon:ghost'],
      main: [],
    });
  });

  it('outlines the main one with no ask', () => {
    expect(split({ decisions: ['merge'] })).toEqual({ quiet: [], main: ['merge:secondary'] });
  });

  it('offers none while a terminal runs', () => {
    expect(split({ ask: ask('checkpoint'), decisions: ['ship', 'correct'] }, true)).toEqual({ quiet: [], main: [] });
  });
});

describe('checkpoint 3 (FR-15)', () => {
  it('puts Correct just before Ship, the filled one, and leaves Abandon quiet', () => {
    expect(split({ ask: ask('checkpoint', { checkpoint: 3 }), decisions: ['ship', 'correct', 'abandon'] })).toEqual({
      quiet: ['abandon:ghost'],
      main: ['correct:secondary', 'ship:attention'],
    });
  });
});

describe('Repair (FR-13)', () => {
  const red = (repair: CohorteRepair, pr = 7): CohorteRedChecks => ({ pr, failed: [], other: [], repair });

  it('is offered only for start, and confirms only the pull request asked about', () => {
    expect(repairBar(red('start'), null)).toBe('offer');
    expect(repairBar(red('start'), 7)).toBe('confirm');
    expect(repairBar(red('start', 8), 7)).toBe('offer');
    expect(repairBar(undefined, null)).toBeNull();
    for (const r of ['ask', 'off', 'other', 'gone', 'unpushed', 'late', 'elsewhere', 'unknown'] as const) {
      expect(repairBar(red(r), null)).toBeNull();
    }
  });

  it('is never filled beside Merge or an answer', () => {
    expect(repairVariant(true, false)).toBe('secondary');
    expect(repairVariant(false, true)).toBe('secondary');
    expect(repairVariant(false, false)).toBe('primary');
  });
});

const question = (text: string) => ({ question: text, multiSelect: false, options: [{ label: 'Yes' }] });
const request = { id: 'r1', answerable: true, questions: [question('a'), question('b'), question('c')] };
const asking = detail({ ask: ask('question', { request }) });
const empty = newDraft(request);
const complete = [0, 1, 2].reduce((d, i) => chooseOption(d, i, 0), empty);
const drafts: Record<string, RequestDraft> = {
  empty,
  complete,
  busy: { ...complete, status: 'busy' },
  sent: { ...complete, status: 'sent', sentAt: 0 },
};

describe('questionButton (FR-13)', () => {
  it.each<[string, boolean, boolean, boolean, string]>([
    // draft, in view, busy, disabled, count
    ['empty', true, false, true, '3 of 3 left'],
    ['empty', false, false, false, '3 of 3 left'],
    ['complete', true, false, false, 'All 3 answered'],
    ['complete', false, false, false, 'All 3 answered'],
    ['busy', true, true, false, 'All 3 answered'],
    ['busy', false, true, false, 'All 3 answered'],
    ['sent', true, false, true, 'All 3 answered'],
    ['sent', false, false, true, 'All 3 answered'],
  ])('%s draft, in view %s', (name, inView, busy, disabled, count) => {
    expect(questionButton(asking, drafts[name], inView, false)).toEqual({ busy, disabled, count });
  });

  it('is disabled while another action runs', () => {
    expect(questionButton(asking, complete, true, true)?.disabled).toBe(true);
  });

  it('is absent without an answerable request', () => {
    expect(questionButton(detail(), undefined, true, false)).toBeNull();
    expect(questionButton(detail({ ask: ask('question', { request: { ...request, answerable: false } }) }), undefined, true, false)).toBeNull();
  });
});

describe('questionMessages (FR-14)', () => {
  it('says nothing about a draft being written or sent off', () => {
    expect(questionMessages(undefined)).toBeNull();
    expect(questionMessages(empty)).toBeNull();
    expect(questionMessages(drafts.busy)).toBeNull();
  });

  it('says it was sent', () => {
    expect(questionMessages(drafts.sent)).toEqual({ sent: true, failure: null });
  });

  it('gives the failure, naming a refusal by Cohorte', () => {
    expect(questionMessages({ ...empty, failure: { code: 'INTERNAL', message: 'm' } })).toEqual({ sent: false, failure: 'm' });
    expect(questionMessages({ ...empty, failure: { code: 'COHORTE_REFUSED', message: 'no' } })).toEqual({
      sent: false,
      failure: 'Cohorte refused: no',
    });
  });
});

describe('answerClick (SEC-1)', () => {
  it('sends the words unchanged when they are in view and can be sent', () => {
    expect(answerClick(true, '  go  ')).toEqual({ send: true });
  });

  it('goes to the field, saying so when blank', () => {
    expect(answerClick(true, '  \n')).toEqual({ send: false, blank: true });
    expect(answerClick(false, '')).toEqual({ send: false, blank: true });
    expect(answerClick(false, 'go')).toEqual({ send: false, blank: false });
  });

  it('approves a blank field in one click, only with the plan in view (FR-13)', () => {
    expect(answerClick(true, '  \n', 'approve')).toEqual({ approve: true });
    expect(answerClick(false, '', 'approve')).toEqual({ send: false, blank: false });
    expect(answerClick(true, 'go', 'approve')).toEqual({ send: true });
    expect(answerClick(true, '', 'reply')).toEqual({ send: false, blank: true });
  });

  it('goes to the field, without that sentence, when the words are too long or hold a control character', () => {
    expect(answerClick(true, 'x'.repeat(6001))).toEqual({ send: false, blank: false });
    expect(answerClick(true, 'a\u0007')).toEqual({ send: false, blank: false });
  });
});
