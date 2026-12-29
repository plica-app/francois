// Opening, typing, ending and closing the ticket's terminal (FR-6, FR-9, FR-10).
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteSnapshot, CohorteTerminal, CohorteTicketDetail } from '../../contract/cohorte-tickets';

interface Call {
  cmd: string;
  args: unknown;
  resolve: (v: unknown) => void;
}
const calls: Call[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve) => calls.push({ cmd, args, resolve })),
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
  decisions: ['ship'],
  ...over,
});
const term: CohorteTerminal = { shellId: 'sh', decision: 'ship', command: 'cohorte checkpoint a approve --detach', follows: false };

const of = (cmd: string) => calls.filter((c) => c.cmd === cmd);
async function answer(cmd: string, value: unknown) {
  const made = of(cmd);
  const call = made[made.length - 1];
  call?.resolve(value);
  await settle();
}
const readOk = (over: Partial<CohorteTicketDetail> = {}) => answer('cohorte_ticket', { ok: true, data: detail(over) });

async function fresh() {
  vi.resetModules();
  const m = await import('./cohorteStore');
  m.useCohorteStore.setState({ snapshot: snap() });
  m.chooseTicket(A);
  m.watchTicket();
  await readOk();
  return { ...m, state: () => m.useCohorteStore.getState() };
}

beforeEach(() => {
  calls.length = 0;
});

describe('opening', () => {
  it('asks for the decision, and changes nothing until the core answers', async () => {
    const s = await fresh();
    void s.decide('ship');
    expect(of('cohorte_decide').map((c) => c.args)).toEqual([{ ...A, decision: 'ship' }]);
    expect(s.state().deciding).toBe('ship');
    expect(s.state().detail).toEqual(detail());
    void s.decide('ship');
    expect(of('cohorte_decide')).toHaveLength(1);
  });

  it('shows the terminal, untyped and to be focused, and reads the ticket again though the revision did not move', async () => {
    const s = await fresh();
    void s.decide('ship');
    await answer('cohorte_decide', { ok: true, data: term });
    expect(s.state().detail?.terminal).toEqual(term);
    expect(s.state().terminals.sh).toEqual({ typed: false });
    expect(s.state().focusShell).toBe('sh');
    expect(s.state().deciding).toBeNull();
    expect(of('cohorte_ticket')).toHaveLength(2);
  });

  it('keeps what is known of a live terminal the core returns again', async () => {
    const s = await fresh();
    void s.decide('ship');
    await answer('cohorte_decide', { ok: true, data: term });
    s.markTyped('sh');
    void s.decide('abandon');
    await answer('cohorte_decide', { ok: true, data: term });
    expect(s.state().terminals.sh?.typed).toBe(true);
  });

  it('says why it was refused and reads the ticket again', async () => {
    const s = await fresh();
    void s.decide('ship');
    await answer('cohorte_decide', { ok: false, error: { code: 'INVALID_INPUT', message: 'This decision is not possible now.' } });
    expect(s.state().decideError).toBe('This decision is not possible now.');
    expect(s.state().detail).toEqual(detail());
    expect(of('cohorte_ticket')).toHaveLength(2);
  });

  it('drops a refusal for a ticket no longer chosen', async () => {
    const s = await fresh();
    void s.decide('ship');
    s.chooseTicket(B);
    await answer('cohorte_decide', { ok: false, error: { code: 'PTY_ERROR', message: 'no pty' } });
    expect(s.state().decideError).toBeNull();
    expect(s.state().deciding).toBeNull();
  });

  it('ignores a read that started before the terminal opened', async () => {
    const s = await fresh();
    s.useCohorteStore.setState({ snapshot: { ...snap(), projects: [{ projectId: 'p1', read: 'ready', revision: 2, source: 1 }] } });
    void s.decide('ship');
    await answer('cohorte_decide', { ok: true, data: term });
    await readOk(); // the older read, with no terminal
    expect(s.state().detail?.terminal).toEqual(term);
    expect(of('cohorte_ticket')).toHaveLength(3);
  });
});

describe('a first opening, or a shell this window does not know (FR-5)', () => {
  const owner = { kind: 'cohorte', projectId: 'p1', ticketId: 'a' } as const;

  it('is a first opening when the read brings the terminal before the decide resolves', async () => {
    const s = await fresh();
    void s.decide('ship');
    expect(s.attachedBefore(owner, 'sh')).toBe(false);
    s.markAttached('sh');
    await answer('cohorte_decide', { ok: true, data: term });
    // Still untyped: Escape closes it, as on any new terminal.
    expect(s.state().terminals.sh).toEqual({ typed: false, attached: true });
  });

  it('stays one after another ticket was chosen and this one again', async () => {
    const s = await fresh();
    void s.decide('ship');
    s.chooseTicket(B);
    s.chooseTicket(A);
    expect(s.attachedBefore(owner, 'sh')).toBe(false);
  });

  it('counts an unknown shell as attached with no decide pending for its ticket', async () => {
    const s = await fresh();
    expect(s.attachedBefore(owner, 'sh')).toBe(true);
    void s.decide('ship');
    expect(s.attachedBefore({ ...owner, ticketId: 'b' }, 'other')).toBe(true);
    await answer('cohorte_decide', { ok: false, error: { code: 'PTY_ERROR', message: 'no pty' } });
    expect(s.attachedBefore(owner, 'sh')).toBe(true);
    expect(s.state().terminals).toEqual({});
  });

  it('follows the entry once `decide` made it', async () => {
    const s = await fresh();
    void s.decide('ship');
    await answer('cohorte_decide', { ok: true, data: term });
    expect(s.attachedBefore(owner, 'sh')).toBe(false);
    s.markAttached('sh');
    expect(s.attachedBefore(owner, 'sh')).toBe(true);
  });
});

async function opened() {
  const s = await fresh();
  void s.decide('ship');
  await answer('cohorte_decide', { ok: true, data: term });
  await readOk({ terminal: term });
  return s;
}

describe('ending and closing', () => {
  it('reads again once when it ends, and keeps the terminal', async () => {
    const s = await opened();
    const reads = of('cohorte_ticket').length;
    s.markEnded('sh');
    s.markEnded('sh');
    expect(s.state().terminals.sh?.ended).toBe(true);
    expect(of('cohorte_ticket')).toHaveLength(reads + 1);
    expect(s.state().detail?.terminal).toEqual(term);
  });

  it('disposes an ended terminal when another ticket is chosen, never a running one', async () => {
    const s = await opened();
    s.chooseTicket(B);
    expect(of('shell_dispose')).toHaveLength(0);
    s.chooseTicket(A);
    await readOk({ terminal: term });
    await readOk({ terminal: term });
    s.markEnded('sh');
    s.chooseTicket(B);
    expect(of('shell_dispose').map((c) => c.args)).toEqual([{ shellId: 'sh' }]);
  });

  it('closes by disposing of the shell, then reads again and gives the focus back', async () => {
    const s = await opened();
    const reads = of('cohorte_ticket').length;
    void s.closeTerminal('sh');
    expect(of('shell_dispose').map((c) => c.args)).toEqual([{ shellId: 'sh' }]);
    await answer('shell_dispose', { ok: true, data: null });
    expect(s.state().detail?.terminal).toBeUndefined();
    expect(s.state().terminals.sh).toBeUndefined();
    expect(s.state().refocus).toBe(true);
    expect(of('cohorte_ticket')).toHaveLength(reads + 1);
    expect(of('shell_write')).toHaveLength(0);
  });
});
