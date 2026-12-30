// What a ticket changed: when it is read, what a failure leaves, which file and which diff (FR-2,
// FR-3, FR-7, FR-10).
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteChanges, CohorteFileDiff, CohorteSnapshot, CohorteTicketDetail } from '../../contract/cohorte-tickets';

const calls: { cmd: string; args: unknown; resolve: (v: unknown) => void; reject: (e: unknown) => void }[] = [];

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => new Promise((resolve, reject) => calls.push({ cmd, args, resolve, reject })),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

const settle = () => new Promise((r) => setTimeout(r, 0));
const ok = (data: unknown) => ({ ok: true, data });
const fail = { ok: false, error: { code: 'COHORTE_READ_FAILED', message: 'no' } };
const of = (cmd: string) => calls.filter((c) => c.cmd === cmd);
const lastOf = (cmd: string) => of(cmd)[of(cmd).length - 1];
const pathsAsked = () => of('cohorte_file_diff').map((c) => JSON.stringify(c.args));

const detail = (id = 'a', over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id,
  projectId: 'p1',
  title: id,
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  branch: `feat/${id}`,
  ...over,
});
const changes = (paths: string[], over: Partial<CohorteChanges> = {}): CohorteChanges => ({
  groups: [{ name: 'core', additions: 1, deletions: 0, files: paths.map((path) => ({ path, status: 'modified', additions: 1, deletions: 0, binary: false })) }],
  files: paths.length,
  more: 0,
  ...over,
});
const diff = (path: string, text = 'x'): CohorteFileDiff => ({ path, lines: [{ kind: 'add', newNo: 1, text }] });

async function load() {
  vi.resetModules();
  const m = await import('./cohorteChangesStore');
  return { ...m, state: () => m.useCohorteChangesStore.getState() };
}

/** Read, listed. */
async function listed(paths = ['a', 'b', 'c']) {
  const m = await load();
  m.changesTicketRead(detail());
  lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(paths) }));
  await settle();
  return m;
}

beforeEach(() => {
  calls.length = 0;
});

describe('reading the list', () => {
  it('reads a taken ticket only', async () => {
    const { changesTicketRead } = await load();
    changesTicketRead(detail('a', { branch: undefined }));
    expect(calls).toEqual([]);
    changesTicketRead(detail());
    expect(of('cohorte_ticket_more')).toHaveLength(1);
    expect(JSON.stringify(calls[0].args)).toContain('"id":"a"');
  });

  it('runs one at a time, and once more after it whatever asked meanwhile', async () => {
    const { changesTicketRead, refreshChanges } = await load();
    changesTicketRead(detail());
    refreshChanges();
    refreshChanges();
    changesTicketRead(detail());
    expect(of('cohorte_ticket_more')).toHaveLength(1);
    calls[0].resolve(ok({ changes: changes(['a']) }));
    await settle();
    expect(of('cohorte_ticket_more')).toHaveLength(2);
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    expect(of('cohorte_ticket_more')).toHaveLength(2);
  });

  it('drops the answer of a ticket no longer chosen, and reads the last one asked', async () => {
    const { changesTicketRead, changesLeft, state } = await load();
    changesTicketRead(detail('a'));
    changesLeft();
    changesTicketRead(detail('b'));
    changesLeft();
    changesTicketRead(detail('c'));
    calls[0].resolve(ok({ changes: changes(['old']) }));
    await settle();
    expect(state().changes).toBeNull();
    expect(of('cohorte_ticket_more')).toHaveLength(2);
    expect(JSON.stringify(calls[1].args)).toContain('"id":"c"');
  });

  it('starts nothing for a page that is not on screen any more', async () => {
    const { changesTicketRead, changesHidden } = await load();
    changesTicketRead(detail());
    changesTicketRead(detail());
    changesHidden();
    calls[0].resolve(ok({ changes: changes(['a']) }));
    await settle();
    expect(of('cohorte_ticket_more')).toHaveLength(1);
  });

  it('reads on return only what was never answered', async () => {
    const { changesShown, changesTicketRead, changesHidden } = await load();
    changesShown(detail());
    expect(of('cohorte_ticket_more')).toHaveLength(1);
    changesShown(detail());
    expect(of('cohorte_ticket_more')).toHaveLength(1);
    calls[0].resolve(ok({}));
    await settle();
    changesHidden();
    changesShown(detail());
    changesTicketRead(detail('a', { branch: undefined }));
    expect(of('cohorte_ticket_more')).toHaveLength(1);
  });
});

describe('the tab', () => {
  it('is absent before the first answer, with nothing published or nothing changed', async () => {
    const { changesTicketRead, hasChangesTab, state } = await load();
    expect(hasChangesTab(state())).toBe(false);
    changesTicketRead(detail());
    lastOf('cohorte_ticket_more').resolve(ok({}));
    await settle();
    expect(hasChangesTab(state())).toBe(false);
    changesTicketRead(detail());
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes([]) }));
    await settle();
    expect(hasChangesTab(state())).toBe(false);
  });

  it('is there with files, with an error, and when the read failed', async () => {
    const m = await listed();
    expect(m.hasChangesTab(m.state())).toBe(true);
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes([], { error: 'its worktree is gone' }) }));
    await settle();
    expect(m.hasChangesTab(m.state())).toBe(true);
    const n = await load();
    n.changesTicketRead(detail());
    lastOf('cohorte_ticket_more').resolve(fail);
    await settle();
    expect(n.hasChangesTab(n.state())).toBe(true);
  });
});

describe('a read that fails', () => {
  it('keeps the list and says so, until a read succeeds', async () => {
    const m = await listed();
    m.refreshChanges();
    lastOf('cohorte_ticket_more').reject(new Error('bridge'));
    await settle();
    expect(m.state().failed).toBe(true);
    expect(m.state().changes?.files).toBe(3);
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    expect(m.state().failed).toBe(false);
  });
});

describe('the chosen file', () => {
  it('stays while it is listed, else it is forgotten', async () => {
    const m = await listed();
    m.chooseFile('b');
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['c', 'b']) }));
    await settle();
    expect(m.state().chosen).toBe('b');
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['c']) }));
    await settle();
    expect(m.state().chosen).toBeNull();
  });

  it('is forgotten on leaving the ticket', async () => {
    const m = await listed();
    m.chooseFile('b');
    m.changesLeft();
    expect(m.state()).toMatchObject({ chosen: null, changes: null, answered: false });
  });
});

describe('reading a diff', () => {
  it('runs one, then one for the file it stopped on', async () => {
    const m = await listed();
    m.wantDiff('a');
    m.wantDiff('b');
    m.wantDiff('c');
    expect(of('cohorte_file_diff')).toHaveLength(1);
    calls[1].resolve(ok(diff('a')));
    await settle();
    expect(of('cohorte_file_diff')).toHaveLength(2);
    expect(pathsAsked()[1]).toContain('"path":"c"');
    expect(m.state().diffs.a).toBeDefined();
  });

  it('keeps what it read, until the list is read again', async () => {
    const m = await listed();
    m.wantDiff('a');
    lastOf('cohorte_file_diff').resolve(ok(diff('a')));
    await settle();
    m.wantDiff('b');
    lastOf('cohorte_file_diff').resolve(ok(diff('b')));
    await settle();
    m.wantDiff('a');
    expect(of('cohorte_file_diff')).toHaveLength(2);
  });

  it('reads the shown one again after the list, showing the old answer until the new one', async () => {
    const m = await listed();
    m.chooseFile('a');
    m.wantDiff('a');
    lastOf('cohorte_file_diff').resolve(ok(diff('a', 'old')));
    await settle();
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a', 'b']) }));
    await settle();
    expect(of('cohorte_file_diff')).toHaveLength(2);
    expect(m.state().diffs.a.lines[0].text).toBe('old');
    lastOf('cohorte_file_diff').resolve(ok(diff('a', 'new')));
    await settle();
    expect(m.state().diffs.a.lines[0].text).toBe('new');
  });

  it('drops an answer that belongs to the list before, and reads again', async () => {
    const m = await listed();
    m.wantDiff('a');
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    lastOf('cohorte_file_diff').resolve(ok(diff('a', 'old')));
    await settle();
    expect(m.state().diffs.a).toBeUndefined();
    expect(of('cohorte_file_diff')).toHaveLength(2);
  });

  it('says it failed, does not retry alone, and does on Try again', async () => {
    const m = await listed();
    m.wantDiff('a');
    lastOf('cohorte_file_diff').resolve(fail);
    await settle();
    expect(m.state().diffFailed.a).toBe(true);
    m.wantDiff('a');
    expect(of('cohorte_file_diff')).toHaveLength(1);
    m.retryDiff('a');
    expect(of('cohorte_file_diff')).toHaveLength(2);
  });

  it.each(['constructor', 'toString', '__proto__'])('reads a file named %s like any other', async (name) => {
    const m = await listed([name, 'b']);
    m.chooseFile(name);
    m.wantDiff(name);
    expect(of('cohorte_file_diff')).toHaveLength(1);
    expect(pathsAsked()[0]).toContain(`"path":"${name}"`);
    lastOf('cohorte_file_diff').resolve(fail);
    await settle();
    m.retryDiff(name);
    expect(of('cohorte_file_diff')).toHaveLength(2);
    lastOf('cohorte_file_diff').resolve(ok(diff(name)));
    await settle();
    m.wantDiff(name);
    expect(of('cohorte_file_diff')).toHaveLength(2);
    // A new list keeps the chosen file's old answer and reads it again.
    m.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes([name]) }));
    await settle();
    expect(of('cohorte_file_diff')).toHaveLength(3);
    expect(Object.keys(m.state().diffs)).toEqual([name]);
  });

  it('reads nothing once the tab is gone', async () => {
    const m = await listed();
    m.wantDiff('a');
    m.wantDiff('b');
    m.wantDiff(null);
    lastOf('cohorte_file_diff').resolve(ok(diff('a')));
    await settle();
    expect(of('cohorte_file_diff')).toHaveLength(1);
  });

  it('ignores a late answer for a ticket left', async () => {
    const m = await listed();
    m.wantDiff('a');
    m.changesLeft();
    lastOf('cohorte_file_diff').resolve(ok(diff('a')));
    await settle();
    expect(m.state().diffs).toEqual({});
  });
});

describe('with the ticket store', () => {
  const snap = (revision: number): CohorteSnapshot => ({
    planned: true,
    projects: [{ projectId: 'p1', read: 'ready', revision, source: 1 }],
    tickets: ['a', 'b'].map((id) => ({ id, projectId: 'p1', title: id, lane: 'needsYou', state: 's' })),
    talks: [],
    epics: [],
  });

  async function opened() {
    vi.resetModules();
    const m = await import('./cohorteStore');
    const c = await import('./cohorteChangesStore');
    m.useCohorteStore.setState({ snapshot: snap(1) });
    m.chooseTicket({ projectId: 'p1', id: 'a' });
    const release = m.watchTicket();
    lastOf('cohorte_ticket').resolve(ok(detail()));
    await settle();
    return { ...m, c, release, state: () => m.useCohorteStore.getState() };
  }

  it('reads the changes after each read of the ticket', async () => {
    const { useCohorteStore } = await opened();
    expect(of('cohorte_ticket_more')).toHaveLength(1);
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    useCohorteStore.setState({ snapshot: snap(2) });
    lastOf('cohorte_ticket').resolve(ok(detail()));
    await settle();
    expect(of('cohorte_ticket_more')).toHaveLength(2);
  });

  it('leaves a Changes tab that is gone, forgetting the pick', async () => {
    const { pickTab, c, state } = await opened();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    pickTab('changes');
    c.refreshChanges();
    lastOf('cohorte_ticket_more').resolve(ok({}));
    await settle();
    expect(state().tab).toMatchObject({ tab: 'ticket', picked: false });
  });

  it('keeps a picked Changes tab through a new read', async () => {
    const { pickTab, useCohorteStore, state } = await opened();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    pickTab('changes');
    useCohorteStore.setState({ snapshot: snap(2) });
    lastOf('cohorte_ticket').resolve(ok(detail()));
    await settle();
    expect(state().tab).toMatchObject({ tab: 'changes', picked: true });
  });

  it('forgets everything with another ticket', async () => {
    const { chooseTicket, c } = await opened();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    chooseTicket({ projectId: 'p1', id: 'b' });
    expect(c.useCohorteChangesStore.getState().changes).toBeNull();
  });

  it('starts no queued read once the view is gone', async () => {
    const { c, release } = await opened();
    c.refreshChanges();
    release();
    lastOf('cohorte_ticket_more').resolve(ok({ changes: changes(['a']) }));
    await settle();
    expect(of('cohorte_ticket_more')).toHaveLength(1);
  });
});
