// An epic's row and page in words (spec §8). The core decides which actions exist and why one does
// not (`actions`, `hold`); this only says how they, the figures and the tickets are shown.

import type {
  CohorteEpicAction,
  CohorteEpicDetail,
  CohorteEpicHold,
  CohorteEpicRow,
  CohorteEpicTicket,
  CohorteTextPart,
  CohorteTicketRow,
} from '../../../contract/cohorte-tickets';
import type { CohorteEpicConfirmation } from '../../lib/cohorteEpicStore';
import { cohorteName, cohorteNamer, inTracker, rowStateKind, rowTone, type CohorteTone } from '../../lib/cohorte-rows';
import type { StateKind } from '../../ui/state-kind';
import { costText, dayText, durationText, whenText, type CohorteFact } from './cohorte-flow';
import { askLabel, IN_TRACKER } from './cohorte-list';

export const EPIC_WORDS = {
  running: 'Pause lets the stages in flight finish and starts nothing else. Stop ends them now.',
  paused: 'Paused. No other ticket starts.',
  stopped: 'Stopped. No other ticket starts. A ticket that waits for a decision keeps waiting for you.',
  ended: 'The run has ended before its last ticket.',
  resumeNeeds112: 'Keep going needs Cohorte 1.12.',
  confirmStop: 'Stop now? The work of the stages in flight is lost.',
  refused: 'Cohorte refused:',
  order: 'a ticket starts when what it depends on is merged',
  outside: 'not in this run',
  noTicket: 'This epic has no ticket yet',
  nothingWritten: 'Nothing is written for this epic yet',
} as const;

const HOLDS: Record<Exclude<CohorteEpicHold, 'resumeNeeds112'>, string> = {
  nothingLeft: 'Nothing left to run.',
  notValidated: 'Its tickets wait for your validation first.',
  noControl: 'This version of Cohorte cannot hold its run. Update Cohorte.',
};

export const EPIC_ACTION_LABELS: Record<CohorteEpicAction, string> = {
  start: 'Start the run',
  pause: 'Pause',
  resume: 'Keep going',
  stop: 'Stop…',
};

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export const ticketCount = (n: number): string => plural(n, 'ticket', 'tickets');

// ---------- the list row ----------

export function epicRowWords({ run }: CohorteEpicRow): string {
  if (!run) return 'epic';
  const waits = run.waiting > 0 && `${run.waiting} ${run.waiting === 1 ? 'waits' : 'wait'} for you`;
  return ['epic', `${run.merged} of ${run.total} merged`, waits].filter(Boolean).join(' · ');
}

/** A grouped epic's line says in its tooltip what the two-line row said on the line. */
export function epicLineTooltip({ title, run }: CohorteEpicRow): string {
  if (!run) return title;
  const waits = run.waiting > 0 && `${run.waiting} ${run.waiting === 1 ? 'waits' : 'wait'} for you`;
  const said = [run.running && 'Running', waits].filter(Boolean).join(' · ');
  return said ? `${title}\n${said}` : title;
}

const ROW_KINDS: Record<CohorteEpicRow['lane'], StateKind> = {
  running: 'running',
  backlog: 'pending',
  done: 'done',
  unknown: 'idle',
};

export const epicRowKind = (row: CohorteEpicRow): StateKind => ROW_KINDS[row.lane];

// ---------- the head, the figures, the facts ----------

export function epicHeadFigure({ parallel, run }: CohorteEpicDetail): string {
  const cost = run?.totals.costUsd;
  return [`${parallel} at a time`, cost !== undefined && costText(cost)].filter(Boolean).join(' · ');
}

export interface EpicFigure {
  label: string;
  value: string;
  tone?: 'running' | 'attention';
}

/** A wait and its whole, without the seconds from one minute on (frame 93). */
const waitText = (ms: number) => durationText(ms).replace(/m \d\ds$/, 'm');

/** A run's figures only. One Cohorte does not publish is left out; a 0 is drawn (FR-11). */
export function epicFigures({ run }: CohorteEpicDetail): EpicFigure[] {
  if (!run) return [];
  const { decisions, waitedMs, durationMs } = run.totals;
  const figures: EpicFigure[] = [
    { label: 'Merged', value: `${run.merged} of ${run.total}` },
    { label: 'Running', value: String(run.active), tone: run.active > 0 ? 'running' : undefined },
    { label: 'Waits for you', value: String(run.waiting), tone: run.waiting > 0 ? 'attention' : undefined },
  ];
  if (decisions !== undefined) figures.push({ label: 'Decisions asked of you', value: String(decisions) });
  if (waitedMs !== undefined) {
    const whole = durationMs === undefined ? '' : ` of ${waitText(durationMs)}`;
    figures.push({ label: 'You were waited for', value: `${waitText(waitedMs)}${whole}` });
  }
  return figures;
}

export function epicFacts({ run }: CohorteEpicDetail, now: number): CohorteFact[] {
  if (!run) return [];
  const { permissions, reviewRounds, costUsd } = run.totals;
  const facts: (CohorteFact | false)[] = [
    run.startedAt !== undefined && { label: 'Started', value: whenText(run.startedAt, now) },
    permissions !== undefined && { label: 'Permissions asked', value: String(permissions) },
    reviewRounds !== undefined && { label: 'Review rounds', value: String(reviewRounds) },
    costUsd !== undefined && { label: 'Cost', value: costText(costUsd) },
  ];
  return facts.filter((f): f is CohorteFact => f !== false);
}

/** The *Record* of the Goal tab (FR-16); what Cohorte does not give is left out. */
export function epicRecord({ key, requester, priority, progress, createdAt }: CohorteEpicDetail, now: number): CohorteFact[] {
  const facts: (CohorteFact | false)[] = [
    !!key && { label: 'Tracker', value: key },
    !!requester && { label: 'Asked by', value: requester },
    !!priority && { label: 'Priority', value: priority },
    { label: 'Tickets', value: `${progress.done} of ${progress.total} merged` },
    createdAt !== undefined && { label: 'Written', value: dayText(createdAt, now) },
  ];
  return facts.filter((f): f is CohorteFact => f !== false);
}

// ---------- the tickets, in order ----------

export interface EpicTicketView {
  id: string;
  /** Its key, else its id. */
  name: string;
  /** `null`: not part of the run. */
  position: number | null;
  outside: boolean;
  title: string;
  titleParts?: CohorteTextPart[];
  kind: StateKind;
  right: string;
  tone: CohorteTone;
  tint: 'attention' | 'danger' | null;
  muted: boolean;
  after: string[];
  error?: string;
  /** The snapshot lists it, so it can be chosen. */
  listed: boolean;
}

/** Cohorte's words for a ticket that is over without having been merged. */
const DROPPED = new Set(['abandoned', 'rejected']);

function rightText(ticket: CohorteEpicTicket, row: CohorteTicketRow, blocker: string | undefined): string {
  switch (row.lane) {
    case 'done':
      if (DROPPED.has(row.state)) return row.state;
      return row.pr === undefined ? 'done' : `merged · PR #${row.pr}`;
    case 'needsYou':
      return askLabel(row) ?? row.state;
    case 'readyToMerge':
      return row.pr === undefined ? 'ready to merge' : `PR #${row.pr} · ready to merge`;
    case 'backlog':
      if (inTracker(row)) return IN_TRACKER;
      return blocker === undefined ? 'to do' : `waits for ${blocker}`;
    case 'running':
    case 'unknown':
      return row.state || ticket.state;
  }
}

const titleOf = ({ title, titleParts }: { title: string; titleParts?: CohorteTextPart[] }) => ({
  title,
  ...(titleParts ? { titleParts } : {}),
});

/** Each ticket as the snapshot lists it (FR-9), so it agrees with the list beside the page. */
export function epicTicketViews(detail: CohorteEpicDetail, tickets: CohorteTicketRow[], grouped = false): EpicTicketView[] {
  const mine = tickets.filter((t) => t.projectId === detail.projectId);
  const rows = new Map(mine.map((t) => [t.id, t]));
  const name = cohorteNamer(detail.tickets, mine);
  const words = new Map(detail.tickets.map((t) => [t.id, t.state]));
  const over = (id: string) => {
    const row = rows.get(id);
    if (row) return row.lane === 'done';
    const state = words.get(id);
    return state !== undefined && (state === 'done' || DROPPED.has(state));
  };
  // A grouped project's rows say what they wait for, so the page and the list agree.
  const blockers = (ticket: CohorteEpicTicket, row: CohorteTicketRow): string[] =>
    grouped ? (row.waitsFor ?? []) : ticket.dependsOn.filter((id) => !over(id)).slice(0, 1);
  let position = 0;
  return detail.tickets.map((ticket): EpicTicketView => {
    const row = rows.get(ticket.id);
    const tone = row ? rowTone(row) : 'neutral';
    const waits = row ? blockers(ticket, row) : [];
    return {
      id: ticket.id,
      name: cohorteName({ id: ticket.id, key: ticket.key || row?.key }),
      position: ticket.inRun ? ++position : null,
      outside: !ticket.inRun,
      // Title and parts from one source, never one from each.
      ...titleOf(row ?? ticket),
      // An unlisted ticket only has Cohorte's word: a done one keeps its check.
      kind: row ? rowStateKind(row) : ticket.state === 'done' ? 'done' : 'idle',
      right: row ? rightText(ticket, row, waits.length ? waits.map(name).join(', ') : undefined) : ticket.state,
      tone,
      tint: row?.lane === 'needsYou' ? (tone === 'danger' ? 'danger' : 'attention') : null,
      muted: row?.lane === 'backlog',
      after: ticket.dependsOn.map((id) => `after ${name(id)}`),
      ...(ticket.error ? { error: ticket.error } : {}),
      listed: row !== undefined,
    };
  });
}

// ---------- the actions ----------

export type EpicActionsBlock =
  | { kind: 'buttons'; buttons: CohorteEpicAction[]; lines: string[] }
  | { kind: 'confirm'; action: CohorteEpicConfirmation; text: string };

/**
 * The confirm button's click. The second click of a double-click lands on it where the opening
 * button was: it is ignored, so the question is read before anything goes (FR-7).
 */
export const confirmClick = (send: () => void) => (event: { detail: number }) => {
  if (event.detail <= 1) send();
};

function confirmText(detail: CohorteEpicDetail, action: CohorteEpicConfirmation): string {
  if (action === 'stop') return EPIC_WORDS.confirmStop;
  const { left, parallel, notValidated: n } = detail;
  const skipped = n > 0 && `${n} ${n === 1 ? 'is' : 'are'} not validated: Cohorte will not start ${n === 1 ? 'it' : 'them'}.`;
  return [`Start this epic? ${ticketCount(left)} left, ${parallel} at a time. Plans, ships and merges wait for you.`, skipped]
    .filter(Boolean)
    .join(' ');
}

/** The line of the run's case, from what the run says of itself. */
function caseLine({ run, parallel, actions }: CohorteEpicDetail): string | null {
  if (run?.running) return run.paused ? EPIC_WORDS.paused : EPIC_WORDS.running;
  if (run?.paused) return EPIC_WORDS.stopped;
  if (run) return EPIC_WORDS.ended;
  return actions.includes('start') ? `Cohorte takes the tickets in order, ${parallel} at a time.` : null;
}

export function epicActionsBlock(detail: CohorteEpicDetail, confirming: CohorteEpicConfirmation | null): EpicActionsBlock {
  const { actions, hold } = detail;
  if (confirming !== null && actions.includes(confirming)) {
    return { kind: 'confirm', action: confirming, text: confirmText(detail, confirming) };
  }
  if (hold !== undefined && hold !== 'resumeNeeds112') return { kind: 'buttons', buttons: actions, lines: [HOLDS[hold]] };
  const line = caseLine(detail);
  const lines = line === null ? [] : [line];
  if (hold === 'resumeNeeds112') lines.push(EPIC_WORDS.resumeNeeds112);
  return { kind: 'buttons', buttons: actions, lines };
}

/** The frontend alone adds *Cohorte refused:*; every other sentence comes whole. */
export function epicFailureText({ code, message }: { code: string; message: string }): string {
  return code === 'COHORTE_REFUSED' ? `${EPIC_WORDS.refused} ${message}` : message;
}
