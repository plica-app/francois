// The follow of the ticket's log (FR-5 to FR-9): started once, ended on each way out, never
// restarted by itself, late events dropped.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteEvent, CohorteLog, CohorteLogLine } from '../../contract/cohorte-tickets';

const calls: { cmd: string; args: Record<string, string> }[] = [];
let answer: (cmd: string) => Promise<unknown>;
let listens = 0;
let listener: ((e: { payload: CohorteEvent }) => void) | null = null;

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: Record<string, string>) => {
    calls.push({ cmd, args });
    return answer(cmd);
  },
}));
vi.mock('@tauri-apps/api/event', () => ({
  listen: (_channel: string, cb: (e: { payload: CohorteEvent }) => void) => {
    listens += 1;
    listener = cb;
    return Promise.resolve(() => {});
  },
}));

const settle = () => new Promise((r) => setTimeout(r, 0));
const ticket = { projectId: 'p', id: 't' };
const line = (text: string): CohorteLogLine => ({ kind: 'text', text });
const logOf = (...texts: string[]): CohorteLog => ({ run: { id: 'r', stage: 'review', running: true }, lines: texts.map(line) });
const of = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const followId = () => of('cohorte_follow_log')[of('cohorte_follow_log').length - 1].args.followId;
const send = (e: CohorteEvent) => listener?.({ payload: e });
const push = (log: CohorteLog, id = followId()) => send({ type: 'cohorte.log', followId: id, log });

async function load() {
  vi.resetModules();
  const m = await import('./cohorteLogStore');
  return { ...m, state: () => m.useCohorteLogStore.getState() };
}

beforeEach(() => {
  calls.length = 0;
  listens = 0;
  listener = null;
  answer = () => Promise.resolve({ ok: true, data: null });
});

describe('following (FR-5, FR-6)', () => {
  it('starts once with a uuid, subscribed first', async () => {
    const m = await load();
    m.followLog(ticket, 1);
    await settle();
    expect(listens).toBe(1);
    expect(of('cohorte_follow_log')).toHaveLength(1);
    expect(of('cohorte_follow_log')[0].args).toMatchObject(ticket);
    expect(followId()).toMatch(/^[0-9a-f-]{36}$/);
  });

  it('replaces the lines with each answer, keeping the number of each line', async () => {
    const m = await load();
    m.followLog(ticket, 1);
    await settle();
    push(logOf('a', 'b', 'c'));
    expect(m.state().log?.lines.map((l) => l.text)).toEqual(['a', 'b', 'c']);
    expect(m.state().start).toBe(0);
    push(logOf('b', 'c', 'd'));
    expect(m.state().log?.lines).toHaveLength(3);
    expect(m.state().start).toBe(1);
  });

  it('subscribes once over several follows, and ends each one it leaves', async () => {
    const m = await load();
    const leave = m.followLog(ticket, 1);
    await settle();
    const first = followId();
    leave();
    m.followLog({ projectId: 'p', id: 'u' }, 1);
    await settle();
    expect(listens).toBe(1);
    expect(of('cohorte_unfollow_log').map((c) => c.args.followId)).toEqual([first]);
    expect(calls.map((c) => c.cmd)).toEqual(['cohorte_follow_log', 'cohorte_unfollow_log', 'cohorte_follow_log']);
  });

  it('sends the end after the start, even when left at once', async () => {
    const m = await load();
    m.followLog(ticket, 1)();
    await settle();
    expect(calls.map((c) => c.cmd)).toEqual(['cohorte_follow_log', 'cohorte_unfollow_log']);
    expect(calls[1].args.followId).toBe(calls[0].args.followId);
  });

  it('forgets the lines once left, and drops events of another follow', async () => {
    const m = await load();
    const leave = m.followLog(ticket, 1);
    await settle();
    const old = followId();
    push(logOf('a'));
    leave();
    expect(m.state().log).toBeNull();
    push(logOf('late'), old);
    send({ type: 'cohorte.logFailed', followId: old });
    expect(m.state()).toMatchObject({ log: null, failed: false });
    m.followLog(ticket, 1);
    await settle();
    push(logOf('late'), old);
    expect(m.state().log).toBeNull();
  });
});

describe('a follow that fails (FR-9)', () => {
  async function failed() {
    const m = await load();
    const leave = m.followLog(ticket, 1);
    await settle();
    push(logOf('a'));
    send({ type: 'cohorte.logFailed', followId: followId() });
    return { ...m, leave };
  }

  it('keeps the lines and starts nothing by itself', async () => {
    const m = await failed();
    await settle();
    expect(m.state().failed).toBe(true);
    expect(m.state().log?.lines).toHaveLength(1);
    m.projectMoved(1);
    await settle();
    expect(of('cohorte_follow_log')).toHaveLength(1);
  });

  it('starts again on Try again, keeping the lines until the answer', async () => {
    const m = await failed();
    m.retryLog();
    await settle();
    expect(of('cohorte_follow_log')).toHaveLength(2);
    expect(m.state().failed).toBe(false);
    expect(m.state().log?.lines).toHaveLength(1);
    push(logOf('a', 'b'));
    expect(m.state().log?.lines).toHaveLength(2);
  });

  it('starts again once when the project revision moves', async () => {
    const m = await failed();
    m.projectMoved(2);
    m.projectMoved(2);
    await settle();
    expect(of('cohorte_follow_log')).toHaveLength(2);
  });

  it('does not restart a follow that is fine when the revision moves', async () => {
    const m = await load();
    m.followLog(ticket, 1);
    await settle();
    m.projectMoved(2);
    await settle();
    expect(of('cohorte_follow_log')).toHaveLength(1);
  });

  it('says failed when the command refuses or throws', async () => {
    for (const bad of [
      () => Promise.resolve({ ok: false, error: { code: 'INVALID_INPUT', message: 'No such ticket.' } }),
      () => Promise.reject(new Error('gone')),
    ]) {
      answer = bad;
      const m = await load();
      m.followLog(ticket, 1);
      await settle();
      expect(m.state().failed).toBe(true);
    }
  });

  it('sends nothing for a retry after leaving', async () => {
    const m = await failed();
    m.leave();
    m.retryLog();
    m.projectMoved(3);
    await settle();
    expect(of('cohorte_follow_log')).toHaveLength(1);
  });
});

describe('slidBy', () => {
  it('counts the lines that left the top', async () => {
    const { slidBy } = await load();
    const l = (s: string) => [...s].map(line);
    expect(slidBy([], l('ab'))).toBe(0);
    expect(slidBy(l('abc'), l('abcd'))).toBe(0);
    expect(slidBy(l('abc'), l('bcd'))).toBe(1);
    expect(slidBy(l('abc'), l('xyz'))).toBe(3);
  });
});
