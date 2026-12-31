// The chosen Cohorte epic, its last read and what was asked of it. A store of its own beside
// cohorteStore, which holds the snapshot and the other choices (a ticket, a conversation, the new
// ticket form): choosing one leaves the others.

import { create } from 'zustand';
import type { CohorteEpicAction, CohorteEpicDetail, CohorteEpicRequest } from '../../contract/cohorte-tickets';
import { cohorteEpic, cohorteEpicAct } from './cohorte-api';
import { leaveChoice, ticketKey as epicKey, useCohorteStore } from './cohorteStore';

export { epicKey };

export interface CohorteEpicFailure {
  code: string;
  message: string;
}

export type CohorteEpicConfirmation = 'start' | 'stop';

export type CohorteEpicTab = 'tickets' | 'goal';

const NOT_CONFIRMED = 'Cohorte did not confirm. The epic shows what it reports.';

interface CohorteEpicState {
  chosen: CohorteEpicRequest | null;
  /** The last read of `chosen`; `null` until it lands. A failed refresh keeps it. */
  detail: CohorteEpicDetail | null;
  /** The last read of `chosen` failed. */
  failed: boolean;
  /** The actions in flight, by `epicKey`. */
  acting: Record<string, CohorteEpicAction>;
  /** The last failure of each epic, by `epicKey`. */
  failures: Record<string, CohorteEpicFailure>;
  /** *Start the run* or *Stop* was clicked once on the chosen epic (FR-7). */
  confirming: CohorteEpicConfirmation | null;
  /** *Back to tickets*: a narrow screen shows the list again, the choice is kept. */
  atList: boolean;
  /** The tab of the chosen epic's page. Another epic opens on *Tickets*. */
  tab: CohorteEpicTab;
  /** The folded lines of the Backlog, by `cohorte-backlog`'s keys. Kept while the app runs, not on disk. */
  folded: Record<string, true>;
}

export const useCohorteEpicStore = create<CohorteEpicState>(() => ({
  chosen: null,
  detail: null,
  failed: false,
  acting: {},
  failures: {},
  confirming: null,
  atList: false,
  tab: 'tickets',
  folded: {},
}));

const without = <T>(record: Record<string, T>, key: string): Record<string, T> => {
  const rest = { ...record };
  delete rest[key];
  return rest;
};

const sameEpic = (a: CohorteEpicRequest | null, b: CohorteEpicRequest) => a?.projectId === b.projectId && a.id === b.id;

// ---------- reading it (FR-8) ----------

/** How many views of the chosen epic are on screen. No read while it is zero. */
let watchers = 0;
let reading = false;
/** The project's revision when the last read of the choice started; `null`: none yet. */
let readAt: number | null = null;
/** Waiting for the next read that starts from now on. */
let afterRead: (() => void)[] = [];

const release = (waiting: (() => void)[]) => waiting.forEach((done) => done());

function giveUp(): void {
  const waiting = afterRead;
  afterRead = [];
  release(waiting);
}

/** The chosen epic, when it is on screen and listed. */
function readable(): { epic: CohorteEpicRequest; revision: number } | null {
  const { chosen } = useCohorteEpicStore.getState();
  if (watchers === 0 || chosen === null) return null;
  const { snapshot } = useCohorteStore.getState();
  const project = snapshot?.projects.find((p) => p.projectId === chosen.projectId);
  if (!project || !snapshot?.epics.some((e) => sameEpic(chosen, e))) return null;
  return { epic: chosen, revision: project.revision };
}

function sync(): void {
  if (reading) return;
  const target = readable();
  if (target === null) return giveUp();
  if (target.revision === readAt) return;
  readAt = target.revision;
  reading = true;
  const waiting = afterRead;
  afterRead = [];
  void read(target.epic, waiting);
}

async function read(epic: CohorteEpicRequest, waiting: (() => void)[]): Promise<void> {
  let detail: CohorteEpicDetail | null = null;
  try {
    const r = await cohorteEpic(epic);
    if (r.ok) detail = r.data;
  } catch {
    // Reported like any failed read.
  }
  reading = false;
  const { chosen, confirming } = useCohorteEpicStore.getState();
  if (sameEpic(chosen, epic)) {
    useCohorteEpicStore.setState(detail === null ? { failed: true } : { detail, failed: false });
    if (detail !== null && confirming !== null && !detail.actions.includes(confirming)) {
      useCohorteEpicStore.setState({ confirming: null });
    }
  }
  release(waiting);
  sync();
}

/** Resolves once the epic has been read again, or at once if it will not be now. */
function readAgain(epic: CohorteEpicRequest): Promise<void> {
  if (!sameEpic(useCohorteEpicStore.getState().chosen, epic)) return Promise.resolve();
  readAt = null;
  if (readable() === null) return Promise.resolve();
  return new Promise((done) => {
    afterRead.push(done);
    sync();
  });
}

/** Held by the view of the chosen epic while it is on screen. Returns the release. */
export function watchEpic(): () => void {
  watchers += 1;
  sync();
  return () => {
    watchers -= 1;
    if (watchers > 0) return;
    useCohorteEpicStore.setState({ confirming: null });
    giveUp();
  };
}

export function retryEpic(): void {
  readAt = null;
  useCohorteEpicStore.setState({ failed: false });
  sync();
}

// ---------- choosing it ----------

/** The choice goes, with the failure shown on it. */
function dropChoice(next: CohorteEpicRequest | null): void {
  const { chosen, failures } = useCohorteEpicStore.getState();
  readAt = null;
  useCohorteEpicStore.setState({
    chosen: next,
    detail: null,
    failed: false,
    confirming: null,
    atList: false,
    tab: 'tickets',
    failures: chosen ? without(failures, epicKey(chosen)) : failures,
  });
  giveUp();
}

export function chooseEpic({ projectId, id }: CohorteEpicRequest): void {
  leaveChoice();
  if (sameEpic(useCohorteEpicStore.getState().chosen, { projectId, id })) {
    useCohorteEpicStore.setState({ atList: false });
    return;
  }
  dropChoice({ projectId, id });
  sync();
}

export const backFromEpic = (): void => useCohorteEpicStore.setState({ atList: true, confirming: null });

export const pickEpicTab = (tab: CohorteEpicTab): void => useCohorteEpicStore.setState({ tab });

/** Folding chooses nothing and closes nothing. */
export function toggleFold(key: string): void {
  const { folded } = useCohorteEpicStore.getState();
  useCohorteEpicStore.setState({ folded: folded[key] ? without(folded, key) : { ...folded, [key]: true } });
}

useCohorteStore.subscribe((s, prev) => {
  const took = (s.chosen !== prev.chosen && s.chosen !== null) || (s.talk !== prev.talk && s.talk !== null);
  if (took && useCohorteEpicStore.getState().chosen !== null) dropChoice(null);
  // `closeNewTicket` is the one way the form closes onto the list: the epic underneath goes there too.
  if (prev.composing && !s.composing && s.atList && useCohorteEpicStore.getState().chosen !== null) {
    useCohorteEpicStore.setState({ atList: true });
  }
  if (s.snapshot !== prev.snapshot) sync();
});

// ---------- acting on it (FR-7, FR-8) ----------

/** The first click of *Start the run* or *Stop*: it asks, and sends nothing. */
export function askConfirm(action: CohorteEpicConfirmation): void {
  const { detail, acting } = useCohorteEpicStore.getState();
  if (!detail?.actions.includes(action) || acting[epicKey(detail)]) return;
  useCohorteEpicStore.setState({ confirming: action });
}

export const cancelConfirm = (): void => useCohorteEpicStore.setState({ confirming: null });

/**
 * One action at a time per epic. *Start* and *Stop* go out only from their open confirmation. Only
 * the button changes until Cohorte has answered and the epic was read again.
 */
export async function actOnEpic(epic: CohorteEpicRequest, action: CohorteEpicAction): Promise<void> {
  const { projectId, id } = epic;
  const key = epicKey(epic);
  const { acting, confirming, chosen } = useCohorteEpicStore.getState();
  if (acting[key]) return;
  if ((action === 'start' || action === 'stop') && !(confirming === action && sameEpic(chosen, epic))) return;
  useCohorteEpicStore.setState((s) => ({ acting: { ...s.acting, [key]: action }, failures: without(s.failures, key), confirming: null }));
  let failure: CohorteEpicFailure | null = null;
  try {
    const r = await cohorteEpicAct({ projectId, id, action });
    if (!r.ok) failure = { code: r.error.code, message: r.error.message };
  } catch {
    failure = { code: 'INTERNAL', message: NOT_CONFIRMED };
  }
  await readAgain({ projectId, id });
  useCohorteEpicStore.setState((s) => ({
    acting: without(s.acting, key),
    failures: failure ? { ...s.failures, [key]: failure } : s.failures,
  }));
}
