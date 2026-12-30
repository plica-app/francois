// The *Activity* tab (specs/follow-a-ticket-live-in-an-activity-tab.md, FR-1 to FR-4).
import { describe, expect, it } from 'vitest';
import type { CohorteActivity, CohorteRedChecks, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { askTab, hasActivityTab, nextTabChoice, TAB_LABELS, ticketTabs, waitsForDecision, type DecideRead, type TabChoice } from './cohorte-tabs';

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
  branch: 'feat/t',
  ...over,
});
const running = detail({ flow: [{ id: 'build', state: 'running' }] });
const activity: CohorteActivity = { runs: [{ id: 'r', stage: 'build', state: 'running' }], findings: [], leftAside: [] };
const empty: CohorteActivity = { runs: [], findings: [], leftAside: [] };
const read: DecideRead = { activity };
const red: CohorteRedChecks = { pr: 1, failed: [], other: [], repair: 'start' };
const question: CohorteTicketAsk = { kind: 'question', questions: [], answers: [] };

describe('when the tab is there (FR-1)', () => {
  it('follows more.activity, even with no run', () => {
    for (const none of [undefined, null, {}]) expect(hasActivityTab(none)).toBe(false);
    expect(hasActivityTab({ activity: empty })).toBe(true);
    expect(ticketTabs(detail(), false, {})).toEqual(['ticket']);
  });
});

describe('order (FR-2)', () => {
  it('is Decide, Question, Activity, Plan, Changes, Ticket', () => {
    const all = detail({ plan: {} as CohorteTicketDetail['plan'], ask: question });
    expect(ticketTabs(all, true, { activity, red }, true)).toEqual(['decide', 'question', 'activity', 'plan', 'changes', 'ticket']);
    expect(TAB_LABELS.activity).toBe('Activity');
  });

  it('never holds an ask', () => {
    expect(askTab(question, read)).toBe('question');
    expect(askTab(undefined, read)).toBeNull();
  });
});

describe('which tab opens (FR-3)', () => {
  const opens = (d: CohorteTicketDetail, more: DecideRead) => nextTabChoice(null, d, false, more).tab;

  it('opens a running ticket that asks nothing, with a run', () => {
    expect(opens(running, read)).toBe('activity');
  });

  it('keeps the rules of today otherwise', () => {
    expect(opens(running, { activity: empty })).toBe('ticket');
    expect(opens(running, {})).toBe('ticket');
    expect(opens(detail(), read)).toBe('ticket');
    expect(opens(running, { activity, red })).toBe('decide');
    expect(opens(detail({ flow: running.flow, ask: question }), read)).toBe('question');
  });

  it('changes no tab when a ticket starts running while its page is open', () => {
    const at: TabChoice = { tab: 'ticket', picked: false, askId: null };
    expect(nextTabChoice(at, running, false, read).tab).toBe('ticket');
  });

  it('keeps Activity on a ticket that stops, unless it asks something new and nothing was picked', () => {
    const at: TabChoice = { tab: 'activity', picked: false, askId: null };
    expect(nextTabChoice(at, detail(), false, read).tab).toBe('activity');
    expect(nextTabChoice(at, detail({ ask: question }), false, read).tab).toBe('question');
    expect(nextTabChoice({ ...at, picked: true }, detail({ ask: question }), false, read).tab).toBe('activity');
  });
});

describe('the first read (FR-4)', () => {
  it('waits for a taken ticket with a step running', () => {
    expect(waitsForDecision(running)).toBe(true);
    expect(waitsForDecision(detail())).toBe(false);
    expect(waitsForDecision(detail({ branch: undefined, flow: running.flow }))).toBe(false);
  });
});
