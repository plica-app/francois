// Pure helpers for the project's *Claude folder for Cohorte tickets* field.

import type { CohorteFolder, CohorteFoldersResponse, CohorteProjectState } from '../../../contract/cohorte-tickets';
import type { AccountId, ProjectId } from '../../../contract/common';
import type { Account } from '../../../contract/multi-account';
import { accountSupportsClaudeTools } from '../../lib/runtimeCapability';
import { abbreviateRoot } from './projects';

const BUILT_IN_FOLDER = '~/.claude';

/** Spec §8: under the field, for a folder saved earlier that the core no longer reads. */
export const SAVED_WRONG_FOLDER =
  'Cohorte keeps no tickets in this folder: it is not a Claude folder, or it is gone. Choose another one, or clear the field.';

/** FR-6: the write's refusal, else what is wrong with the saved folder. */
export function cohorteFolderMessage(refusal: string | null, saved: string | undefined, state: CohorteProjectState | undefined): string | null {
  if (refusal !== null) return refusal;
  return saved !== undefined && state?.problem?.kind === 'wrongFolder' ? SAVED_WRONG_FOLDER : null;
}

/** An offer's line, in three parts so that only the path truncates. No figure for 0 tickets. */
export function offerWords({ path, tickets }: CohorteFolder, home: string) {
  return {
    lead: "Found this project's tickets in",
    path: abbreviateRoot(path, home),
    count: tickets === 0 ? null : `· ${tickets} ticket${tickets === 1 ? '' : 's'}`,
  };
}

/** FR-5: *General* is on screen, the project is in the snapshot and has been read. */
export function mayAskFolders(tabOnScreen: boolean, state: CohorteProjectState | undefined): boolean {
  return tabOnScreen && state !== undefined && state.read !== 'loading';
}

export interface FolderOffers {
  /** The project and saved folder these are about. */
  key: string;
  looking: boolean;
  folders: CohorteFolder[];
}

export const folderOffersKey = (projectId: ProjectId | null, cohorteDir: string | undefined): string =>
  JSON.stringify([projectId, cohorteDir ?? '']);

/**
 * FR-5: asks once per project shown and per saved folder. An answer that arrives after either
 * changed is dropped; a lookup that fails offers nothing.
 */
export function folderAsker(ask: (projectId: ProjectId) => Promise<CohorteFoldersResponse>, show: (offers: FolderOffers) => void) {
  let current: string | null = null;
  let asked = false;
  let turn = 0;
  return {
    update({ projectId, cohorteDir, askable }: { projectId: ProjectId | null; cohorteDir: string | undefined; askable: boolean }): void {
      const key = folderOffersKey(projectId, cohorteDir);
      if (key !== current) {
        current = key;
        asked = false;
        turn += 1;
        show({ key, looking: false, folders: [] });
      }
      if (asked || !askable || projectId === null) return;
      asked = true;
      const mine = turn;
      const done = (folders: CohorteFolder[]) => {
        if (mine === turn) show({ key, looking: false, folders });
      };
      show({ key, looking: true, folders: [] });
      ask(projectId).then(
        (res) => done(res.ok ? res.data.folders : []),
        () => done([]),
      );
    },
  };
}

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
