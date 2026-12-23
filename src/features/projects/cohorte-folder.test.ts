import { describe, expect, it } from 'vitest';
import type { Account } from '../../../contract/multi-account';
import { cohorteDirChange, cohorteDirWriter, cohorteFolderPlaceholder } from './cohorte-folder';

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
