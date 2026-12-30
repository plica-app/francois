// Which tabs a ticket has, where its ask is, and which tab is selected (FR-4 to FR-6).
import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohortePlan, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { askTab, nextTabChoice, ticketTabs, type TabChoice } from './cohorte-tabs';

const ask = (kind: CohorteAsk, over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({ kind, questions: [], answers: [], ...over });
const plan: CohortePlan = { summary: 's', criteria: [], surfaces: [], risks: [], assumptions: [], coherence: [], questions: [] };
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
const cp1 = ask('checkpoint', { checkpoint: 1 });
const cp3 = ask('checkpoint', { checkpoint: 3 });
const lead = ask('lead', { since: 1 });

describe('askTab', () => {
  it('puts checkpoint 1 and the lead in Plan, a question and a permission in Question, the rest in Ticket', () => {
    expect(askTab(cp1)).toBe('plan');
    expect(askTab(lead)).toBe('plan');
    expect(askTab(ask('question'))).toBe('question');
    expect(askTab(ask('permission'))).toBe('question');
    for (const other of [cp3, ask('checkpoint'), ask('validate'), ask('failed'), ask('lost')]) {
      expect(askTab(other)).toBe('ticket');
    }
    expect(askTab(undefined)).toBeNull();
  });
});

describe('the Question tab', () => {
  it('is first, for a question, a permission or a held notice only', () => {
    expect(ticketTabs(detail({ plan, ask: ask('question') }), true)).toEqual(['question', 'plan', 'changes', 'ticket']);
    expect(ticketTabs(detail({ ask: ask('permission') }))).toEqual(['question', 'ticket']);
    expect(ticketTabs(detail({ ask: cp3 }))).toEqual(['ticket']);
    expect(ticketTabs(detail(), false, undefined, true)).toEqual(['question', 'ticket']);
  });

  it('comes after Decide when both are there', () => {
    const more = { red: { pr: 1, failed: [], other: [], repair: 'start' as const } };
    expect(ticketTabs(detail({ ask: ask('question') }), false, more)).toEqual(['decide', 'question', 'ticket']);
    expect(nextTabChoice(null, detail({ ask: ask('question') }), false, more).tab).toBe('question');
  });

  it('is selected on a new ask, and kept while held', () => {
    const at = nextTabChoice(null, detail({ ask: ask('question') }));
    expect(at.tab).toBe('question');
    expect(nextTabChoice(at, detail(), false, undefined, true)).toMatchObject({ tab: 'question' });
    expect(nextTabChoice(at, detail(), false, undefined, false)).toMatchObject({ tab: 'ticket' });
  });

  it('is another ask for another request of the same stage', () => {
    const request = (id: string) => ({ id, answerable: true, questions: [] });
    const at = nextTabChoice(null, detail({ plan, ask: ask('question', { request: request('a') }) }));
    const next = nextTabChoice(at, detail({ plan, ask: ask('question', { request: request('b') }) }));
    expect(next.askId).not.toBe(at.askId);
  });
});

describe('ticketTabs', () => {
  it('has Plan when a plan is published or the ask is checkpoint 1 or lead, and always Ticket', () => {
    expect(ticketTabs(detail())).toEqual(['ticket']);
    expect(ticketTabs(detail({ ask: cp3 }))).toEqual(['ticket']);
    expect(ticketTabs(detail({ plan }))).toEqual(['plan', 'ticket']);
    expect(ticketTabs(detail({ ask: cp1 }))).toEqual(['plan', 'ticket']);
    expect(ticketTabs(detail({ ask: lead }))).toEqual(['plan', 'ticket']);
  });
});

describe('the Changes tab', () => {
  it('sits between Plan and Ticket, only when it is there', () => {
    expect(ticketTabs(detail(), true)).toEqual(['changes', 'ticket']);
    expect(ticketTabs(detail({ plan }), true)).toEqual(['plan', 'changes', 'ticket']);
    expect(ticketTabs(detail({ plan }), false)).toEqual(['plan', 'ticket']);
  });

  it('is never opened by an ask', () => {
    for (const a of [cp1, cp3, lead]) expect(nextTabChoice(null, detail({ ask: a }), true).tab).not.toBe('changes');
  });

  it('keeps a picked Changes tab while it is there, and leaves it for the ask tab when it goes', () => {
    const picked: TabChoice = { tab: 'changes', picked: true, askId: null };
    expect(nextTabChoice(picked, detail(), true)).toMatchObject({ tab: 'changes', picked: true });
    expect(nextTabChoice(picked, detail({ ask: cp1 }), false)).toMatchObject({ tab: 'plan', picked: false });
    expect(nextTabChoice(picked, detail(), false)).toMatchObject({ tab: 'ticket', picked: false });
  });
});

describe('nextTabChoice', () => {
  it('opens a ticket on the tab of its ask, else Ticket, with nothing picked', () => {
    expect(nextTabChoice(null, detail({ ask: cp1 }))).toMatchObject({ tab: 'plan', picked: false });
    expect(nextTabChoice(null, detail({ plan }))).toMatchObject({ tab: 'ticket', picked: false, askId: null });
    expect(nextTabChoice(null, detail({ plan, ask: cp3 }))).toMatchObject({ tab: 'ticket' });
  });

  const picked = (tab: TabChoice['tab']): TabChoice => ({ tab, picked: true, askId: null });

  it('keeps a picked tab, even when a new ask appears in the other one', () => {
    expect(nextTabChoice(picked('ticket'), detail({ ask: cp1 }))).toMatchObject({ tab: 'ticket', picked: true });
  });

  it('follows another ask when nothing was picked', () => {
    const before = nextTabChoice(null, detail({ plan }));
    expect(nextTabChoice(before, detail({ plan, ask: cp1 }))).toMatchObject({ tab: 'plan', picked: false });
  });

  it('does not move on any other read, even when the ask is gone', () => {
    const atPlan = nextTabChoice(null, detail({ plan, ask: cp1 }));
    expect(nextTabChoice(atPlan, detail({ plan, ask: cp1 }))).toMatchObject({ tab: 'plan' });
    expect(nextTabChoice(atPlan, detail({ plan }))).toMatchObject({ tab: 'plan' });
  });

  it('leaves a tab that is gone for the ask tab, else Ticket, and forgets the pick', () => {
    expect(nextTabChoice(picked('plan'), detail())).toMatchObject({ tab: 'ticket', picked: false });
    expect(nextTabChoice(picked('plan'), detail({ ask: cp3 }))).toMatchObject({ tab: 'ticket', picked: false });
  });

  it('remembers which ask it last saw', () => {
    const first = nextTabChoice(null, detail({ plan, ask: lead }));
    const next = nextTabChoice(first, detail({ plan, ask: cp3 }));
    expect(next.askId).not.toBe(first.askId);
    expect(next.tab).toBe('ticket');
  });
});
