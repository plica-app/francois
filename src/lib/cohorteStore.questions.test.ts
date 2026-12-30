// Answering a stage's request (FR-13 to FR-15, FR-19, SEC-1): one click or chord, one send; the
// drafts kept by ticket; the notice for a question that is gone.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteStageRequest, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { GONE_MESSAGE, STILL_WAITS } from './cohorte-requests';

interface Call {
  cmd: string;
  args: unknown;
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
}
const calls: Call[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve, reject) => calls.push({ cmd, args, resolve, reject })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'a' };
const B = { projectId: 'p1', id: 'b' };
const WORDS = '  "x" %PATH% & y\n 🎉 ';

const snap = (revision: number): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', ask: 'question', state: 'autopilot' })),
  talks: [],
  epics: [],
});
const request = (id = 'r1'): CohorteStageRequest => ({
  id,
  questions: [{ question: 'Which separator?', multiSelect: false, options: [{ label: 'Semicolon' }, { label: 'Comma' }] }],
  answerable: true,
});
const question = (r: CohorteStageRequest | undefined = request()): CohorteTicketAsk => ({
  kind: 'question',
  line: 'build',
  questions: [],
  answers: [],
  request: r,
});
/** `null`: the ticket asks nothing any more. */
const detail = (id: string, ask: CohorteTicketAsk | null = question()): CohorteTicketDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 'autopilot',
  decisions: ['answer'],
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  ask: ask ?? undefined,
});
const ok = (d: CohorteTicketDetail) => ({ ok: true, data: d });
const fail = (code: string, message: string) => ({ ok: false, error: { code, message } });
const settle = () => vi.advanceTimersByTimeAsync(0);
const sent = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const last = (cmd: string) => sent(cmd)[sent(cmd).length - 1];

async function onTicket() {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap(1) });
  m.chooseTicket(A);
  const unwatch = m.watchTicket();
  calls[0].resolve(ok(detail('a')));
  await settle();
  const key = m.ticketKey(A);
  return {
    ...m,
    unwatch,
    key,
    state: () => m.useCohorteStore.getState(),
    draft: () => m.useCohorteStore.getState().requests[key],
    notice: () => m.useCohorteStore.getState().gone[key],
    /** The project moved: the next read of the ticket shows `ask`. */
    async reads(revision: number, ask: CohorteTicketAsk | null) {
      m.useCohorteStore.setState({ snapshot: snap(revision) });
      last('cohorte_ticket').resolve(ok(detail('a', ask)));
      await settle();
    },
    /** The send is answered, then the read that follows it. */
    async answered(response: unknown, ask: CohorteTicketAsk | null = question()) {
      last('cohorte_answer_question').resolve(response);
      await settle();
      last('cohorte_ticket').resolve(ok(detail('a', ask)));
      await settle();
    },
  };
}

beforeEach(() => {
  calls.length = 0;
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('sending', () => {
  it('sends nothing by mounting, choosing, writing, reading or a snapshot', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    s.writeQuestionWords(detail('a'), 0, WORDS);
    await s.reads(2, question());
    s.chooseTicket(B);
    expect(sent('cohorte_answer_question')).toHaveLength(0);
  });

  it('sends nothing until every question has an answer', async () => {
    const s = await onTicket();
    void s.answerQuestion(detail('a'));
    await settle();
    expect(sent('cohorte_answer_question')).toHaveLength(0);
  });

  it('sends the request once, words untouched', async () => {
    const s = await onTicket();
    s.writeQuestionWords(detail('a'), 0, WORDS);
    void s.answerQuestion(detail('a'));
    void s.answerQuestion(detail('a'));
    expect(sent('cohorte_answer_question').map((c) => c.args)).toEqual([{ ...A, request: 'r1', answers: [{ chosen: [], words: WORDS }] }]);
    expect(s.draft().status).toBe('busy');
    s.writeQuestionWords(detail('a'), 0, 'late');
    expect(s.draft().answers[0].words).toBe(WORDS);
  });

  it('leaves a send in flight alone when another request is typed into', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    s.writeQuestionWords(detail('a', question(request('r2'))), 0, 'next');
    expect(s.draft()).toMatchObject({ status: 'busy', request: { id: 'r1' } });
  });

  it('sends nothing for a request the core keeps for a terminal', async () => {
    const s = await onTicket();
    const kept = detail('a', question({ ...request(), answerable: false }));
    s.chooseOption(kept, 0, 1);
    void s.answerQuestion(kept);
    expect(sent('cohorte_answer_question')).toHaveLength(0);
  });

  it('runs no action while the answer is being sent', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    void s.actOnTicket(A, 'pause');
    expect(sent('cohorte_act')).toHaveLength(0);
  });
});

describe('after a click (FR-14)', () => {
  async function accepted(ask: CohorteTicketAsk | null = question()) {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    await s.answered({ ok: true, data: null }, ask);
    return s;
  }

  it('stays Sent, read-only, while the request is still shown', async () => {
    const s = await accepted();
    expect(s.draft().status).toBe('sent');
    void s.answerQuestion(detail('a'));
    expect(sent('cohorte_answer_question')).toHaveLength(1);
  });

  it('drops the draft with no notice once a read no longer shows it', async () => {
    const s = await accepted(null);
    expect(s.draft()).toBeUndefined();
    expect(s.notice()).toBeUndefined();
    expect(s.state().tab?.tab).toBe('ticket');
  });

  it('is editable again after a read started 10 s later, and says it still waits', async () => {
    const s = await accepted();
    await vi.advanceTimersByTimeAsync(10_100);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(s.draft()).toMatchObject({ status: 'editing', failure: STILL_WAITS });
  });

  it('is editable with the reason when refused', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    await s.answered(fail('COHORTE_REFUSED', 'no'));
    expect(s.draft()).toMatchObject({ status: 'editing', failure: { code: 'COHORTE_REFUSED', message: 'no' } });
  });

  it('drops the refusal once a retry is accepted', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    await s.answered(fail('COHORTE_REFUSED', 'no'));
    void s.answerQuestion(detail('a'));
    await s.answered({ ok: true, data: null });
    expect(s.draft().status).toBe('sent');
    expect(s.draft().failure).toBeUndefined();
  });

  it('is editable with *not confirmed* when the call throws', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    last('cohorte_answer_question').reject(new Error('bridge'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(s.draft().failure?.message).toBe('Cohorte did not confirm. The ticket shows what it reports.');
  });
});

describe('a question that is gone (FR-15)', () => {
  it('leaves a notice for a request that goes while typing, and keeps the Question tab', async () => {
    const s = await onTicket();
    s.writeQuestionWords(detail('a'), 0, 'mine');
    await s.reads(2, null);
    expect(s.draft()).toBeUndefined();
    expect(s.notice()).toEqual({ message: GONE_MESSAGE, entries: [{ question: 'Which separator?', chosen: [], words: 'mine' }] });
    expect(s.state().tab?.tab).toBe('question');
    s.dismissNotice(detail('a', null));
    expect(s.notice()).toBeUndefined();
    expect(s.state().tab?.tab).toBe('ticket');
  });

  it('stays above a new request', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    await s.reads(2, question(request('r2')));
    expect(s.notice().entries[0].chosen).toEqual(['Comma']);
    expect(s.draft()).toBeUndefined();
  });

  it('gives no notice when nothing was chosen or typed', async () => {
    const s = await onTicket();
    await s.reads(2, null);
    expect(s.notice()).toBeUndefined();
  });

  it('gives a notice when the send is refused as gone', async () => {
    const s = await onTicket();
    s.writeQuestionWords(detail('a'), 0, 'mine');
    void s.answerQuestion(detail('a'));
    await s.answered(fail('COHORTE_ACTION_FAILED', GONE_MESSAGE), null);
    expect(s.notice().entries[0].words).toBe('mine');
    expect(s.draft()).toBeUndefined();
    expect(s.state().tab?.tab).toBe('question');
  });

  it('holds the tab while busy, then drops a taken answer without a notice', async () => {
    const s = await onTicket();
    s.chooseOption(detail('a'), 0, 1);
    void s.answerQuestion(detail('a'));
    await s.reads(2, null);
    expect(s.state().tab?.tab).toBe('question');
    last('cohorte_answer_question').resolve({ ok: true, data: null });
    await settle();
    // The store asks for one more read.
    last('cohorte_ticket').resolve(ok(detail('a', null)));
    await settle();
    expect(s.notice()).toBeUndefined();
    expect(s.draft()).toBeUndefined();
    expect(s.state().tab?.tab).toBe('ticket');
  });

  it('keeps a draft across tickets and drops the notice when another ticket is chosen', async () => {
    const s = await onTicket();
    s.writeQuestionWords(detail('a'), 0, 'mine');
    s.chooseTicket(B);
    expect(s.draft().answers[0].words).toBe('mine');
    s.chooseTicket(A);
    last('cohorte_ticket').resolve(ok(detail('a', null)));
    await settle();
    // The read of `b` was in flight first.
    if (!s.notice()) {
      last('cohorte_ticket').resolve(ok(detail('a', null)));
      await settle();
    }
    expect(s.notice()).toBeDefined();
    s.chooseTicket(B);
    expect(s.notice()).toBeUndefined();
  });
});
