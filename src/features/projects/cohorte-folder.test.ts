import { describe, expect, it, vi } from 'vitest';
import type { CohorteFoldersResponse, CohorteProjectState } from '../../../contract/cohorte-tickets';
import type { Account } from '../../../contract/multi-account';
import {
  cohorteDirChange,
  cohorteDirWriter,
  cohorteFolderMessage,
  cohorteFolderPlaceholder,
  folderAsker,
  mayAskFolders,
  offerWords,
  SAVED_WRONG_FOLDER,
  type FolderOffers,
} from './cohorte-folder';

const state = (over: Partial<CohorteProjectState> = {}): CohorteProjectState => ({ projectId: 'p1', read: 'ready', revision: 1, source: 1, ...over });
const wrong = state({ read: 'unavailable', revision: 0, source: 0, problem: { kind: 'wrongFolder' } });

describe('mayAskFolders', () => {
  it('asks only with General on screen, for a project the snapshot holds and has read', () => {
    expect(mayAskFolders(true, state())).toBe(true);
    expect(mayAskFolders(true, wrong)).toBe(true);
    expect(mayAskFolders(false, state())).toBe(false);
    expect(mayAskFolders(true, undefined)).toBe(false);
    expect(mayAskFolders(true, state({ read: 'loading' }))).toBe(false);
  });
});

describe('folderAsker', () => {
  const found = (path: string): CohorteFoldersResponse => ({ ok: true, data: { folders: [{ path, tickets: 2 }] } });
  const harness = () => {
    const answers: ((r: CohorteFoldersResponse) => void)[] = [];
    const ask = vi.fn(() => new Promise<CohorteFoldersResponse>((resolve) => answers.push(resolve)));
    const shown: FolderOffers[] = [];
    const asker = folderAsker(ask, (o) => shown.push(o));
    return { ask, answers, asker, last: () => shown[shown.length - 1] };
  };
  const tick = () => new Promise((r) => setTimeout(r, 0));
  const p1 = { projectId: 'p1', cohorteDir: undefined, askable: true };

  it('asks once per project shown', async () => {
    const { ask, answers, asker, last } = harness();
    asker.update(p1);
    expect(last()).toMatchObject({ looking: true, folders: [] });
    answers[0](found('/a'));
    await tick();
    asker.update({ ...p1, askable: false }); // another tab
    asker.update(p1);
    expect(ask).toHaveBeenCalledTimes(1);
    expect(ask).toHaveBeenCalledWith('p1');
    expect(last()).toMatchObject({ looking: false, folders: [{ path: '/a', tickets: 2 }] });
  });

  it('waits while the project is not read yet', () => {
    const { ask, asker } = harness();
    asker.update({ ...p1, askable: false });
    expect(ask).not.toHaveBeenCalled();
    asker.update(p1);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it('asks again when the folder changes, and drops the offers of the old one', async () => {
    const { ask, answers, asker, last } = harness();
    asker.update(p1);
    answers[0](found('/a'));
    await tick();
    asker.update({ ...p1, cohorteDir: '/a' });
    expect(ask).toHaveBeenCalledTimes(2);
    expect(last().folders).toEqual([]);
  });

  it('drops a late answer for another project', async () => {
    const { answers, asker, last } = harness();
    asker.update(p1);
    asker.update({ projectId: 'p2', cohorteDir: undefined, askable: false });
    answers[0](found('/a'));
    await tick();
    expect(last()).toMatchObject({ looking: false, folders: [] });
  });

  it('shows nothing for a failed lookup', async () => {
    const shown: FolderOffers[] = [];
    folderAsker(
      () => Promise.reject(new Error('bridge')),
      (o) => shown.push(o),
    ).update(p1);
    await tick();
    expect(shown[shown.length - 1]).toMatchObject({ looking: false, folders: [] });
    folderAsker(
      async () => ({ ok: false, error: { code: 'INTERNAL', message: 'no' } }),
      (o) => shown.push(o),
    ).update(p1);
    await tick();
    expect(shown[shown.length - 1]).toMatchObject({ looking: false, folders: [] });
  });
});

describe('offerWords', () => {
  const words = (tickets: number) => offerWords({ path: '/home/u/.claude-perso', tickets }, '/home/u');

  it('gives no figure for 0, and counts one or several', () => {
    expect(words(0)).toEqual({ lead: "Found this project's tickets in", path: '~/.claude-perso', count: null });
    expect(words(1).count).toBe('· 1 ticket');
    expect(words(12).count).toBe('· 12 tickets');
  });
});

describe('cohorteFolderMessage', () => {
  it('shows the refusal of the write first', () => {
    expect(cohorteFolderMessage('This folder does not exist.', '/x', wrong)).toBe('This folder does not exist.');
  });

  it('says a folder saved earlier is wrong, without the field being touched', () => {
    expect(cohorteFolderMessage(null, '/x', wrong)).toBe(SAVED_WRONG_FOLDER);
  });

  it('says nothing once corrected or cleared', () => {
    expect(cohorteFolderMessage(null, '/y', state())).toBeNull();
    expect(cohorteFolderMessage(null, undefined, wrong)).toBeNull();
    expect(cohorteFolderMessage(null, '/y', undefined)).toBeNull();
  });
});

const account = (id: string, over: Partial<Account> = {}): Account =>
  ({ id, label: id, kind: 'claude-code-oauth', configDir: `/home/u/.cfg/${id}`, builtIn: false, isDefault: false, ...over }) as Account;

const builtIn = account('default', { configDir: null, builtIn: true });

describe('cohorteFolderPlaceholder', () => {
  it('is the folder of the project’s account', () => {
    const accounts = [builtIn, account('work')];
    expect(cohorteFolderPlaceholder('work', accounts, '/home/u')).toBe('~/.cfg/work');
  });

  it('falls back to the app’s default account, then to the built-in folder', () => {
    const accounts = [builtIn, account('perso', { isDefault: true })];
    expect(cohorteFolderPlaceholder(undefined, accounts, '/home/u')).toBe('~/.cfg/perso');
    expect(cohorteFolderPlaceholder(undefined, [{ ...builtIn, isDefault: true }], '/home/u')).toBe('~/.claude');
    expect(cohorteFolderPlaceholder(undefined, [], '')).toBe('~/.claude');
  });

  it('skips a project account that is not a Claude one', () => {
    const accounts = [account('endpoint', { kind: 'openai-compatible' }), account('perso', { isDefault: true })];
    expect(cohorteFolderPlaceholder('endpoint', accounts, '/home/u')).toBe('~/.cfg/perso');
  });
});

describe('cohorteDirWriter', () => {
  // A core that answers only when told to.
  const deferredSend = () => {
    const sent: (string | null)[] = [];
    const answers: ((v: string) => void)[] = [];
    const send = (_id: string, dir: string | null) => {
      sent.push(dir);
      return new Promise<string>((resolve) => answers.push(resolve));
    };
    return { sent, answers, send };
  };
  const tick = () => new Promise((r) => setTimeout(r, 0));

  it('lets Clear supersede a save that has not returned yet', async () => {
    const { sent, answers, send } = deferredSend();
    const write = cohorteDirWriter(send);
    const blur = write('p', '/typed', undefined);
    const clear = write('p', '', undefined);
    await tick();
    expect(sent).toEqual(['/typed']); // one write at a time, in order
    answers[0]('first');
    await tick();
    expect(sent).toEqual(['/typed', null]);
    answers[1]('second');
    expect(await blur).toBeUndefined(); // superseded: the form ignores it
    expect(await clear).toEqual({ result: 'second' });
  });

  it('writes nothing when nothing changed', () => {
    const { sent, send } = deferredSend();
    expect(cohorteDirWriter(send)('p', '/x', '/x')).toBeNull();
    expect(sent).toEqual([]);
  });

  it('compares with the saved value again once a write has returned', async () => {
    const { answers, send } = deferredSend();
    const write = cohorteDirWriter(send);
    const first = write('p', '/x', undefined);
    await tick();
    answers[0]('ok');
    await first;
    expect(write('p', '', undefined)).toBeNull();
  });

  it('keeps each project to itself', async () => {
    const { answers, send } = deferredSend();
    const write = cohorteDirWriter(send);
    const a = write('a', '/a', undefined);
    write('b', '/b', undefined);
    await tick();
    answers[0]('ra');
    expect(await a).toEqual({ result: 'ra' });
  });
});

describe('cohorteDirChange', () => {
  it('sets a typed path, trimmed', () => {
    expect(cohorteDirChange('  /x/y ', undefined)).toBe('/x/y');
  });

  it('clears with null when the field is emptied', () => {
    expect(cohorteDirChange('   ', '/x/y')).toBeNull();
  });

  it('writes nothing when nothing changed', () => {
    expect(cohorteDirChange('/x/y', '/x/y')).toBeUndefined();
    expect(cohorteDirChange('', undefined)).toBeUndefined();
  });
});
