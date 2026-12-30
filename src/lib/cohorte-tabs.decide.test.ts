// The *Decide* tab (specs/see-what-there-is-to-decide-in-a-decide-tab.md, FR-1 to FR-4).
import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohorteDecide, CohorteRedChecks, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { askTab, hasDecideTab, nextTabChoice, ticketTabs, waitsForDecision, type DecideRead, type TabChoice } from './cohorte-tabs';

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
const decide: CohorteDecide = {
  points: [],
  items: [],
  criteria: { total: 0, notProven: 0, proven: 0, unknown: 0, open: [], provenIds: [], provenBy: [] },
  choices: [],
};
const red: CohorteRedChecks = { pr: 1, failed: [], other: [], repair: 'start' };
const withDecide: DecideRead = { decide };
const withRed: DecideRead = { red };

const cp1 = ask('checkpoint', { checkpoint: 1 });
const cp2 = ask('checkpoint', { checkpoint: 2 });
const cp3 = ask('checkpoint', { checkpoint: 3 });

describe('the Decide tab (FR-1)', () => {
  it('is there when the read brings decide or red, and first', () => {
    expect(hasDecideTab(undefined)).toBe(false);
    expect(hasDecideTab(null)).toBe(false);
    expect(hasDecideTab({})).toBe(false);
    for (const more of [withDecide, withRed]) {
      expect(hasDecideTab(more)).toBe(true);
      expect(ticketTabs(detail({ ask: cp1 }), true, more)).toEqual(['decide', 'plan', 'changes', 'ticket']);
    }
    expect(ticketTabs(detail(), false, {})).toEqual(['ticket']);
  });
});

describe('where the ask is (FR-2)', () => {
  it('moves checkpoint 2, 3, an unnumbered one and failed to Decide, only with the tab', () => {
    for (const moved of [cp2, cp3, ask('checkpoint'), ask('failed')]) {
      expect(askTab(moved, withDecide)).toBe('decide');
      expect(askTab(moved)).toBe('ticket');
      expect(askTab(moved, {})).toBe('ticket');
    }
    expect(askTab(cp1, withDecide)).toBe('plan');
    expect(askTab(ask('lead'), withDecide)).toBe('plan');
    for (const stays of [ask('validate'), ask('lost')]) expect(askTab(stays, withDecide)).toBe('ticket');
    for (const stays of [ask('question'), ask('permission')]) expect(askTab(stays, withDecide)).toBe('question');
    expect(askTab(undefined, withDecide)).toBeNull();
  });
});

describe('which tab opens (FR-3)', () => {
  it('opens Decide for a moved ask and for a ticket that asks nothing but has red checks', () => {
    expect(nextTabChoice(null, detail({ ask: cp3 }), false, withDecide).tab).toBe('decide');
    expect(nextTabChoice(null, detail(), false, withRed).tab).toBe('decide');
    expect(nextTabChoice(null, detail(), false, withDecide).tab).toBe('ticket');
    expect(nextTabChoice(null, detail({ ask: ask('question') }), false, withRed).tab).toBe('question');
  });

  it('does not move when Decide appears after the page was shown', () => {
    const atTicket: TabChoice = nextTabChoice(null, detail({ ask: cp2 }));
    expect(nextTabChoice(atTicket, detail({ ask: cp2 }), false, withDecide).tab).toBe('ticket');
  });

  it('leaves a Decide tab that is gone', () => {
    const picked: TabChoice = { tab: 'decide', picked: true, askId: null };
    expect(nextTabChoice(picked, detail(), false, {})).toMatchObject({ tab: 'ticket', picked: false });
  });
});

describe('what waits for the detailed read (FR-4)', () => {
  const taken = { branch: 'feat/x' };
  it('is a taken ticket at checkpoint 2 or 3, failed, or with a pull request', () => {
    expect(waitsForDecision(detail({ ...taken, ask: cp2 }))).toBe(true);
    expect(waitsForDecision(detail({ ...taken, ask: cp3 }))).toBe(true);
    expect(waitsForDecision(detail({ ...taken, ask: ask('failed') }))).toBe(true);
    expect(waitsForDecision(detail({ ...taken, pr: { number: 1 } }))).toBe(true);
    expect(waitsForDecision(detail({ ...taken, ask: cp1 }))).toBe(false);
    expect(waitsForDecision(detail({ ...taken, ask: ask('question') }))).toBe(false);
    expect(waitsForDecision(detail(taken))).toBe(false);
  });

  it('never is one Cohorte has not taken: nothing is read for it', () => {
    expect(waitsForDecision(detail({ pr: { number: 1 } }))).toBe(false);
  });
});
