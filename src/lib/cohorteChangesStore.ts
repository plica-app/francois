// What the detailed read (`ticket show --detail`) says of the chosen ticket: the last list of changes,
// the chosen file and the diffs read, and what there is to decide. In memory only. cohorteStore says
// when a ticket was read or left; nothing is read on a timer, nor for a tab or a page that is not on
// screen. One list read and one diff read run at a time, the last request winning. The one timer is
// the bound on how long a first read is waited for (decide-tab spec FR-4).

import { create } from 'zustand';
import type { CohorteChanges, CohorteFileDiff, CohorteTicketDetail, CohorteTicketMore, CohorteTicketRequest } from '../../contract/cohorte-tickets';
import { cohorteFileDiff, cohorteTicketMore } from './cohorte-api';
import { isTaken, listedFiles, own } from './cohorte-changes';
import { DECIDE_WAIT_MS, waitsForDecision, type DecideRead } from './cohorte-tabs';

interface CohorteChangesState {
  ticket: CohorteTicketRequest | null;
  /** The last list read; `null`: none published, or none read yet. A failed read keeps it. */
  changes: CohorteChanges | null;
  /** A read of the list has ended. */
  answered: boolean;
  /** The last read of the list failed. */
  failed: boolean;
  /** Goes up with each list applied: a diff read before it is not kept. */
  list: number;
  chosen: string | null;
  diffs: Record<string, CohorteFileDiff>;
  /** The paths read since the last list; the others are read again when shown. */
  fresh: Record<string, true>;
  diffFailed: Record<string, true>;
  /** `decide`, `red` and `activity` of the last read; `null`: none read yet. A failed read keeps them. */
  more: DecideRead;
  /** A read of the list is running or queued. */
  reading: boolean;
  /** The page waits for the first read (FR-4); `null`: not asked for this ticket yet. */
  held: boolean | null;
}

const EMPTY: CohorteChangesState = {
  ticket: null,
  changes: null,
  answered: false,
  failed: false,
  list: 0,
  chosen: null,
  diffs: {},
  fresh: {},
  diffFailed: {},
  more: null,
  reading: false,
  held: null,
};

export const useCohorteChangesStore = create<CohorteChangesState>(() => EMPTY);

const get = useCohorteChangesStore.getState;
const set = useCohorteChangesStore.setState;

/** *Changes* is a tab: files or an error to show, or a list that could not be read (FR-1, FR-3). */
export const hasChangesTab = ({ changes, failed }: CohorteChangesState): boolean =>
  failed || (changes !== null && (changes.files > 0 || changes.error !== undefined));

/** Goes up when the ticket is left: an answer of before is dropped. */
let generation = 0;
let listRunning: number | null = null;
let listWanted = false;
let diffRunning = false;
/** The file the tab shows; `null`: no tab on screen. */
let target: string | null = null;
let holdTimer: ReturnType<typeof setTimeout> | null = null;

function release(): void {
  if (holdTimer !== null) clearTimeout(holdTimer);
  holdTimer = null;
}

async function pumpList(): Promise<void> {
  const { ticket } = get();
  if (listRunning !== null || !listWanted || ticket === null) return;
  listWanted = false;
  listRunning = generation;
  let answer: CohorteTicketMore | null = null;
  try {
    const r = await cohorteTicketMore(ticket);
    if (r.ok) answer = r.data;
  } catch {
    // Reported like any failed read.
  }
  const mine = listRunning === generation;
  listRunning = null;
  if (mine) {
    release();
    if (answer === null) set({ answered: true, failed: true, reading: listWanted, held: false });
    else applyList(answer);
  }
  void pumpList();
}

function applyList({ changes: listedChanges, decide, red, activity }: CohorteTicketMore): void {
  const changes = listedChanges ?? null;
  const paths = changes ? listedFiles(changes).map((f) => f.path) : [];
  const listed = (path: string | null) => path !== null && paths.includes(path);
  const { chosen, diffs, list } = get();
  if (!listed(target)) target = null;
  const kept = listed(chosen) ? chosen : null;
  set({
    changes,
    answered: true,
    failed: false,
    list: list + 1,
    chosen: kept,
    // The shown one keeps its old answer, and its scroll, until the new one lands.
    diffs: kept !== null && own(diffs, kept) ? { [kept]: diffs[kept] } : {},
    fresh: {},
    diffFailed: {},
    more: { decide, red, activity },
    reading: listWanted,
    held: false,
  });
  void pumpDiff();
}

async function pumpDiff(): Promise<void> {
  const { ticket, fresh, diffFailed, list } = get();
  const path = target;
  if (diffRunning || ticket === null || path === null || own(fresh, path) || own(diffFailed, path)) return;
  diffRunning = true;
  const mine = generation;
  let diff: CohorteFileDiff | null = null;
  try {
    const r = await cohorteFileDiff({ ...ticket, path });
    if (r.ok) diff = r.data;
  } catch {
    // Reported like any failed read.
  }
  diffRunning = false;
  // An answer for a ticket left, or for the list before, says nothing about what is on screen.
  if (mine === generation && get().list === list) {
    if (diff === null) set((s) => ({ diffFailed: { ...s.diffFailed, [path]: true } }));
    else set((s) => ({ diffs: { ...s.diffs, [path]: diff }, fresh: { ...s.fresh, [path]: true } }));
  }
  void pumpDiff();
}

/** A ticket left: everything of it is forgotten, the chosen file included (FR-7). */
export function changesLeft(): void {
  generation += 1;
  listWanted = false;
  target = null;
  release();
  set(EMPTY, true);
}

/** The chosen ticket was read: the list is read after it, for a taken ticket only (FR-2). */
export function changesTicketRead(detail: CohorteTicketDetail): void {
  if (!isTaken(detail)) return changesLeft();
  const { projectId, id } = detail;
  const { ticket } = get();
  if (ticket && (ticket.projectId !== projectId || ticket.id !== id)) changesLeft();
  set({ ticket: { projectId, id } });
  holdFirstRead(detail);
  refreshChanges();
}

/** FR-4: once per ticket. After `DECIDE_WAIT_MS` the page shows without the detailed read. */
function holdFirstRead(detail: CohorteTicketDetail): void {
  const { held, answered } = get();
  if (held !== null) return;
  const hold = !answered && waitsForDecision(detail);
  set({ held: hold });
  if (hold) {
    holdTimer = setTimeout(() => {
      holdTimer = null;
      set({ held: false });
    }, DECIDE_WAIT_MS);
  }
}

/** The view is back on screen: a list never answered is read, the ticket being unchanged. */
export function changesShown(detail: CohorteTicketDetail): void {
  if (get().answered || listRunning === generation) return;
  changesTicketRead(detail);
}

/** After a read of the ticket, when the tab is selected, and on *Try again*. */
export function refreshChanges(): void {
  listWanted = true;
  if (get().ticket !== null && !get().reading) set({ reading: true });
  void pumpList();
}

/** The view left the screen: nothing queued is started. */
export function changesHidden(): void {
  listWanted = false;
  target = null;
  if (listRunning !== generation && get().reading) set({ reading: false });
}

export const chooseFile = (path: string): void => set({ chosen: path });

/** The file on screen, `null` once the tab is gone. */
export function wantDiff(path: string | null): void {
  target = path;
  void pumpDiff();
}

export function retryDiff(path: string): void {
  set((s) => {
    const diffFailed = { ...s.diffFailed };
    delete diffFailed[path];
    return { diffFailed };
  });
  void pumpDiff();
}
