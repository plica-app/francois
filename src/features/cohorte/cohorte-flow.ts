// Pure helpers for the chosen ticket: the words, figures and glyphs of its flow, the title of
// what it asks and its facts. A figure Cohorte does not publish is never guessed (FR-12).

import type {
  CohorteFlowLine,
  CohorteLineId,
  CohorteLineState,
  CohorteTicketAsk,
  CohorteTicketDetail,
} from '../../../contract/cohorte-tickets';
import { formatRelativeTime } from '../../../contract/fleet-board';
import { formatStepElapsed } from '../../lib/tool-step';
import type { StateKind } from '../../ui/state-kind';

export const NOT_AVAILABLE = 'Not available';

export const LINE_NAMES: Record<CohorteLineId, string> = {
  ticket: 'Ticket',
  plan: 'Plan',
  checkpoint1: 'Checkpoint 1',
  build: 'Build',
  review: 'Review',
  checkpoint2: 'Checkpoint 2',
  verify: 'Verify',
  ship: 'Ship',
  merge: 'Merge',
};

export const STATE_LABELS: Record<CohorteLineState, string> = {
  done: 'Done',
  running: 'Running',
  waiting: 'Waiting',
  failed: 'Failed',
  todo: 'To do',
  unknown: NOT_AVAILABLE,
};

const GLYPHS: Record<Exclude<CohorteLineState, 'waiting'>, StateKind> = {
  done: 'done',
  running: 'running',
  failed: 'failed',
  todo: 'pending',
  unknown: 'idle',
};

export function lineGlyph(line: CohorteFlowLine, detail: CohorteTicketDetail): StateKind {
  if (line.state !== 'waiting') return GLYPHS[line.state];
  const kind = detail.ask?.line === line.id ? detail.ask.kind : undefined;
  return kind === 'question' || kind === 'lead' ? 'question' : 'approval';
}

const joined = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(' · ');

const LOST_WORDS = 'Lost · nobody is driving it';

/** The line whose driving process is gone: the one in hand, which a lost ask is pinned to. */
export function isLostLine(line: CohorteFlowLine, detail: CohorteTicketDetail): boolean {
  return detail.ask?.kind === 'lost' && detail.ask.line === line.id;
}

/** The quiet words after a line's name. */
export function lineWords(line: CohorteFlowLine, detail: CohorteTicketDetail): string {
  const failedNote = line.state === 'failed' ? line.note : undefined;
  const kind = detail.ask?.line === line.id ? detail.ask.kind : undefined;
  const asks = (kind === 'question' && 'asks a question') || (kind === 'permission' && 'asks for a permission');
  const live = line.state === 'running' || line.state === 'waiting';
  if (isLostLine(line, detail)) return LOST_WORDS;
  switch (line.id) {
    case 'ticket':
      if (line.state === 'failed') return joined('rejected', failedNote);
      return detail.ask?.kind === 'validate' ? 'to validate' : '';
    case 'plan':
      if (line.state === 'done') return joined('framed by the lead', line.model);
      return joined(live && line.model, asks, failedNote);
    case 'checkpoint1':
      return line.state === 'done' ? joined('approved', line.note && `“${line.note}”`) : 'the plan';
    case 'build':
      return joined(detail.plan?.surfaces.map((s) => s.key).join(' · '), live && line.model, asks, failedNote);
    case 'review':
      return joined(line.verdict, line.round !== undefined && `round ${line.round}`, live && line.model, asks, failedNote);
    case 'checkpoint2':
      return 'stopped';
    case 'verify':
      return joined(live && line.model, asks, failedNote);
    case 'ship':
      return joined('checkpoint 3', asks, failedNote);
    case 'merge':
      return detail.pr ? joined(`PR #${detail.pr.number}`, detail.pr.checks && `checks ${detail.pr.checks}`) : '';
  }
}

export const costText = (usd: number) => `$${usd.toFixed(2)}`;

const pad = (n: number) => String(n).padStart(2, '0');

export function durationText(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  if (total < 60) return `${total}s`;
  const minutes = Math.floor(total / 60);
  if (minutes < 60) return `${minutes}m ${pad(total % 60)}s`;
  return `${Math.floor(minutes / 60)}h ${pad(minutes % 60)}m`;
}

const WEEKDAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** Days between two instants, by the local calendar. */
function daysAgo(at: number, now: number): number {
  const midnight = (t: number) => {
    const d = new Date(t);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  };
  // Rounded: a day is 23 or 25 hours across a clock change.
  return Math.round((midnight(now) - midnight(at)) / 86_400_000);
}

function dateText(date: Date, now: number): string {
  const year = date.getFullYear() === new Date(now).getFullYear() ? '' : ` ${date.getFullYear()}`;
  return `${date.getDate()} ${MONTHS[date.getMonth()]}${year}`;
}

/** `today 16:52`, `yesterday 18:20`, `Mon 09:12`, then the date. Local time. */
export function whenText(at: number, now: number): string {
  const date = new Date(at);
  const days = daysAgo(at, now);
  const clock = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  if (days === 0) return `today ${clock}`;
  if (days === 1) return `yesterday ${clock}`;
  if (days > 1 && days < 7) return `${WEEKDAYS[date.getDay()].slice(0, 3)} ${clock}`;
  return `${dateText(date, now)} ${clock}`;
}

/** A day, never an hour: `today`, `yesterday`, `Monday`, then the date. */
export function dayText(at: number, now: number): string {
  const date = new Date(at);
  const days = daysAgo(at, now);
  if (days === 0) return 'today';
  if (days === 1) return 'yesterday';
  if (days > 1 && days < 7) return WEEKDAYS[date.getDay()];
  return dateText(date, now);
}

/** A line's right-hand figure. */
export function lineFigure(line: CohorteFlowLine, detail: CohorteTicketDetail, now: number): string {
  const cost = line.costUsd !== undefined && costText(line.costUsd);
  const duration = line.durationMs !== undefined && durationText(line.durationMs);
  const spent = joined(duration || (line.endedAt !== undefined && whenText(line.endedAt, now)), cost);
  switch (line.state) {
    case 'todo':
      return '–';
    case 'unknown':
      return NOT_AVAILABLE;
    case 'waiting': {
      const since = detail.ask?.line === line.id ? detail.ask.since : undefined;
      return since === undefined ? 'waiting' : `waiting ${formatRelativeTime(since, now)}`;
    }
    case 'running': {
      const elapsed = line.startedAt !== undefined && line.endedAt === undefined ? formatStepElapsed(now - line.startedAt) : duration;
      return joined(elapsed, cost) || 'running';
    }
    case 'failed':
      return spent || (isLostLine(line, detail) ? 'lost' : 'failed');
    case 'done':
      return spent || NOT_AVAILABLE;
  }
}

export function askTitle(ask: CohorteTicketAsk): string {
  switch (ask.kind) {
    case 'validate':
      return 'Validate this ticket';
    case 'lead':
      return 'The lead waits for your reply';
    case 'question':
      return 'A question for you';
    case 'permission':
      return 'An agent asks for a permission';
    case 'failed':
      return 'This ticket failed';
    case 'lost':
      return 'The process driving this ticket is gone';
    case 'checkpoint':
      if (ask.checkpoint === 1) return 'The plan is ready';
      return ask.checkpoint === 3 ? 'Ready to ship' : 'Cohorte stopped and needs you';
  }
}

/** The lines that say what is missing under an ask's title. */
export function noReasonText(ask: CohorteTicketAsk): string[] {
  // A lost ticket says where it stopped; with no step, the plain words stand in.
  if (ask.kind === 'lost') return [ask.line ? `It stopped during ${LINE_NAMES[ask.line].toLowerCase()}` : LOST_WORDS];
  const lines: string[] = [];
  if (!ask.reason) lines.push('Cohorte gives no reason');
  if (ask.kind === 'lead' && !ask.lead) lines.push("The lead's message is not available here");
  return lines;
}

const bare = (text: string) => text.trim().toLowerCase().replace(/\.+$/, '');

/** Cohorte's reason that only says the title again is not worth a line. */
export const sameAsTitle = (reason: string, title: string) => bare(reason) === bare(title);

export interface CohorteFact {
  label: string;
  value: string;
  /** A path: set in the code face. */
  mono?: boolean;
}

/** The *Record* lines of the Ticket tab (FR-16); an unpublished one is left out. */
export function ticketFacts(detail: CohorteTicketDetail, now: number, name: (id: string) => string = (id) => id): CohorteFact[] {
  const { pr } = detail;
  const facts: (CohorteFact | false)[] = [
    !!detail.key && { label: 'Tracker', value: detail.key },
    !!detail.requester && { label: 'Asked by', value: detail.requester },
    !!detail.priority && { label: 'Priority', value: detail.priority },
    !!detail.size && { label: 'Size', value: detail.size },
    detail.createdAt !== undefined && { label: 'Written', value: dayText(detail.createdAt, now) },
    detail.updatedAt !== undefined && { label: 'Updated', value: dayText(detail.updatedAt, now) },
    !!pr && { label: 'Pull request', value: joined(`#${pr.number}`, pr.state, pr.checks && `checks ${pr.checks}`) },
    detail.dependsOn.length > 0 && { label: 'Depends on', value: detail.dependsOn.map(name).join(', ') },
    !!detail.worktree && { label: 'Worktree', value: detail.worktree, mono: true },
    detail.rounds !== undefined && { label: 'Rounds', value: String(detail.rounds) },
    detail.costUsd !== undefined && { label: 'Cost', value: costText(detail.costUsd) },
  ];
  return facts.filter((f): f is CohorteFact => f !== false);
}
