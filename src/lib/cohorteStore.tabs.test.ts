// The selected tab of the chosen ticket and the request for its field (FR-6, FR-11).
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';

const calls: { cmd: string; resolve: (v: unknown) => void }[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string) => new Promise((resolve) => calls.push({ cmd, resolve })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const A = { projectId: 'p1', id: 'a' };
const B = { projectId: 'p1', id: 'b' };
const cp1: CohorteTicketAsk = { kind: 'checkpoint', checkpoint: 1, questions: [], answers: ['reply', 'approve'] };

const snap = (revision: number): CohorteSnapshot => ({
  planned: true,
  projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
  tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', state: 'cp1' })),
  talks: [],
  epics: [],
});
const detail = (id: string, ask?: CohorteTicketAsk): CohorteTicketDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 'cp1',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  ...(ask ? { ask } : {}),
});
const settle = () => new Promise((r) => setTimeout(r, 0));

async function opened(ask?: CohorteTicketAsk) {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap(1) });
  m.chooseTicket(A);
  m.watchTicket();
  calls[0].resolve({ ok: true, data: detail('a', ask) });
  await settle();
  const state = () => m.useCohorteStore.getState();
  const reread = async (next?: CohorteTicketAsk) => {
    const revision = state().snapshot!.projects[0].revision + 1;
    m.useCohorteStore.setState({ snapshot: snap(revision) });
    calls[calls.length - 1].resolve({ ok: true, data: detail('a', next) });
    await settle();
  };
  return { ...m, state, reread };
}

beforeEach(() => {
  calls.length = 0;
});

describe('the selected tab', () => {
  it('is the tab of the ask once the ticket is read', async () => {
    const { state } = await opened(cp1);
    expect(state().tab).toMatchObject({ tab: 'plan', picked: false });
  });

  it('stays where the user picked it, whatever a read brings', async () => {
    const { state, pickTab, reread } = await opened();
    pickTab('ticket');
    await reread(cp1);
    expect(state().tab).toMatchObject({ tab: 'ticket', picked: true });
  });

  it('returns to the ask when the same ticket is chosen again', async () => {
    const { state, pickTab, chooseTicket } = await opened(cp1);
    pickTab('ticket');
    chooseTicket(A);
    expect(state().tab).toMatchObject({ tab: 'plan', picked: false });
  });

  it('is forgotten with another ticket', async () => {
    const { state, chooseTicket } = await opened(cp1);
    chooseTicket(B);
    expect(state().tab).toBeNull();
  });
});

describe('the detailed read after the choice (decide-tab spec FR-3, FR-4)', () => {
  const cp3: CohorteTicketAsk = { kind: 'checkpoint', checkpoint: 3, since: 10, questions: [], answers: [] };
  const decided = { decide: { since: 10, points: [], items: [], criteria: {}, choices: [] } };
  const flush = () => vi.advanceTimersByTimeAsync(0);
  const last = (cmd: string) => calls.filter((c) => c.cmd === cmd).slice(-1)[0];
  const readTicket = async (ask?: CohorteTicketAsk) => {
    last('cohorte_ticket').resolve({ ok: true, data: { ...detail('a', ask), branch: 'feat/a' } });
    await flush();
  };
  const readMore = async (data: unknown) => {
    last('cohorte_ticket_more').resolve({ ok: true, data });
    await flush();
  };

  beforeEach(() => {
    vi.useFakeTimers();
    return () => vi.useRealTimers();
  });

  async function watched() {
    vi.resetModules();
    const m = await import('./cohorteStore');
    m.useCohorteStore.setState({ snapshot: snap(1) });
    m.chooseTicket(A);
    const release = m.watchTicket();
    const state = () => m.useCohorteStore.getState();
    const moved = async (ask: CohorteTicketAsk) => {
      m.useCohorteStore.setState({ snapshot: snap(state().snapshot!.projects[0].revision + 1) });
      await readTicket(ask);
    };
    return { ...m, state, release, moved };
  }

  it('moves to Decide when the read of a new ask brings it', async () => {
    const { state, moved } = await watched();
    await readTicket();
    await readMore({});
    await moved(cp3);
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'decide', picked: false });
  });

  it('waits past a read that was already running', async () => {
    const { state, moved } = await watched();
    await readTicket();
    await moved(cp3);
    await readMore({});
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'decide', picked: false });
  });

  it('leaves a picked tab', async () => {
    const { state, moved, pickTab } = await watched();
    await readTicket();
    await readMore({});
    await moved(cp3);
    pickTab('ticket');
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'ticket', picked: true });
  });

  it('does not move once the read of the new ask brought nothing', async () => {
    const { state, moved } = await watched();
    await readTicket();
    await readMore({});
    await moved(cp3);
    await readMore({});
    await moved(cp3);
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'ticket' });
  });

  it('does not move after a first read that was not waited for', async () => {
    const { state } = await watched();
    await readTicket(cp3);
    await vi.advanceTimersByTimeAsync(10_000);
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'ticket', picked: false });
  });

  it('chooses afresh when the wait starts on a page read while off screen', async () => {
    const { state, release, watchTicket } = await watched();
    release();
    await readTicket(cp3);
    watchTicket();
    await flush();
    await readMore(decided);
    expect(state().tab).toMatchObject({ tab: 'decide', picked: false });
  });
});

describe('going to the field', () => {
  it('selects the ask tab, asks for the focus and says the words are missing', async () => {
    const { state, pickTab, goToField, writeAnswer, consumeFocusField, ticketKey } = await opened(cp1);
    pickTab('ticket');
    goToField(A, 'plan', true);
    expect(state().tab).toMatchObject({ tab: 'plan' });
    expect(state().focusField).toBe(true);
    expect(state().wordsAsked).toBe(ticketKey(A));
    consumeFocusField();
    expect(state().focusField).toBe(false);
    writeAnswer(A, 'g');
    expect(state().wordsAsked).toBeNull();
  });

  it('says nothing about missing words when there are some', async () => {
    const { state, goToField } = await opened(cp1);
    goToField(A, 'plan', false);
    expect(state().wordsAsked).toBeNull();
  });

  it('sends nothing', async () => {
    const { goToField } = await opened(cp1);
    goToField(A, 'plan', true);
    expect(calls.map((c) => c.cmd)).toEqual(['cohorte_ticket']);
  });

  it('picks nothing while the tabs still wait, and still asks for the focus', async () => {
    const { state, goToField, ticketKey } = await opened(cp1);
    const before = state().tab;
    goToField(A, null, true);
    expect(state().tab).toBe(before);
    expect(state().focusField).toBe(true);
    expect(state().wordsAsked).toBe(ticketKey(A));
    expect(calls.map((c) => c.cmd)).toEqual(['cohorte_ticket']);
  });

  it('is forgotten when the ticket is left', async () => {
    const { state, goToField, chooseTicket } = await opened(cp1);
    goToField(A, 'plan', true);
    chooseTicket(B);
    expect(state()).toMatchObject({ focusField: false, wordsAsked: null });
  });
});
