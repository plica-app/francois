// Drafts, sends and what a snapshot does to them (FR-6, FR-10, FR-13, FR-14, SEC-1).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteLeadQuestion, CohorteSnapshot, CohorteTalk, CohorteTicketRow } from '../../contract/cohorte-tickets';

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

const WHO: CohorteLeadQuestion = { question: 'Who?', multiSelect: false, options: [{ label: 'A' }, { label: 'B' }] };
const WHEN: CohorteLeadQuestion = { question: 'When?', multiSelect: true, options: [{ label: 'Now' }, { label: 'Later' }] };

const talk = (over: Partial<CohorteTalk> = {}): CohorteTalk => ({
  runId: 'r1',
  projectId: 'p1',
  title: 'Break slots',
  need: 'Break slots',
  state: 'asks',
  lane: 'needsYou',
  since: 100,
  questions: [WHO, WHEN],
  tickets: [],
  ...over,
});

const ticket = (id: string): CohorteTicketRow => ({ id, projectId: 'p1', title: id, lane: 'needsYou', ask: 'validate', state: 'validate' });

const snap = (talks: CohorteTalk[] = [talk()], tickets: CohorteTicketRow[] = []): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision: 1, source: 1, talks: true }],
  tickets,
  talks,
  epics: [],
});

const sent = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const last = (cmd: string) => sent(cmd)[sent(cmd).length - 1];
const flush = () => vi.advanceTimersByTimeAsync(0);
const REF = { projectId: 'p1', runId: 'r1' };

async function load(initial: CohorteSnapshot = snap()) {
  vi.resetModules();
  const store = await import('./cohorteStore');
  const talks = await import('./cohorte-talks');
  store.useCohorteStore.setState({ snapshot: initial });
  const state = () => store.useCohorteStore.getState();
  return {
    ...store,
    ...talks,
    state,
    draft: () => state().talkDrafts[talks.talkKey(REF)],
    push: (s: CohorteSnapshot) => store.useCohorteStore.setState({ snapshot: s }),
  };
}

beforeEach(() => {
  calls.length = 0;
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('the choice', () => {
  it('a ticket and a conversation exclude each other, the form opens over the choice', async () => {
    const m = await load(snap([talk()], [ticket('t1')]));
    m.chooseTalk(REF);
    expect(m.state()).toMatchObject({ talk: REF, chosen: null, composing: false });
    m.openNewTicket();
    expect(m.state()).toMatchObject({ talk: REF, chosen: null, composing: true, atList: false });
    m.chooseTicket({ projectId: 'p1', id: 't1' });
    expect(m.state()).toMatchObject({ talk: null, composing: false });
    m.chooseTalk(REF);
    expect(m.state().chosen).toBeNull();
  });
});

describe('closing the form', () => {
  const T1 = { projectId: 'p1', id: 't1' };
  const base = () => snap([talk()], [ticket('t1')]);
  type M = Awaited<ReturnType<typeof load>>;

  it.each<[string, (m: M) => void, object]>([
    ['a ticket', (m) => m.chooseTicket(T1), { chosen: T1, talk: null }],
    ['a conversation', (m) => m.chooseTalk(REF), { chosen: null, talk: REF }],
    ['nothing', () => {}, { chosen: null, talk: null }],
  ])('brings back %s, on the list', async (_name, choose, expected) => {
    const m = await load(base());
    choose(m);
    m.openNewTicket();
    m.closeNewTicket();
    expect(m.state()).toMatchObject({ ...expected, composing: false, atList: true });
  });

  it('keeps the read, the failure and an ended terminal, and lets nothing but the list take the focus', async () => {
    const m = await load(base());
    m.chooseTicket(T1);
    const detail = { ...T1, terminal: { shellId: 's1' } } as never;
    const failures = { [m.ticketKey(T1)]: { action: 'stop' as const, code: 'X', message: 'x' } };
    m.useCohorteStore.setState({ detail, failures, terminals: { s1: { ended: true } }, confirming: true });
    m.openNewTicket();
    expect(m.state()).toMatchObject({ confirming: false, detail, failures, terminals: { s1: { ended: true } } });
    m.useCohorteStore.setState({ refocus: true, focusShell: 's1', reveal: true, focusPanel: true });
    m.closeNewTicket();
    expect(m.state()).toMatchObject({
      detail,
      failures,
      terminals: { s1: { ended: true } },
      reveal: false,
      focusPanel: false,
      refocus: false,
      focusShell: null,
    });
    expect(sent('shell_dispose')).toEqual([]);
  });

  it.each(['editing', 'busy', 'waiting'] as const)('leaves the draft as it is while %s', async (status) => {
    const m = await load(snap([]));
    const newTicket = { projectId: 'p1', need: 'words', status, failure: { code: 'X', message: 'x' } };
    m.openNewTicket();
    m.useCohorteStore.setState({ newTicket });
    m.closeNewTicket();
    expect(m.state().newTicket).toBe(newTicket);
    m.openNewTicket();
    expect(m.state().newTicket).toBe(newTicket);
  });

  it('is a no-op while the form is not open', async () => {
    const m = await load(base());
    m.chooseTicket(T1);
    const before = m.state();
    m.closeNewTicket();
    expect(m.state()).toBe(before);
  });

  it.each<[string, (m: M) => void]>([
    ['the ticket underneath', (m) => m.chooseTicket(T1)],
    ['a conversation', (m) => m.chooseTalk(REF)],
  ])('choosing %s closes the form', async (_name, again) => {
    const m = await load(base());
    m.chooseTicket(T1);
    m.writeNeed('');
    m.openNewTicket();
    m.writeNeed('kept');
    again(m);
    expect(m.state()).toMatchObject({ composing: false, atList: false });
    expect(m.state().newTicket.need).toBe('kept');
  });

  it('choosing the conversation underneath closes the form', async () => {
    const m = await load(base());
    m.chooseTalk(REF);
    m.openNewTicket();
    m.chooseTalk(REF);
    expect(m.state()).toMatchObject({ talk: REF, composing: false, atList: false });
  });

  it('a need reported after the form was closed leaves the user where they are', async () => {
    const m = await load(snap([], [ticket('t1')]));
    m.chooseTicket(T1);
    m.openNewTicket();
    m.writeNeed('need');
    void m.sendNeed('p1');
    last('cohorte_start_talk').resolve({ ok: true, data: { runId: 'r9' } });
    await flush();
    m.closeNewTicket();
    m.push(snap([talk({ runId: 'r9' })], [ticket('t1')]));
    expect(m.state()).toMatchObject({ talk: null, chosen: T1, composing: false });
    expect(m.state().newTicket.need).toBe('');
  });
});

describe('drafts (FR-10)', () => {
  it('keeps one per conversation across a change of row', async () => {
    const m = await load(snap([talk(), talk({ runId: 'r2' })]));
    m.togglePick(talk(), 0, 1);
    m.writeReply(talk({ runId: 'r2' }), 'typed');
    m.chooseTalk({ projectId: 'p1', runId: 'r2' });
    m.chooseTalk(REF);
    expect(m.draft().picks[0].chosen).toEqual([1]);
    expect(m.state().talkDrafts[m.talkKey({ projectId: 'p1', runId: 'r2' })].words).toBe('typed');
  });

  it('a radio replaces the choice, a checkbox adds and removes', async () => {
    const m = await load();
    m.togglePick(talk(), 0, 0);
    m.togglePick(talk(), 0, 1);
    m.togglePick(talk(), 1, 0);
    m.togglePick(talk(), 1, 1);
    expect(m.draft().picks[0].chosen).toEqual([1]);
    expect(m.draft().picks[1].chosen).toEqual([0, 1]);
    m.togglePick(talk(), 1, 0);
    expect(m.draft().picks[1].chosen).toEqual([1]);
    // Own words are one more radio: they leave the options.
    m.toggleOwn(talk(), 0);
    expect(m.draft().picks[0]).toEqual({ chosen: [], own: true });
    m.togglePick(talk(), 0, 0);
    expect(m.draft().picks[0]).toEqual({ chosen: [0], own: false });
  });

  it('new questions drop the choices and keep the free text', async () => {
    const m = await load();
    m.togglePick(talk(), 0, 1);
    m.writeOwn(talk(), 1, 'mine');
    m.writeReply(talk(), 'free words');
    m.goStep(talk(), 1);
    m.push(snap([talk({ questions: [WHO, WHEN, WHO] })]));
    expect(m.draft().picks).toEqual([]);
    expect(m.draft().step).toBe(0);
    expect(m.draft().words).toBe('free words');
    expect(m.draft().own[m.questionKey(WHEN)]).toBe('mine');
  });
});

describe('a reply', () => {
  it('nothing is sent by choosing, moving to the next question or a snapshot', async () => {
    const m = await load();
    m.chooseTalk(REF);
    m.togglePick(talk(), 0, 0);
    m.goStep(talk(), 1);
    m.push(snap([talk({ since: 101 })]));
    expect(calls.filter((c) => c.cmd.startsWith('cohorte_'))).toEqual([]);
  });

  it('sends the words as they are, with `since`, once', async () => {
    const m = await load();
    void m.sendReply(talk(), '  hi  ');
    void m.sendReply(talk(), '  hi  ');
    expect(sent('cohorte_reply_talk').map((c) => c.args)).toEqual([{ projectId: 'p1', runId: 'r1', words: '  hi  ', askedAt: 100 }]);
    expect(m.draft().status).toBe('busy');
  });

  it('a refusal keeps what was chosen and says why', async () => {
    const m = await load();
    m.togglePick(talk(), 0, 1);
    void m.sendReply(talk(), 'x');
    last('cohorte_reply_talk').resolve({ ok: false, error: { code: 'COHORTE_REFUSED', message: 'No.' } });
    await flush();
    expect(m.draft()).toMatchObject({ status: 'editing', failure: { code: 'COHORTE_REFUSED', message: 'No.' } });
    expect(m.draft().picks[0].chosen).toEqual([1]);
  });

  it('questions that arrived while it was sending drop the choices when it fails', async () => {
    const m = await load();
    m.togglePick(talk(), 0, 1);
    m.writeReply(talk(), 'free words');
    m.goStep(talk(), 1);
    void m.sendReply(talk(), 'x');
    m.push(snap([talk({ since: 101, questions: [WHEN, WHO] })]));
    last('cohorte_reply_talk').resolve({ ok: false, error: { code: 'COHORTE_REFUSED', message: 'No.' } });
    await flush();
    expect(m.draft().picks).toEqual([]);
    expect(m.draft().step).toBe(0);
    expect(m.draft().words).toBe('free words');
    expect(m.draft()).toMatchObject({ status: 'editing', failure: { code: 'COHORTE_REFUSED', message: 'No.' } });
  });

  it('a rejected invoke says Cohorte did not confirm', async () => {
    const m = await load();
    void m.sendReply(talk(), 'x');
    last('cohorte_reply_talk').reject(new Error('ipc'));
    await flush();
    expect(m.draft().failure?.message).toBe('Cohorte did not confirm. Look in the list before sending again.');
  });

  it('accepted stays read-only until the state or since moves, then is dropped', async () => {
    const m = await load();
    void m.sendReply(talk(), 'x');
    last('cohorte_reply_talk').resolve({ ok: true, data: null });
    await flush();
    expect(m.draft().status).toBe('sent');
    m.push(snap([talk()]));
    expect(m.draft().status).toBe('sent');
    m.push(snap([talk({ state: 'writing', since: 200, questions: [] })]));
    expect(m.draft()).toBeUndefined();
  });

  it('a new `since` alone drops it', async () => {
    const m = await load();
    void m.sendReply(talk(), 'x');
    last('cohorte_reply_talk').resolve({ ok: true, data: null });
    await flush();
    m.push(snap([talk({ since: 101 })]));
    expect(m.draft()).toBeUndefined();
  });

  it('still the same 10 s later is editable again with the still-waits sentence', async () => {
    const m = await load();
    void m.sendReply(talk(), 'x');
    last('cohorte_reply_talk').resolve({ ok: true, data: null });
    await flush();
    await vi.advanceTimersByTimeAsync(9_999);
    expect(m.draft().status).toBe('sent');
    await vi.advanceTimersByTimeAsync(100);
    expect(m.draft()).toMatchObject({ status: 'editing', failure: { message: 'Cohorte took your reply, but the conversation still waits here.' } });
  });

  it('words that cannot be sent send nothing', async () => {
    const m = await load();
    await m.sendReply(talk(), '   ');
    await m.sendReply(talk(), 'a\u0007b');
    await m.sendReply(talk({ state: 'writing' }), 'x');
    expect(sent('cohorte_reply_talk')).toEqual([]);
  });
});

describe('a drop', () => {
  it('runs once and drops the draft when the conversation is gone', async () => {
    const m = await load();
    void m.dropTalk(talk());
    void m.dropTalk(talk());
    expect(sent('cohorte_drop_talk').map((c) => c.args)).toEqual([{ projectId: 'p1', runId: 'r1' }]);
    last('cohorte_drop_talk').resolve({ ok: true, data: null });
    await flush();
    expect(m.draft().status).toBe('sent');
    m.push(snap([]));
    expect(m.draft()).toBeUndefined();
  });

  it('a failure is shown and the conversation stays', async () => {
    const m = await load();
    void m.dropTalk(talk());
    last('cohorte_drop_talk').resolve({ ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'Could not read this conversation. Nothing was sent.' } });
    await flush();
    expect(m.draft().failure?.message).toBe('Could not read this conversation. Nothing was sent.');
  });
});

describe('a new ticket (FR-6)', () => {
  async function asked(m: Awaited<ReturnType<typeof load>>, answer: unknown) {
    m.openNewTicket();
    m.writeNeed('  my need  ');
    void m.sendNeed('p1');
    void m.sendNeed('p1');
    last('cohorte_start_talk').resolve(answer);
    await flush();
  }
  const ACCEPTED = { ok: true, data: { runId: 'r9' } };

  it('sends the need as it is, once, and keeps it read-only until the snapshot holds the run', async () => {
    const m = await load(snap([]));
    await asked(m, ACCEPTED);
    expect(sent('cohorte_start_talk').map((c) => c.args)).toEqual([{ projectId: 'p1', need: '  my need  ' }]);
    expect(m.state().newTicket).toMatchObject({ status: 'waiting', need: '  my need  ' });
    m.push(snap([talk({ runId: 'r9' })]));
    expect(m.state().newTicket).toMatchObject({ status: 'editing', need: '' });
    expect(m.state()).toMatchObject({ composing: false, talk: { projectId: 'p1', runId: 'r9' } });
  });

  it('does not take the user back if they went elsewhere', async () => {
    const m = await load(snap([], [ticket('t1')]));
    await asked(m, ACCEPTED);
    m.chooseTicket({ projectId: 'p1', id: 't1' });
    m.push(snap([talk({ runId: 'r9' })], [ticket('t1')]));
    expect(m.state().talk).toBeNull();
    expect(m.state().chosen?.id).toBe('t1');
    expect(m.state().newTicket.need).toBe('');
  });

  it('not reported 10 s after the answer: editable again with the look-in-the-list sentence', async () => {
    const m = await load(snap([]));
    await asked(m, ACCEPTED);
    await vi.advanceTimersByTimeAsync(10_100);
    expect(m.state().newTicket).toMatchObject({
      status: 'editing',
      need: '  my need  ',
      failure: { message: 'Cohorte took it, but has not shown the conversation yet. Look in the list before sending again.' },
    });
  });

  it('no runId: editable at once', async () => {
    const m = await load(snap([]));
    await asked(m, { ok: true, data: {} });
    expect(m.state().newTicket.status).toBe('editing');
    expect(m.state().newTicket.failure?.message).toContain('Look in the list');
  });

  it('a refusal keeps the words', async () => {
    const m = await load(snap([]));
    await asked(m, { ok: false, error: { code: 'COHORTE_REFUSED', message: 'No.' } });
    expect(m.state().newTicket).toMatchObject({ status: 'editing', need: '  my need  ', failure: { message: 'No.' } });
  });

  it('blank words send nothing', async () => {
    const m = await load(snap([]));
    m.writeNeed('  \n ');
    await m.sendNeed('p1');
    expect(sent('cohorte_start_talk')).toEqual([]);
  });
});

describe('filed (FR-13)', () => {
  const filed = talk({ state: 'filed', lane: undefined, questions: [], tickets: ['missing', 't2'] });

  it('chooses the first of its tickets that has a row, when it was on screen', async () => {
    const m = await load();
    m.chooseTalk(REF);
    m.push(snap([filed], [ticket('t2')]));
    expect(m.state().talk).toBeNull();
    expect(m.state().chosen).toEqual({ projectId: 'p1', id: 't2' });
  });

  it('leaves a narrow screen on the list', async () => {
    const m = await load();
    m.chooseTalk(REF);
    m.backToTickets();
    m.push(snap([filed], [ticket('t2')]));
    expect(m.state().atList).toBe(true);
  });

  it('takes its place under the open form, which stays open', async () => {
    const m = await load();
    m.chooseTalk(REF);
    m.openNewTicket();
    m.writeNeed('typed');
    m.push(snap([filed], [ticket('t2')]));
    expect(m.state()).toMatchObject({ talk: null, chosen: { projectId: 'p1', id: 't2' }, composing: true, atList: false });
    expect(m.state().newTicket.need).toBe('typed');
    m.closeNewTicket();
    expect(m.state()).toMatchObject({ chosen: { projectId: 'p1', id: 't2' }, composing: false });
  });

  it('does nothing when it was not the one on screen', async () => {
    const m = await load(snap([talk()], [ticket('t1')]));
    m.chooseTicket({ projectId: 'p1', id: 't1' });
    m.push(snap([filed], [ticket('t1'), ticket('t2')]));
    expect(m.state().chosen?.id).toBe('t1');
  });
});

describe('the N key (FR-14)', () => {
  it('opens the form in the Cohorte view only when a project there uses Cohorte', async () => {
    const m = await load(snap([]));
    const { useStore } = await import('./store');
    useStore.setState({ mainTab: 'session', activeProjectId: null });
    expect(m.takeNewTicketKey()).toBe(false);
    useStore.setState({ mainTab: 'cohorte' });
    expect(m.takeNewTicketKey()).toBe(true);
    expect(m.state().composing).toBe(true);
  });

  it('does nothing, and keeps the key, when no project in view uses Cohorte', async () => {
    const m = await load(snap([]));
    const { useStore } = await import('./store');
    useStore.setState({ mainTab: 'cohorte', activeProjectId: 'elsewhere' });
    expect(m.takeNewTicketKey()).toBe(true);
    expect(m.state().composing).toBe(false);
  });
});

describe('a project with a wrong Cohorte folder', () => {
  const wrong = { projectId: 'p2', read: 'unavailable' as const, revision: 0, source: 0, problem: { kind: 'wrongFolder' as const } };

  it('does not count as using Cohorte for New ticket', async () => {
    const m = await load({ ...snap([]), projects: [wrong] });
    const { useStore } = await import('./store');
    expect(m.cohorteInView(m.state().snapshot, null)).toBe(false);
    useStore.setState({ mainTab: 'cohorte', activeProjectId: null });
    expect(m.takeNewTicketKey()).toBe(true);
    expect(m.state().composing).toBe(false);
  });

  it('is left out of the form’s project list', async () => {
    const m = await load();
    const both = { ...snap([]), projects: [...snap([]).projects, wrong] };
    expect(m.newTicketProjects(both, null).map((p) => p.projectId)).toEqual(['p1']);
    expect(m.newTicketProjects(both, 'p2')).toEqual([]);
    expect(m.cohorteInView(both, null)).toBe(true);
  });
});
