// Answering the chosen ticket (FR-7, FR-8, SEC-1): the words as typed, one send per click, the
// draft kept until Cohorte reports the ticket has moved.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { answerView, chordToSend } from '../features/cohorte/cohorte-answer';
import { askId, heldBack, STILL_WAITS } from './cohorte-answers';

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
const WORDS = '  --detach "x" %PATH%\n\tdone  ';

const snap = (revision: number): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', ask: 'checkpoint', state: 'cp1' })),
  talks: [],
  epics: [],
});
const ASK: CohorteTicketAsk = { kind: 'checkpoint', checkpoint: 1, since: 500, questions: [], answers: ['reply', 'approve'] };
/** Another ask, whose lone button takes the chord. */
const LEAD_NEXT: CohorteTicketAsk = { kind: 'lead', since: 900, questions: [], answers: ['reply'] };
/** `null`: the ticket asks nothing any more. */
const detail = (id: string, ask: CohorteTicketAsk | null = ASK): CohorteTicketDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 'cp1',
  decisions: [],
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
    draft: () => m.useCohorteStore.getState().answers[key],
    revise: (n: number) => m.useCohorteStore.setState({ snapshot: snap(n) }),
  };
}

/** Answered, Cohorte accepted it, and the read that follows still shows `ask`. */
async function accepted(ask: CohorteTicketAsk | null = ASK) {
  const s = await onTicket();
  s.writeAnswer(A, 'go');
  void s.answerTicket(detail('a'), 'approve');
  last('cohorte_answer').resolve({ ok: true, data: null });
  await settle();
  last('cohorte_ticket').resolve(ok(detail('a', ask)));
  await settle();
  return s;
}

beforeEach(() => {
  calls.length = 0;
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('nothing is sent without a click or a chord (C5)', () => {
  it('sends nothing by reading, choosing, typing or a snapshot', async () => {
    const { writeAnswer, chooseTicket, revise } = await onTicket();
    writeAnswer(A, 'go');
    revise(2);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    chooseTicket(B);
    chooseTicket(A);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(sent('cohorte_answer')).toHaveLength(0);
  });

  it.each(['', '   \n\t', 'x'.repeat(6001), 'a\u0000'])('sends nothing for the words %j', async (words) => {
    const { writeAnswer, answerTicket } = await onTicket();
    writeAnswer(A, words);
    await answerTicket(detail('a'), 'approve');
    expect(sent('cohorte_answer')).toHaveLength(0);
  });

  it('sends nothing for an answer the ask does not offer', async () => {
    const { writeAnswer, answerTicket } = await onTicket();
    writeAnswer(A, 'go');
    await answerTicket(detail('a'), 'continue');
    await answerTicket(detail('a', null), 'approve');
    expect(sent('cohorte_answer')).toHaveLength(0);
  });
});

describe('sending', () => {
  it('passes the words untouched, with the since of the ask on screen', async () => {
    const { writeAnswer, answerTicket, draft } = await onTicket();
    writeAnswer(A, WORDS);
    void answerTicket(detail('a'), 'reply');
    expect(sent('cohorte_answer').map((c) => c.args)).toEqual([{ ...A, answer: 'reply', words: WORDS, askedAt: 500 }]);
    expect(draft()).toMatchObject({ words: WORDS, status: 'busy', answer: 'reply' });
  });

  it('leaves out askedAt when the ask has no since', async () => {
    const { writeAnswer, answerTicket } = await onTicket();
    writeAnswer(A, 'go');
    void answerTicket(detail('a', { ...ASK, since: undefined }), 'approve');
    expect(last('cohorte_answer').args).toStrictEqual({ ...A, answer: 'approve', words: 'go' });
  });

  it('sends once for two clicks, and ignores typing meanwhile', async () => {
    const { writeAnswer, answerTicket, draft } = await onTicket();
    writeAnswer(A, 'go');
    void answerTicket(detail('a'), 'approve');
    void answerTicket(detail('a'), 'approve');
    void answerTicket(detail('a'), 'reply');
    writeAnswer(A, 'other');
    expect(sent('cohorte_answer')).toHaveLength(1);
    expect(draft().words).toBe('go');
  });

  it('runs no action while an answer runs, and no answer while an action runs', async () => {
    const one = await onTicket();
    one.writeAnswer(A, 'go');
    void one.answerTicket(detail('a'), 'approve');
    void one.actOnTicket(A, 'pause');
    expect(sent('cohorte_act')).toHaveLength(0);

    calls.length = 0;
    const two = await onTicket();
    two.writeAnswer(A, 'go');
    void two.actOnTicket(A, 'pause');
    void two.answerTicket(detail('a'), 'approve');
    expect(sent('cohorte_answer')).toHaveLength(0);
  });

  it('changes nothing shown, then reads the ticket again and stays busy until it lands', async () => {
    const { writeAnswer, answerTicket, state, draft } = await onTicket();
    const before = state().detail;
    writeAnswer(A, 'go');
    void answerTicket(detail('a'), 'approve');
    expect(state().detail).toBe(before);
    last('cohorte_answer').resolve({ ok: true, data: null });
    await settle();
    expect(sent('cohorte_ticket')).toHaveLength(2);
    expect(draft().status).toBe('busy');
  });
});

describe('the draft', () => {
  it.each([
    ['a refusal', fail('COHORTE_REFUSED', 'needs a person'), { code: 'COHORTE_REFUSED', message: 'needs a person' }],
    ['a failure', fail('COHORTE_ACTION_FAILED', 'Cohorte did not start. Nothing was done.'), { code: 'COHORTE_ACTION_FAILED', message: 'Cohorte did not start. Nothing was done.' }],
  ])('stays, editable, after %s, across a change of ticket, until the next send', async (_, answer, failure) => {
    const { writeAnswer, answerTicket, chooseTicket, draft } = await onTicket();
    writeAnswer(A, WORDS);
    void answerTicket(detail('a'), 'approve');
    last('cohorte_answer').resolve(answer);
    await settle();
    expect(sent('cohorte_ticket')).toHaveLength(2);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    chooseTicket(B);
    chooseTicket(A);
    expect(draft()).toMatchObject({ words: WORDS, status: 'editing', failure });
    writeAnswer(A, 'again');
    expect(draft()).toMatchObject({ words: 'again', failure });
    void answerTicket(detail('a'), 'approve');
    expect(draft().failure).toBeUndefined();
  });

  it('is not confirmed when the call never answers', async () => {
    const { writeAnswer, answerTicket, draft } = await onTicket();
    writeAnswer(A, 'go');
    void answerTicket(detail('a'), 'approve');
    last('cohorte_answer').reject(new Error('bridge'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(draft().failure?.message).toBe('Cohorte did not confirm. The ticket shows what it reports.');
  });

  it('is kept through a change of ticket while being typed', async () => {
    const { writeAnswer, chooseTicket, draft } = await onTicket();
    writeAnswer(A, 'half a sent');
    chooseTicket(B);
    chooseTicket(A);
    expect(draft().words).toBe('half a sent');
  });

  it('is dropped by the read that shows the ticket has moved', async () => {
    const { draft } = await accepted(null);
    expect(draft()).toBeUndefined();
  });

  it('is dropped when the lead came back with other questions', async () => {
    const { draft } = await accepted({ ...ASK, lead: { message: 'and now?' } });
    expect(draft()).toBeUndefined();
  });

  it('is read-only and sent while the same ask shows, and dropped by a later read', async () => {
    const { draft, revise, writeAnswer, answerTicket } = await accepted();
    expect(draft()).toMatchObject({ words: 'go', status: 'sent' });
    writeAnswer(A, 'x');
    void answerTicket(detail('a'), 'approve');
    expect(draft().words).toBe('go');
    expect(sent('cohorte_answer')).toHaveLength(1);
    revise(2);
    last('cohorte_ticket').resolve(ok(detail('a', null)));
    await settle();
    expect(draft()).toBeUndefined();
  });

  it('asks for one read after ten seconds, and gives the words back if the ticket still waits', async () => {
    const { draft } = await accepted();
    await vi.advanceTimersByTimeAsync(10_049);
    expect(sent('cohorte_ticket')).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(1);
    expect(sent('cohorte_ticket')).toHaveLength(3);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(draft()).toEqual({ words: 'go', status: 'editing', failure: STILL_WAITS, failedOn: askId(ASK) });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(sent('cohorte_ticket')).toHaveLength(3);
    expect(sent('cohorte_answer')).toHaveLength(1);
  });

  it('gives the words back even when the timer fires a millisecond early', async () => {
    const { draft } = await accepted();
    vi.setSystemTime(Date.now() - 1);
    await vi.advanceTimersByTimeAsync(10_050);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(draft()).toMatchObject({ status: 'editing', failure: STILL_WAITS });
  });

  /** Refused, and the read that follows shows `ask`. */
  async function refused(ask: CohorteTicketAsk | null) {
    const s = await onTicket();
    s.writeAnswer(A, 'go');
    void s.answerTicket(detail('a'), 'approve');
    last('cohorte_answer').resolve(fail('COHORTE_ACTION_FAILED', 'The ticket moved on.'));
    await settle();
    last('cohorte_ticket').resolve(ok(detail('a', ask)));
    await settle();
    return s;
  }

  it('holds the chord back once refused words face another ask, until they are edited', async () => {
    const next = { ...ASK, since: 900 };
    const { draft, writeAnswer } = await refused(next);
    expect(heldBack(draft(), next)).toBe(true);
    writeAnswer(A, 'go!');
    expect(heldBack(draft(), next)).toBe(false);
    expect(draft().failure).toBeDefined();
  });

  it('does not hold the chord back when the refused ask still shows', async () => {
    const { draft } = await refused(ASK);
    expect(heldBack(draft(), ASK)).toBe(false);
  });

  it('gives no chord and no hint to a new ask after *still waits*, until the text is edited', async () => {
    const next = LEAD_NEXT;
    const { draft, writeAnswer, revise } = await accepted();
    await vi.advanceTimersByTimeAsync(10_050);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    revise(2);
    last('cohorte_ticket').resolve(ok(detail('a', next)));
    await settle();
    expect(chordToSend(next, draft())).toBeNull();
    expect(answerView(next, draft(), false).buttons.map((b) => b.shortcut)).toEqual([undefined]);
    writeAnswer(A, 'go!');
    expect(chordToSend(next, draft())).toBe('reply');
  });

  /** Refused, the read that follows not yet answered. */
  async function refusedUnread() {
    const s = await onTicket();
    s.writeAnswer(A, 'go');
    void s.answerTicket(detail('a'), 'approve');
    last('cohorte_answer').resolve(fail('COHORTE_ACTION_FAILED', 'The ticket moved on.'));
    await settle();
    return s;
  }

  it('holds the chord back when the read after a refusal fails and a later one shows another ask', async () => {
    const next = LEAD_NEXT;
    const { draft, revise } = await refusedUnread();
    last('cohorte_ticket').reject(new Error('bridge'));
    await settle();
    expect(draft().status).toBe('editing');
    revise(2);
    last('cohorte_ticket').resolve(ok(detail('a', next)));
    await settle();
    expect(chordToSend(next, draft())).toBeNull();
  });

  it('sends nothing while the read after a refusal is delayed, then holds the chord back', async () => {
    const next = LEAD_NEXT;
    const { draft, answerTicket } = await refusedUnread();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(draft().status).toBe('busy');
    await answerTicket(detail('a'), 'approve');
    expect(sent('cohorte_answer')).toHaveLength(1);
    last('cohorte_ticket').resolve(ok(detail('a', next)));
    await settle();
    expect(chordToSend(next, draft())).toBeNull();
  });

  it.each(['before the answer lands', 'while the read is in flight'])('holds the chord back when the ticket is left %s', async (when) => {
    const next = LEAD_NEXT;
    const { writeAnswer, answerTicket, chooseTicket, draft } = await onTicket();
    writeAnswer(A, 'go');
    void answerTicket(detail('a'), 'approve');
    if (when === 'before the answer lands') chooseTicket(B);
    last('cohorte_answer').resolve(fail('COHORTE_ACTION_FAILED', 'The ticket moved on.'));
    await settle();
    if (when === 'while the read is in flight') chooseTicket(B);
    // The read in flight: of `b`, or of `a` as it was left.
    last('cohorte_ticket').resolve(ok(detail(when === 'before the answer lands' ? 'b' : 'a', next)));
    await settle();
    chooseTicket(A);
    last('cohorte_ticket').resolve(ok(detail('a', next)));
    await settle();
    expect(draft().status).toBe('editing');
    expect(chordToSend(next, draft())).toBeNull();
  });

  it('is settled by the read on return when the ticket was left meanwhile', async () => {
    const { writeAnswer, answerTicket, chooseTicket, draft } = await onTicket();
    writeAnswer(A, 'go');
    void answerTicket(detail('a'), 'approve');
    chooseTicket(B);
    last('cohorte_ticket').resolve(ok(detail('b')));
    await settle();
    last('cohorte_answer').resolve({ ok: true, data: null });
    await settle();
    expect(draft().status).toBe('sent');
    await vi.advanceTimersByTimeAsync(10_000);
    chooseTicket(A);
    last('cohorte_ticket').resolve(ok(detail('a')));
    await settle();
    expect(draft()).toMatchObject({ status: 'editing', failure: STILL_WAITS });
  });
});
