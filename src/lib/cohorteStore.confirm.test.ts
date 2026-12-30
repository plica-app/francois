// Deciding with a button (FR-3 to FR-15): each step, cancel, leaving, the delay and FR-15's reads.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketDetail } from '../../contract/cohorte-tickets';

interface Call {
  cmd: string;
  args: unknown;
  resolve: (v: unknown) => void;
  reject: (e: unknown) => void;
}
const calls: Call[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve, reject) => calls.push({ cmd, args, resolve, reject })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'a' };
const B = { projectId: 'p1', id: 'b' };
const settle = () => new Promise((r) => setTimeout(r, 0));
const snap = (): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision: 1, source: 1 }],
  tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', state: 'cp3' })),
  talks: [],
  epics: [],
});
const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 'a',
  projectId: 'p1',
  title: 'a',
  state: 'cp3',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: ['ship', 'reframe', 'defer', 'validate'],
  ask: { kind: 'checkpoint', since: 900, questions: [], answers: ['reply', 'approve'] },
  ...over,
});

const of = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const args = (cmd: string) => of(cmd).map((c) => c.args);
async function answer(cmd: string, value: unknown) {
  const made = of(cmd);
  made[made.length - 1]?.resolve(value);
  await settle();
}
const readOk = (over: Partial<CohorteTicketDetail> = {}) => answer('cohorte_ticket', { ok: true, data: detail(over) });
const step = (cmd: 'cohorte_start_decision' | 'cohorte_end_decision', data: unknown) => answer(cmd, { ok: true, data });
const refuse = (cmd: string, code: string, message: string) => answer(cmd, { ok: false, error: { code, message } });

async function fresh() {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap() });
  m.chooseTicket(A);
  const leave = m.watchTicket();
  await readOk();
  return { ...m, leave, state: () => m.useCohorteStore.getState() };
}

const reads = () => of('cohorte_ticket').length;
const LATER = 1_000_000_000;

/** *Ship…* clicked and Cohorte asking. */
async function asked() {
  const s = await fresh();
  void s.startDecision(detail(), 'ship');
  await step('cohorte_start_decision', { kind: 'confirm', token: 'tk', asks: 'Ship it?' });
  return s;
}

beforeEach(() => {
  calls.length = 0;
});

describe('the terminal after a refused decision', () => {
  it('drops the old refusal when Correct… opens it', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    await refuse('cohorte_start_decision', 'COHORTE_REFUSED', 'no');
    await readOk();
    expect(s.state().hand?.phase).toBe('failed');
    void s.decide('correct');
    expect(s.state().hand).toBeNull();
    expect(of('cohorte_decide')).toHaveLength(1);
  });

  it('leaves any other hand in place', async () => {
    const s = await asked();
    void s.decide('correct');
    expect(s.state().hand?.phase).toBe('confirm');
  });
});

describe('a confirmed decision', () => {
  it('starts at the click, busy until Cohorte asks, and writes nothing else', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    expect(args('cohorte_start_decision')).toEqual([{ ...A, decision: 'ship', askedAt: 900 }]);
    expect(s.state().hand).toMatchObject({ phase: 'starting', decision: 'ship' });
    void s.startDecision(detail(), 'ship');
    expect(of('cohorte_start_decision')).toHaveLength(1);
  });

  it('shows the confirmation without reading the ticket again', async () => {
    const s = await asked();
    expect(s.state().hand).toMatchObject({ phase: 'confirm', token: 'tk', asks: 'Ship it?' });
    expect(reads()).toBe(1);
    expect(of('cohorte_end_decision')).toHaveLength(0);
  });

  it('ignores the verb for 0.8 s, then confirms once', async () => {
    const s = await asked();
    const shownAt = (s.state().hand as { shownAt: number }).shownAt;
    void s.confirmDecision(shownAt + 799);
    expect(of('cohorte_end_decision')).toHaveLength(0);
    void s.confirmDecision(shownAt + 800);
    void s.confirmDecision(shownAt + 900);
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: true }]);
    expect(s.state().hand).toMatchObject({ phase: 'sending', asks: 'Ship it?' });
    void s.cancelDecision(); // Cancel is disabled in flight
    expect(of('cohorte_end_decision')).toHaveLength(1);
  });

  it('keeps the verb busy until the ticket is read again after taken', async () => {
    const s = await asked();
    void s.confirmDecision(LATER);
    await step('cohorte_end_decision', { kind: 'taken' });
    expect(s.state().hand?.phase).toBe('sending');
    expect(reads()).toBe(2);
    await readOk({ state: 'merge', decisions: ['merge'] });
    expect(s.state().hand).toBeNull();
    expect(s.state().detail?.state).toBe('merge');
  });

  it('says the confirmation expired, and reads again', async () => {
    const s = await asked();
    void s.confirmDecision(LATER);
    await refuse('cohorte_end_decision', 'COHORTE_ACTION_FAILED', 'This confirmation has expired. Nothing was done.');
    await readOk();
    expect(s.state().hand).toEqual({
      phase: 'failed',
      decision: 'ship',
      failure: { code: 'COHORTE_ACTION_FAILED', message: 'This confirmation has expired. Nothing was done.' },
    });
    expect(of('cohorte_start_decision')).toHaveLength(1); // nothing retried
  });
});

describe('cancelling', () => {
  it('closes Cohorte unanswered, reads again and gives the focus back', async () => {
    const s = await asked();
    void s.cancelDecision();
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: false }]);
    expect(s.state().hand).toBeNull();
    expect(s.state().returnFocus).toBe('ship');
    await step('cohorte_end_decision', null);
    expect(reads()).toBe(2);
  });

  it.each<[string, (s: Awaited<ReturnType<typeof fresh>>) => void]>([
    ['choosing another ticket', (s) => s.chooseTicket(B)],
    ['leaving the screen', (s) => s.leave()],
    ['going back to the list', (s) => s.backToTickets()],
    ['opening the new ticket form', (s) => s.openNewTicket()],
  ])('cancels on %s', async (_name, leave) => {
    const s = await asked();
    leave(s);
    await settle();
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: false }]);
    expect(s.state().hand).toBeNull();
  });

  it('cancels a confirmation that lands after the ticket was left', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    s.chooseTicket(B);
    await step('cohorte_start_decision', { kind: 'confirm', token: 'late', asks: '?' });
    expect(args('cohorte_end_decision')).toEqual([{ token: 'late', confirm: false }]);
    expect(s.state().hand).toBeNull();
  });

  const leaving: [string, (s: Awaited<ReturnType<typeof fresh>>) => void][] = [
    ['going back to the list', (s) => s.backToTickets()],
    ['leaving the screen', (s) => s.leave()],
  ];

  it.each(leaving)('still reports a refused defer, with its words, after %s', async (_name, leave) => {
    const s = await fresh();
    s.openDecisionWords('defer');
    s.writeDecisionWords('defer', 'later');
    void s.startDecision(detail(), 'defer');
    leave(s);
    await refuse('cohorte_start_decision', 'COHORTE_REFUSED', 'no');
    if (of('cohorte_ticket').length > 1) await readOk();
    expect(s.state().hand).toEqual({ phase: 'words', decision: 'defer', failure: { code: 'COHORTE_REFUSED', message: 'no' } });
    expect(s.state().decisionWords.defer).toBe('later');
  });

  it.each(leaving)('clears the words of a defer taken after %s', async (_name, leave) => {
    const s = await fresh();
    s.openDecisionWords('defer');
    s.writeDecisionWords('defer', 'later');
    void s.startDecision(detail(), 'defer');
    leave(s);
    expect(s.state().hand).toMatchObject({ phase: 'starting', decision: 'defer' });
    await step('cohorte_start_decision', { kind: 'taken' });
    if (of('cohorte_ticket').length > 1) await readOk({ decisions: [] });
    expect(s.state().hand).toBeNull();
    expect(s.state().decisionWords.defer).toBeUndefined();
  });

  it('drops a confirmed decision still starting, and cancels what it asks', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    s.backToTickets();
    expect(s.state().hand).toBeNull();
    await step('cohorte_start_decision', { kind: 'confirm', token: 'late', asks: '?' });
    expect(args('cohorte_end_decision')).toEqual([{ token: 'late', confirm: false }]);
  });

  it('does not cancel a yes already given', async () => {
    const s = await asked();
    void s.confirmDecision(LATER);
    s.chooseTicket(B);
    await step('cohorte_end_decision', { kind: 'taken' });
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: true }]);
    expect(s.state().hand).toBeNull();
  });
});

describe('the decisions the click confirms', () => {
  it('validates in one click', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'validate');
    await step('cohorte_start_decision', { kind: 'taken' });
    await readOk({ decisions: [] });
    expect(s.state().hand).toBeNull();
    expect(of('cohorte_end_decision')).toHaveLength(0);
  });

  it('approves with no words, only when the ask offers it', async () => {
    const s = await fresh();
    void s.startDecision(detail({ ask: { kind: 'lead', questions: [], answers: ['reply'] } }), 'approve');
    expect(of('cohorte_start_decision')).toHaveLength(0);
    void s.startDecision(detail(), 'approve');
    expect(args('cohorte_start_decision')).toEqual([{ ...A, decision: 'approve', askedAt: 900 }]);
  });
});

describe('the words of a reframe or a defer', () => {
  it('opens a field, and runs nothing before the verb', async () => {
    const s = await fresh();
    s.openDecisionWords('reframe');
    expect(s.state().hand).toEqual({ phase: 'words', decision: 'reframe' });
    void s.startDecision(detail(), 'reframe'); // blank
    expect(of('cohorte_start_decision')).toHaveLength(0);
    s.writeDecisionWords('reframe', 'narrower "scope"');
    void s.startDecision(detail(), 'reframe');
    expect(args('cohorte_start_decision')).toEqual([{ ...A, decision: 'reframe', words: 'narrower "scope"', askedAt: 900 }]);
  });

  it('defers with no words', async () => {
    const s = await fresh();
    s.openDecisionWords('defer');
    void s.startDecision(detail(), 'defer');
    expect(args('cohorte_start_decision')).toEqual([{ ...A, decision: 'defer', askedAt: 900 }]);
  });

  it('keeps the field and the text when Cohorte refuses', async () => {
    const s = await fresh();
    s.openDecisionWords('reframe');
    s.writeDecisionWords('reframe', 'narrower');
    void s.startDecision(detail(), 'reframe');
    s.writeDecisionWords('reframe', 'typed while busy');
    await refuse('cohorte_start_decision', 'COHORTE_REFUSED', 'no');
    await readOk();
    expect(s.state().hand).toEqual({ phase: 'words', decision: 'reframe', failure: { code: 'COHORTE_REFUSED', message: 'no' } });
    expect(s.state().decisionWords.reframe).toBe('narrower');
  });

  it('keeps the text after Cancel, and drops it once taken or the ticket is left', async () => {
    const s = await fresh();
    s.openDecisionWords('reframe');
    s.writeDecisionWords('reframe', 'narrower');
    void s.cancelDecision();
    expect(s.state().hand).toBeNull();
    expect(s.state().decisionWords.reframe).toBe('narrower');
    s.openDecisionWords('reframe');
    void s.startDecision(detail(), 'reframe');
    await step('cohorte_start_decision', { kind: 'taken' });
    await readOk();
    expect(s.state().decisionWords.reframe).toBeUndefined();
    s.writeDecisionWords('defer', 'later');
    s.chooseTicket(B);
    expect(s.state().decisionWords).toEqual({});
  });
});

describe('something else asked', () => {
  async function unexpected() {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    await step('cohorte_start_decision', { kind: 'unexpected', says: 'Pick 1', confirmed: false });
    await readOk();
    return s;
  }

  it('shows the words and reads again, and opens no terminal by itself', async () => {
    const s = await unexpected();
    expect(s.state().hand).toEqual({ phase: 'unexpected', decision: 'ship', says: 'Pick 1', confirmed: false });
    expect(reads()).toBe(2);
    expect(of('cohorte_decide')).toHaveLength(0);
  });

  it('opens the terminal on the same decision when asked to', async () => {
    const s = await unexpected();
    void s.openTerminalFor();
    expect(args('cohorte_decide')).toEqual([{ ...A, decision: 'ship' }]);
    await answer('cohorte_decide', { ok: true, data: { shellId: 'sh', decision: 'ship', command: 'c', follows: false } });
    expect(s.state().hand).toBeNull();
  });

  it('keeps the words when the terminal does not open', async () => {
    const s = await unexpected();
    void s.openTerminalFor();
    await refuse('cohorte_decide', 'PTY_ERROR', 'no pty');
    expect(s.state().hand?.phase).toBe('unexpected');
    expect(s.state().decideError).toBe('no pty');
  });

  it('is dismissed', async () => {
    const s = await unexpected();
    void s.cancelDecision();
    expect(s.state().hand).toBeNull();
    expect(of('cohorte_end_decision')).toHaveLength(0);
  });
});

describe('failures and other actions', () => {
  it('reports a lost invoke as not confirmed, and retries nothing', async () => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    of('cohorte_start_decision')[0].reject(new Error('bridge'));
    await settle();
    await readOk();
    expect(s.state().hand).toMatchObject({ phase: 'failed', failure: { code: 'INTERNAL' } });
    expect(of('cohorte_start_decision')).toHaveLength(1);
  });

  it('runs nothing while an action or an answer is in flight, and blocks them while in flight', async () => {
    const s = await fresh();
    void s.actOnTicket(A, 'stop');
    void s.startDecision(detail(), 'ship');
    expect(of('cohorte_start_decision')).toHaveLength(0);

    const t = await fresh();
    calls.length = 0;
    void t.startDecision(detail(), 'ship');
    void t.actOnTicket(A, 'stop');
    expect(of('cohorte_act')).toHaveLength(0);
  });

  it('closes an open confirmation when something else is asked', async () => {
    const s = await asked();
    void s.actOnTicket(A, 'stop');
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: false }]);
    expect(of('cohorte_act')).toHaveLength(1);
  });

  it.each<['startDecision' | 'openDecisionWords']>([['startDecision'], ['openDecisionWords']])(
    'closes Stop now? and the repair confirmation on %s',
    async (how) => {
      const s = await fresh();
      s.useCohorteStore.setState({ confirming: true, repairAsked: 7 });
      if (how === 'startDecision') void s.startDecision(detail(), 'ship');
      else s.openDecisionWords('defer');
      expect(s.state()).toMatchObject({ confirming: false, repairAsked: null });
    },
  );

  it.each<[string, (s: Awaited<ReturnType<typeof fresh>>) => void]>([
    ['an action', (s) => void s.actOnTicket(A, 'stop')],
    ['a repair', (s) => void s.repairTicket(A, 7)],
    [
      'an answer',
      (s) => {
        s.writeAnswer(A, 'go on');
        void s.answerTicket(detail(), 'reply');
      },
    ],
  ])('clears a refused decision on %s', async (_name, ask) => {
    const s = await fresh();
    void s.startDecision(detail(), 'ship');
    await refuse('cohorte_start_decision', 'COHORTE_REFUSED', 'no');
    await readOk();
    expect(s.state().hand?.phase).toBe('failed');
    ask(s);
    expect(s.state().hand).toBeNull();
  });

  it('treats a repair as another action: it closes a confirmation, and waits for a decision in flight', async () => {
    const s = await asked();
    void s.repairTicket(A, 7);
    expect(args('cohorte_end_decision')).toEqual([{ token: 'tk', confirm: false }]);
    expect(of('cohorte_repair')).toHaveLength(1);

    const t = await fresh();
    calls.length = 0;
    void t.startDecision(detail(), 'ship');
    void t.repairTicket(A, 7);
    expect(of('cohorte_repair')).toHaveLength(0);
  });
});
