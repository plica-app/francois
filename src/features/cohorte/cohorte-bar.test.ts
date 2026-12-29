// The order of the bottom bar (FR-10) and what a click on an answer does (FR-11).
import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohorteDecision, CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { answerClick, barDecisions } from './cohorte-bar';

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
  return { quiet: quiet.map((b) => `${b.decision}:${b.variant}`), main: main && `${main.decision}:${main.variant}` };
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
    expect(split({ ask: ask(kind), decisions: [first, 'abandon'] })).toEqual({ quiet: ['abandon:ghost'], main: `${first}:attention` });
  });

  it('never makes Abandon the main one', () => {
    expect(split({ ask: ask('failed'), decisions: ['abandon'] })).toEqual({ quiet: ['abandon:ghost'], main: null });
    expect(split({ ask: ask('failed'), decisions: ['abandon', 'defer'] })).toEqual({ quiet: ['abandon:ghost', 'defer:ghost'], main: null });
  });

  it('keeps every decision quiet beside answers', () => {
    expect(split({ ask: ask('checkpoint', { answers: ['reply', 'approve'] }), decisions: ['defer', 'abandon'] })).toEqual({
      quiet: ['defer:ghost', 'abandon:ghost'],
      main: null,
    });
  });

  it('outlines the main one with no ask', () => {
    expect(split({ decisions: ['merge'] })).toEqual({ quiet: [], main: 'merge:secondary' });
  });

  it('offers none while a terminal runs', () => {
    expect(split({ ask: ask('checkpoint'), decisions: ['ship'] }, true)).toEqual({ quiet: [], main: null });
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

  it('goes to the field, without that sentence, when the words are too long or hold a control character', () => {
    expect(answerClick(true, 'x'.repeat(6001))).toEqual({ send: false, blank: false });
    expect(answerClick(true, 'a\u0007')).toEqual({ send: false, blank: false });
  });
});
