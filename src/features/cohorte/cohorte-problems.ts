// Why the Cohorte view is empty or stuck: the words and buttons of each problem (FR-8, spec §8),
// merged into cards or drawn one line per project. Pure; every Cohorte string stays plain text.

import type { CohorteProblem } from '../../../contract/cohorte-tickets';
import type { AccountId, ProjectId, Result } from '../../../contract/common';
import type { Account } from '../../../contract/multi-account';
import type { ProjectMeta, ProjectUpdateRequest } from '../../../contract/projects';
import { TRACKER_NAMES, type SyncFailure } from '../../lib/cohorte-sync';
import { accountSupportsClaudeTools } from '../../lib/runtimeCapability';
import type { CohorteProjectProblem } from './cohorte-list';

export type ProblemAction =
  | { type: 'copy'; text: string }
  | { type: 'lookAgain' }
  /** `null`: every project, as the refused request asked. */
  | { type: 'sync'; projectId: ProjectId | null }
  | { type: 'readWith'; projectId: ProjectId; folder: string; label: string }
  | { type: 'settings'; projectId: ProjectId };

export interface ProblemWords {
  tone: 'neutral' | 'danger';
  title: string;
  text: string;
  /** Set in the code face: a command to run, or Cohorte's last error lines. */
  command?: string;
  /** A path inside `text`: set in the code face, truncated, whole in its tooltip. */
  path?: string;
  actions: ProblemAction[];
}

export interface ProblemCard extends ProblemWords {
  key: string;
  /** The projects it is about; empty when one project is selected. */
  names: string[];
  /** A line's reason under its title, line breaks kept. */
  reason?: string;
}

export interface ProblemContext {
  projects: ProjectMeta[];
  accounts: Account[];
}

const INSTALL = 'npm i -g @plica/cohorte && cohorte install';
const SETUP = '/cohorte-setup';
const LOOK_AGAIN: ProblemAction = { type: 'lookAgain' };

const danger = (title: string, text: string, over: Partial<ProblemWords> = {}): ProblemWords => ({
  tone: 'danger',
  title,
  text,
  actions: [LOOK_AGAIN],
  ...over,
});

/** The Claude account the project reads with: its own, else the app's default. */
function readingAccount(project: ProjectMeta | undefined, accounts: Account[]): Account | undefined {
  const claude = (a: Account | undefined) => (accountSupportsClaudeTools(a) ? a : undefined);
  return claude(accounts.find((a) => a.id === project?.defaults?.accountId)) ?? claude(accounts.find((a) => a.isDefault));
}

const labelOf = (id: AccountId | undefined, accounts: Account[]) => accounts.find((a) => a.id === id)?.label ?? id ?? 'default';

function otherAccount(projectId: ProjectId, problem: Extract<CohorteProblem, { kind: 'otherAccount' }>, ctx: ProblemContext): ProblemWords {
  const project = ctx.projects.find((p) => p.id === projectId);
  const keeper = labelOf(problem.accountId, ctx.accounts);
  const reads = project?.cohorteDir ? `the folder ${project.cohorteDir}` : `“${labelOf(readingAccount(project, ctx.accounts)?.id ?? 'default', ctx.accounts)}”`;
  const actions: ProblemAction[] = [{ type: 'settings', projectId }];
  if (problem.folder !== undefined) {
    actions.unshift({ type: 'readWith', projectId, folder: problem.folder, label: `Read them with “${keeper}”` });
  }
  return {
    tone: 'neutral',
    title: 'These tickets belong to another account',
    text: `Cohorte keeps its tickets with the Claude account that created them. This project’s are kept by “${keeper}”, and it reads those of ${reads}.`,
    actions,
  };
}

function wrongFolder(projectId: ProjectId, ctx: ProblemContext): ProblemWords {
  const path = ctx.projects.find((p) => p.id === projectId)?.cohorteDir;
  return {
    tone: 'neutral',
    title: 'The Cohorte folder is not the right one',
    text: `This project reads its tickets in ${path ?? 'a folder'}, which is not a Claude folder or no longer exists. Choose the Claude folder that holds them in the project's settings.`,
    path,
    actions: [{ type: 'settings', projectId }],
  };
}

function words(projectId: ProjectId, problem: CohorteProblem, ctx: ProblemContext): ProblemWords {
  switch (problem.kind) {
    case 'notInstalled':
      return danger(
        problem.distro ? `Cohorte is not installed in ${problem.distro}` : 'Cohorte is not installed',
        'Francois looked for the cohorte command on your login-shell PATH and did not find it.',
        { command: INSTALL, actions: [{ type: 'copy', text: INSTALL }, LOOK_AGAIN] },
      );
    case 'newer':
      return danger(
        'This Cohorte is newer than Francois',
        `It answers in ${problem.schema} and Francois reads /1. Francois shows nothing rather than guess.`,
      );
    case 'otherAccount':
      return otherAccount(projectId, problem, ctx);
    case 'noAnswer':
      return danger('Cohorte does not answer', 'Francois waited 10 seconds. It keeps trying.');
    case 'stopped':
      return problem.detail
        ? danger('Cohorte stopped', 'Francois keeps trying.', { command: problem.detail })
        : danger('Cohorte stopped', 'It gave no reason. Francois keeps trying.');
    case 'unreadable':
      return danger("Could not read Cohorte's answer", 'Francois keeps trying.');
    case 'wrongFolder':
      return wrongFolder(projectId, ctx);
  }
}

const nameOf = (id: ProjectId, ctx: ProblemContext) => ctx.projects.find((p) => p.id === id)?.name ?? id;

/** One card per different problem (FR-8). Another account's card names its own project, so it never merges. */
export function problemCards(problems: CohorteProjectProblem[], ctx: ProblemContext, allProjects: boolean): ProblemCard[] {
  const cards = new Map<string, ProblemCard>();
  for (const { projectId, problem } of problems) {
    const said = words(projectId, problem, ctx);
    const key = JSON.stringify(said);
    const card = cards.get(key) ?? { ...said, key, names: [] };
    if (allProjects) card.names.push(nameOf(projectId, ctx));
    cards.set(key, card);
  }
  return [...cards.values()];
}

/** One line per project above the lanes: the card's words and buttons, without *Copy*. */
export function problemLines(problems: CohorteProjectProblem[], ctx: ProblemContext): ProblemCard[] {
  return problems.map(({ projectId, problem }) => {
    const said = words(projectId, problem, ctx);
    return { ...said, key: `${projectId}/${said.title}`, names: [nameOf(projectId, ctx)], actions: said.actions.filter((a) => a.type !== 'copy') };
  });
}

/** One line per project whose sync failed, and one without a name for a request that did (FR-9). */
export function syncLines(failures: SyncFailure[], refused: { projectId: ProjectId | null; message: string } | null): ProblemCard[] {
  const line = (key: string, projectId: ProjectId | null, tracker: string, names: string[], reason: string): ProblemCard => ({
    key,
    names,
    tone: 'danger',
    title: `Not synced with ${tracker}`,
    text: '',
    reason,
    actions: [{ type: 'sync', projectId }],
  });
  const lines = failures.map((f) => line(`sync/${f.projectId}`, f.projectId, f.tracker, [f.name], f.reason));
  if (refused) lines.push(line('sync', refused.projectId, TRACKER_NAMES.jira, [], refused.message));
  return lines;
}

export function noCohorteCard(projectName: string | null): ProblemCard {
  return {
    key: 'noCohorte',
    names: [],
    tone: 'neutral',
    title: projectName === null ? 'No project here uses Cohorte' : `${projectName} does not use Cohorte`,
    text: 'The view fills when a project is set up for Cohorte. Set one up from a session of that project.',
    command: SETUP,
    actions: [{ type: 'copy', text: SETUP }],
  };
}

export function actionLabel(action: ProblemAction, copied: boolean): string {
  switch (action.type) {
    case 'copy':
      return copied ? 'Copied' : 'Copy';
    case 'lookAgain':
      return 'Look again';
    case 'sync':
      return 'Try again';
    case 'settings':
      return 'Project settings';
    case 'readWith':
      return action.label;
  }
}

/** As long as UpdateModal's own confirmation. */
const COPIED_MS = 1200;

/**
 * *Copy* confirms itself: `show` gets the card's key once the text is written, then `null`.
 * A refused or absent clipboard shows nothing — the command stays on screen to copy by hand.
 */
export function copyFlash(write: (text: string) => Promise<void> | undefined, show: (key: string | null) => void) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    async copy(key: string, text: string): Promise<void> {
      try {
        const written = write(text);
        if (written === undefined) return;
        await written;
      } catch {
        return;
      }
      clearTimeout(timer);
      show(key);
      timer = setTimeout(() => show(null), COPIED_MS);
    },
    dispose: () => clearTimeout(timer),
  };
}

/**
 * *Read them with* (FR-10): one `project_update` per project at a time. `null`: already being sent.
 */
export function folderReader(send: (req: ProjectUpdateRequest) => Promise<Result<ProjectMeta>>) {
  const sending = new Set<ProjectId>();
  return async (projectId: ProjectId, cohorteDir: string): Promise<Result<ProjectMeta> | null> => {
    if (sending.has(projectId)) return null;
    sending.add(projectId);
    try {
      return await send({ projectId, cohorteDir });
    } catch (e) {
      return { ok: false, error: { code: 'INTERNAL', message: String(e) } };
    } finally {
      sending.delete(projectId);
    }
  };
}
