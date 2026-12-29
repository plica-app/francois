// Syncing the tickets with their tracker: what the Cohorte view's header says (FR-7, FR-8), the
// failure lines (FR-9) and the palette's command (FR-12). Pure; the core alone decides what runs.
// In lib/ because the palette uses it too.

import type { CohorteProjectState, CohorteSnapshot, CohorteSync, CohorteSyncRequest, CohorteTracker } from '../../contract/cohorte-tickets';
import type { ProjectId } from '../../contract/common';

export const TRACKER_NAMES: Record<CohorteTracker, string> = { jira: 'Jira' };

/** Under this view width the age is said by *Sync*'s tooltip instead of the header. */
const NARROW_BELOW_PX = 760;

export const isNarrowView = (width: number): boolean => width > 0 && width < NARROW_BELOW_PX;

export interface SyncHeader {
  state: 'reading' | 'failed' | 'synced' | 'partial' | 'never';
  text: string;
  /** The text is kept for screen readers only. */
  hidden: boolean;
  textTooltip: string;
  /** `null` while a sync runs or waits. */
  button: { tooltip: string; request: CohorteSyncRequest } | null;
}

export interface SyncFailure {
  projectId: ProjectId;
  name: string;
  tracker: string;
  reason: string;
}

type Synced = CohorteProjectState & { tracker: CohorteTracker; sync: CohorteSync };

function tracked(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): Synced[] {
  if (!snapshot?.planned) return [];
  return snapshot.projects.filter(
    (p): p is Synced => p.tracker !== undefined && p.sync !== undefined && (activeProjectId === null || p.projectId === activeProjectId),
  );
}

/** By name, whatever its case, then id: the order the core reads them in. */
function byName(projects: Synced[], name: (id: ProjectId) => string): Synced[] {
  return [...projects].sort(
    (a, b) => name(a.projectId).toLowerCase().localeCompare(name(b.projectId).toLowerCase()) || a.projectId.localeCompare(b.projectId),
  );
}

export function ageLabel(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h ago` : `${Math.floor(hours / 24)} d ago`;
}

const busy = ({ sync }: Synced): boolean => sync.state !== 'idle';

function projectLine({ sync }: Synced, now: number): string {
  if (sync.state === 'running') return 'reading';
  if (sync.state === 'waiting') return 'waiting';
  if (sync.error !== undefined) return `failed: ${sync.error}`;
  return sync.at === undefined ? 'not synced yet' : ageLabel(sync.at, now);
}

function said(projects: Synced[], now: number): Pick<SyncHeader, 'state' | 'text'> {
  if (projects.some(busy)) return { state: 'reading', text: `Reading ${TRACKER_NAMES[projects[0].tracker]}…` };
  if (projects.some((p) => p.sync.error !== undefined)) return { state: 'failed', text: 'Sync failed' };
  const times = projects.flatMap((p) => (p.sync.at === undefined ? [] : [p.sync.at]));
  if (times.length === 0) return { state: 'never', text: 'Not synced yet' };
  if (times.length < projects.length) return { state: 'partial', text: `${times.length} of ${projects.length} synced` };
  return { state: 'synced', text: `Synced ${ageLabel(Math.min(...times), now)}` };
}

const clickTooltip = (sessions: number): string =>
  sessions === 1
    ? 'Reads Jira again. Starts one Claude session.'
    : `Reads Jira again. Starts ${sessions} Claude sessions, one after the other.`;

/** `null`: no project in view has a tracker, and nothing is drawn. */
export function syncHeader(
  snapshot: CohorteSnapshot | null,
  activeProjectId: ProjectId | null,
  name: (id: ProjectId) => string,
  now: number,
  narrow = false,
): SyncHeader | null {
  const projects = byName(tracked(snapshot, activeProjectId), name);
  if (projects.length === 0) return null;
  const { state, text } = said(projects, now);
  const hidden = narrow && state !== 'reading' && state !== 'failed';
  const lines = projects.map((p) => `${name(p.projectId)} · ${projectLine(p, now)}`);
  const tooltip = clickTooltip(projects.length);
  return {
    state,
    text,
    hidden,
    textTooltip: [...lines, 'Counts the syncs started from Francois.'].join('\n'),
    button:
      state === 'reading'
        ? null
        : {
            tooltip: hidden ? `${text}\n${tooltip}` : tooltip,
            request: activeProjectId === null ? {} : { projectId: activeProjectId },
          },
  };
}

export function syncFailures(
  snapshot: CohorteSnapshot | null,
  activeProjectId: ProjectId | null,
  name: (id: ProjectId) => string,
): SyncFailure[] {
  return byName(tracked(snapshot, activeProjectId), name).flatMap(({ projectId, tracker, sync }) =>
    sync.error === undefined ? [] : [{ projectId, name: name(projectId), tracker: TRACKER_NAMES[tracker], reason: sync.error }],
  );
}

/** Enabled exactly when the header draws *Sync*. */
export function syncPalette(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): { enabled: boolean; hint: string } {
  const projects = tracked(snapshot, activeProjectId);
  if (projects.length === 0 || projects.some(busy)) return { enabled: false, hint: '' };
  return { enabled: true, hint: `starts ${projects.length} Claude ${projects.length === 1 ? 'session' : 'sessions'}` };
}

/**
 * Where the focus goes (FR-11): from *Sync* to the text that replaces it, and back at the end if
 * the text still has it. `leaving` is told as *Sync* is about to be removed.
 */
export function syncFocus() {
  let had = false;
  let given = false;
  return {
    leaving(hadFocus: boolean): void {
      had = hadFocus;
    },
    next(reading: boolean, textFocused: boolean): 'text' | 'button' | null {
      if (reading) {
        if (!had) return null;
        had = false;
        given = true;
        return 'text';
      }
      const back = given && textFocused;
      given = false;
      return back ? 'button' : null;
    },
  };
}
