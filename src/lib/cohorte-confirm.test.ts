// The state of a decision taken with a button: who may act, when, and what each step leaves.
import { describe, expect, it } from 'vitest';
import { COHORTE_CONFIRMED, type CohorteClickDecision, type CohorteTicketDetail } from '../../contract/cohorte-tickets';
import {
  CONFIRM_DELAY_MS,
  decisionOffered,
  handAfter,
  inFlight,
  mayConfirm,
  mayStartWords,
  needsConfirmation,
  startRequest,
  takesWords,
  type DecisionHand,
} from './cohorte-confirm';

const ALL: CohorteClickDecision[] = ['validate', 'reject', 'ship', 'merge', 'defer', 'reframe', 'abandon', 'takeOver', 'approve'];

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
  decisions: ['ship', 'reframe'],
  ...over,
});

describe('which decisions are confirmed', () => {
  it('confirms the five and not the four', () => {
    expect(ALL.filter(needsConfirmation)).toEqual(['reject', 'ship', 'merge', 'abandon', 'takeOver']);
    expect(ALL.filter(needsConfirmation)).toEqual([...COHORTE_CONFIRMED]);
    expect(ALL.filter((d) => !needsConfirmation(d))).toEqual(['validate', 'defer', 'reframe', 'approve']);
  });

  it('asks words for a reframe and a defer only', () => {
    expect(ALL.filter(takesWords)).toEqual(['defer', 'reframe']);
  });
});

describe('what is offered', () => {
  it('takes the listed decisions, and approve only from the ask', () => {
    expect(decisionOffered(detail(), 'ship')).toBe(true);
    expect(decisionOffered(detail(), 'merge')).toBe(false);
    expect(decisionOffered(detail(), 'approve')).toBe(false);
    expect(decisionOffered(detail({ ask: { kind: 'checkpoint', questions: [], answers: ['approve'] } }), 'approve')).toBe(true);
  });
});

describe('the words', () => {
  it('a reframe needs words, a defer does not', () => {
    expect(mayStartWords('reframe', '  \n')).toBe(false);
    expect(mayStartWords('reframe', 'narrower')).toBe(true);
    expect(mayStartWords('defer', '')).toBe(true);
  });

  it('refuses words that cannot be sent', () => {
    expect(mayStartWords('defer', 'x'.repeat(6001))).toBe(false);
    expect(mayStartWords('reframe', 'a\u0007')).toBe(false);
  });
});

describe('startRequest', () => {
  const base = { projectId: 'p', id: 't' };

  it('carries the since of the ask on screen', () => {
    const d = detail({ ask: { kind: 'checkpoint', since: 900, questions: [], answers: [] } });
    expect(startRequest(d, 'ship', '')).toEqual({ ...base, decision: 'ship', askedAt: 900 });
  });

  it('has no askedAt and no words where there are none', () => {
    expect(startRequest(detail(), 'ship', 'ignored')).toEqual({ ...base, decision: 'ship' });
    expect(startRequest(detail(), 'defer', '  ')).toEqual({ ...base, decision: 'defer' });
  });

  it('sends the words as they are', () => {
    expect(startRequest(detail(), 'reframe', '  a\n"b" ')).toEqual({ ...base, decision: 'reframe', words: '  a\n"b" ' });
  });
});

describe('handAfter', () => {
  it('leaves nothing after taken', () => {
    expect(handAfter('ship', { kind: 'taken' }, 5)).toBeNull();
  });

  it('waits for the user on confirm, from the moment it appears', () => {
    expect(handAfter('ship', { kind: 'confirm', token: 'tk', asks: 'Ship it?' }, 5)).toEqual({
      phase: 'confirm',
      decision: 'ship',
      token: 'tk',
      asks: 'Ship it?',
      shownAt: 5,
    });
  });

  it('shows what was asked on unexpected', () => {
    expect(handAfter('ship', { kind: 'unexpected', says: 'Pick 1', confirmed: false }, 5)).toEqual({
      phase: 'unexpected',
      decision: 'ship',
      says: 'Pick 1',
      confirmed: false,
    });
  });
});

describe('who may act, and when', () => {
  const confirm: DecisionHand = { phase: 'confirm', decision: 'ship', token: 'tk', asks: '', shownAt: 1000 };

  it('ignores the verb for 0.8 s', () => {
    expect(CONFIRM_DELAY_MS).toBe(800);
    expect(mayConfirm(confirm, 1000)).toBe(false);
    expect(mayConfirm(confirm, 1799)).toBe(false);
    expect(mayConfirm(confirm, 1800)).toBe(true);
  });

  it('confirms nothing but an open confirmation', () => {
    expect(mayConfirm(null, 5000)).toBe(false);
    expect(mayConfirm({ phase: 'sending', decision: 'ship', asks: '', run: 1 }, 5000)).toBe(false);
  });

  it('counts starting and sending as in flight', () => {
    expect(inFlight({ phase: 'starting', decision: 'ship', run: 1 })).toBe(true);
    expect(inFlight({ phase: 'sending', decision: 'ship', asks: '', run: 1 })).toBe(true);
    expect(inFlight(confirm)).toBe(false);
    expect(inFlight(null)).toBe(false);
  });
});
