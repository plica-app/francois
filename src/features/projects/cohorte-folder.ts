// Pure helpers for the project's *Cohorte folder* field.

import type { AccountId } from '../../../contract/common';
import type { Account } from '../../../contract/multi-account';
import { accountSupportsClaudeTools } from '../../lib/runtimeCapability';
import { abbreviateRoot } from './projects';

const BUILT_IN_FOLDER = '~/.claude';

/** The folder an empty field stands for (FR-2): the project's account, else the app's default. */
export function cohorteFolderPlaceholder(accountId: AccountId | undefined, accounts: Account[], home: string): string {
  const claude = (a: Account | undefined) => (accountSupportsClaudeTools(a) ? a : undefined);
  const account = claude(accounts.find((a) => a.id === accountId)) ?? claude(accounts.find((a) => a.isDefault));
  return account?.configDir ? abbreviateRoot(account.configDir, home) : BUILT_IN_FOLDER;
}

/** What to send for `cohorteDir`: a path sets, `null` clears, `undefined` means nothing to write. */
export function cohorteDirChange(draft: string, saved: string | undefined): string | null | undefined {
  const next = draft.trim();
  if (next === (saved ?? '')) return undefined;
  return next === '' ? null : next;
}

/**
 * Writes of `cohorteDir`, one at a time per hook, the newest one winning. While a write is in
 * flight the next draft is compared with what was last sent, not with the saved value, so that
 * *Clear* undoes a blur save that has not returned yet. `null` means nothing to write; a
 * superseded write resolves to `undefined`.
 */
export function cohorteDirWriter<R>(send: (projectId: string, cohorteDir: string | null) => Promise<R>) {
  const latest = new Map<string, { cohorteDir: string | null }>();
  let tail: Promise<unknown> = Promise.resolve();
  return (projectId: string, draft: string, saved: string | undefined): Promise<{ result: R } | undefined> | null => {
    const pending = latest.get(projectId);
    const cohorteDir = cohorteDirChange(draft, pending ? (pending.cohorteDir ?? undefined) : saved);
    if (cohorteDir === undefined) return null;
    const mine = { cohorteDir };
    latest.set(projectId, mine);
    const sent = tail.then(() => send(projectId, cohorteDir));
    tail = sent.catch(() => undefined);
    return sent.then((result) => {
      if (latest.get(projectId) !== mine) return undefined;
      latest.delete(projectId);
      return { result };
    });
  };
}
