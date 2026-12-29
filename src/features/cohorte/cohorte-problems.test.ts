import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CohorteProblem } from '../../../contract/cohorte-tickets';
import type { Account } from '../../../contract/multi-account';
import type { ProjectMeta } from '../../../contract/projects';
import { actionLabel, copyFlash, folderReader, noCohorteCard, problemCards, problemLines, type ProblemContext } from './cohorte-problems';

const project = (id: string, over: Partial<ProjectMeta> = {}) => ({ id, name: `name-${id}`, ...over }) as ProjectMeta;

const account = (id: string, label: string, over: Partial<Account> = {}): Account =>
  ({ id, label, configDir: `/x/${id}`, builtIn: false, isDefault: false, createdAt: 1, kind: 'claude-code-oauth', ...over }) as Account;

const ctx: ProblemContext = {
  projects: [project('p1'), project('p2'), project('p3', { cohorteDir: '/data/co' })],
  accounts: [account('default', 'Main', { configDir: null, builtIn: true, isDefault: true }), account('work', 'work'), account('perso', 'perso')],
};

const of = (projectId: string, problem: CohorteProblem) => ({ projectId, problem });
const one = (problem: CohorteProblem, projectId = 'p1') => problemCards([of(projectId, problem)], ctx, false)[0];

describe('a wrong Cohorte folder', () => {
  const said = {
    tone: 'neutral',
    title: 'The Cohorte folder is not the right one',
    text: "This project reads its tickets in /data/co, which is not a Claude folder or no longer exists. Choose the Claude folder that holds them in the project's settings.",
    path: '/data/co',
    actions: [{ type: 'settings', projectId: 'p3' }],
  };

  it('is a card in the one-project scope, and a named one among all projects', () => {
    expect(one({ kind: 'wrongFolder' }, 'p3')).toMatchObject({ ...said, names: [] });
    const [all] = problemCards([of('p3', { kind: 'wrongFolder' })], ctx, true);
    expect(all).toMatchObject({ ...said, names: ['name-p3'] });
  });

  it('is one line above the lanes', () => {
    expect(problemLines([of('p3', { kind: 'wrongFolder' })], ctx)[0]).toMatchObject({ ...said, names: ['name-p3'] });
  });
});

describe('problem words', () => {
  it('says Cohorte is not installed, with the command to install it', () => {
    expect(one({ kind: 'notInstalled' })).toMatchObject({
      tone: 'danger',
      title: 'Cohorte is not installed',
      text: 'Francois looked for the cohorte command on your login-shell PATH and did not find it.',
      command: 'npm i -g @plica/cohorte && cohorte install',
      actions: [{ type: 'copy', text: 'npm i -g @plica/cohorte && cohorte install' }, { type: 'lookAgain' }],
    });
    expect(one({ kind: 'notInstalled', distro: 'Ubuntu' }).title).toBe('Cohorte is not installed in Ubuntu');
  });

  it('names the newer schema', () => {
    expect(one({ kind: 'newer', schema: 'cohorte.watch-event/2' })).toMatchObject({
      tone: 'danger',
      title: 'This Cohorte is newer than Francois',
      text: 'It answers in cohorte.watch-event/2 and Francois reads /1. Francois shows nothing rather than guess.',
      actions: [{ type: 'lookAgain' }],
    });
  });

  it('says when it does not answer, stopped or cannot be read', () => {
    expect(one({ kind: 'noAnswer' })).toMatchObject({ title: 'Cohorte does not answer', text: 'Francois waited 10 seconds. It keeps trying.' });
    expect(one({ kind: 'stopped', detail: 'boom' })).toMatchObject({ title: 'Cohorte stopped', text: 'Francois keeps trying.', command: 'boom' });
    const silent = one({ kind: 'stopped' });
    expect(silent.text).toBe('It gave no reason. Francois keeps trying.');
    expect(silent.command).toBeUndefined();
    expect(one({ kind: 'unreadable' })).toMatchObject({ title: "Could not read Cohorte's answer", text: 'Francois keeps trying.' });
    for (const kind of ['noAnswer', 'stopped', 'unreadable'] as const) {
      expect(one({ kind }).actions).toEqual([{ type: 'lookAgain' }]);
    }
  });

  it('names the account that keeps the tickets and the one the project reads', () => {
    const card = one({ kind: 'otherAccount', accountId: 'perso', folder: '/x/perso' });
    expect(card.tone).toBe('neutral');
    expect(card.title).toBe('These tickets belong to another account');
    expect(card.text).toBe(
      'Cohorte keeps its tickets with the Claude account that created them. This project’s are kept by “perso”, and it reads those of “Main”.',
    );
    expect(card.actions).toEqual([
      { type: 'readWith', projectId: 'p1', folder: '/x/perso', label: 'Read them with “perso”' },
      { type: 'settings', projectId: 'p1' },
    ]);
  });

  it('reads the project’s own account, else the default one', () => {
    const own: ProblemContext = { ...ctx, projects: [project('p1', { defaults: { accountId: 'work' } })] };
    const [card] = problemCards([of('p1', { kind: 'otherAccount', accountId: 'perso' })], own, false);
    expect(card.text).toContain('reads those of “work”.');
  });

  it('names the built-in account when the default one is not a Claude account', () => {
    const other: ProblemContext = {
      projects: [project('p1')],
      accounts: [
        account('default', 'Main', { configDir: null, builtIn: true }),
        account('api', 'api', { isDefault: true, kind: 'openai-compatible' }),
      ],
    };
    const [card] = problemCards([of('p1', { kind: 'otherAccount', accountId: 'perso' })], other, false);
    expect(card.text).toContain('reads those of “Main”.');
  });

  it('names the folder when the project names one', () => {
    expect(one({ kind: 'otherAccount', accountId: 'perso', folder: '/x/perso' }, 'p3').text).toContain('reads those of the folder /data/co.');
  });

  it('offers no Read them with without a folder', () => {
    expect(one({ kind: 'otherAccount', accountId: 'perso' }).actions).toEqual([{ type: 'settings', projectId: 'p1' }]);
  });
});

describe('cards and lines', () => {
  const newer: CohorteProblem = { kind: 'newer', schema: 'cohorte.watch-event/2' };

  it('draws one card per different problem, naming its projects when all are in view', () => {
    const cards = problemCards([of('p1', newer), of('p2', newer), of('p3', { kind: 'noAnswer' })], ctx, true);
    expect(cards.map((c) => [c.title, c.names])).toEqual([
      ['This Cohorte is newer than Francois', ['name-p1', 'name-p2']],
      ['Cohorte does not answer', ['name-p3']],
    ]);
    expect(new Set(cards.map((c) => c.key)).size).toBe(2);
  });

  it('names no project when one is selected', () => {
    expect(problemCards([of('p1', newer)], ctx, false)[0].names).toEqual([]);
  });

  it('does not merge problems that differ, nor two projects of another account', () => {
    const stopped = problemCards([of('p1', { kind: 'stopped', detail: 'a' }), of('p2', { kind: 'stopped', detail: 'b' })], ctx, true);
    expect(stopped).toHaveLength(2);
    const other: CohorteProblem = { kind: 'otherAccount', accountId: 'perso', folder: '/x/perso' };
    expect(problemCards([of('p1', other), of('p2', other)], ctx, true)).toHaveLength(2);
  });

  it('draws one line per project with a problem, without Copy', () => {
    const lines = problemLines([of('p1', { kind: 'notInstalled' }), of('p2', { kind: 'notInstalled' })], ctx);
    expect(lines.map((l) => [l.names, l.title, l.actions])).toEqual([
      [['name-p1'], 'Cohorte is not installed', [{ type: 'lookAgain' }]],
      [['name-p2'], 'Cohorte is not installed', [{ type: 'lookAgain' }]],
    ]);
  });

  it('keys a line by its problem too, so a refusal does not stay under a later one', () => {
    const [first] = problemLines([of('p1', { kind: 'noAnswer' })], ctx);
    const [later] = problemLines([of('p1', { kind: 'unreadable' })], ctx);
    expect(first.key).not.toBe(later.key);
  });

  it('says that no project uses Cohorte, naming the selected one', () => {
    expect(noCohorteCard(null)).toMatchObject({
      tone: 'neutral',
      title: 'No project here uses Cohorte',
      text: 'The view fills when a project is set up for Cohorte. Set one up from a session of that project.',
      command: '/cohorte-setup',
      actions: [{ type: 'copy', text: '/cohorte-setup' }],
    });
    expect(noCohorteCard('orbit').title).toBe('orbit does not use Cohorte');
  });
});

describe('Copy', () => {
  afterEach(() => vi.useRealTimers());

  it('swaps the label while it confirms', () => {
    expect(actionLabel({ type: 'copy', text: 'x' }, false)).toBe('Copy');
    expect(actionLabel({ type: 'copy', text: 'x' }, true)).toBe('Copied');
    expect(actionLabel({ type: 'lookAgain' }, true)).toBe('Look again');
    expect(actionLabel({ type: 'settings', projectId: 'p1' }, false)).toBe('Project settings');
    expect(actionLabel({ type: 'readWith', projectId: 'p1', folder: '/f', label: 'Read them with “a”' }, false)).toBe('Read them with “a”');
  });

  it('confirms once the text is written, then stops after 1200 ms, counted from the last copy', async () => {
    vi.useFakeTimers();
    const write = vi.fn(async () => {});
    const show = vi.fn();
    const flash = copyFlash(write, show);
    await flash.copy('card', 'text');
    expect(write).toHaveBeenCalledWith('text');
    expect(show.mock.calls).toEqual([['card']]);
    vi.advanceTimersByTime(1000);
    await flash.copy('card', 'text');
    vi.advanceTimersByTime(1199);
    expect(show).toHaveBeenLastCalledWith('card');
    vi.advanceTimersByTime(1);
    expect(show).toHaveBeenLastCalledWith(null);
    expect(show).toHaveBeenCalledTimes(3);
  });

  it('confirms nothing when the clipboard refuses or is absent', async () => {
    const show = vi.fn();
    await copyFlash(async () => Promise.reject(new Error('denied')), show).copy('card', 'text');
    await copyFlash(() => undefined, show).copy('card', 'text');
    expect(show).not.toHaveBeenCalled();
  });

  it('drops its timer when disposed', async () => {
    vi.useFakeTimers();
    const show = vi.fn();
    const flash = copyFlash(async () => {}, show);
    await flash.copy('card', 'text');
    flash.dispose();
    vi.advanceTimersByTime(5000);
    expect(show).toHaveBeenCalledTimes(1);
  });
});

describe('Read them with', () => {
  const meta = project('p1', { cohorteDir: '/x/perso' });

  it('sends the update once while it is in flight', async () => {
    let release: (v: { ok: true; data: ProjectMeta }) => void = () => {};
    const send = vi.fn(() => new Promise<{ ok: true; data: ProjectMeta }>((r) => (release = r)));
    const read = folderReader(send);
    const first = read('p1', '/x/perso');
    expect(await read('p1', '/x/perso')).toBeNull();
    release({ ok: true, data: meta });
    expect(await first).toEqual({ ok: true, data: meta });
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith({ projectId: 'p1', cohorteDir: '/x/perso' });
  });

  it('hands back a refusal and can be tried again', async () => {
    const refusal = { ok: false as const, error: { code: 'INVALID_INPUT' as const, message: 'Not a folder.' } };
    const send = vi.fn(async () => refusal);
    const read = folderReader(send);
    expect(await read('p1', '/nope')).toEqual(refusal);
    expect(await read('p1', '/nope')).toEqual(refusal);
    expect(send).toHaveBeenCalledTimes(2);
  });

  it('turns a thrown send into a refusal', async () => {
    const read = folderReader(async () => {
      throw new Error('gone');
    });
    expect(await read('p1', '/x')).toEqual({ ok: false, error: { code: 'INTERNAL', message: 'Error: gone' } });
  });
});
