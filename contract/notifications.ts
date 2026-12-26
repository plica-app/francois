// contract/notifications.ts — desktop notifications for blocked and finished
// turns. Authored from specs/notifications.md §5. Frontend-only: NO core
// boundary to mirror, NO IPC channel of our own. Imports the shared vocabulary
// from common.ts and never redefines it.

import type { CohorteAsk, CohorteCheckpoint, CohorteTalkState } from './cohorte-tickets';
import type { ProjectId, SessionId, SessionStatus } from './common';

/** The two independently-toggleable notification classes (FR-7/FR-8/FR-17). */
export type NotifyClass = 'attention' | 'turnDone';

/** A settle status — the turn ended. */
export type SettleStatus = Extract<SessionStatus, 'idle' | 'error' | 'done'>;

/** What a consumed event resolved to, before gating (FR-6). */
export type NotifyTrigger =
  | { class: 'attention'; kind: 'approval'; sessionId: SessionId; toolName: string }
  | { class: 'attention'; kind: 'question'; sessionId: SessionId }
  | {
      class: 'attention';
      kind: 'ticket';
      projectId: ProjectId;
      ticketId: string;
      title: string;
      ask: CohorteAsk;
      checkpoint?: CohorteCheckpoint;
    }
  | {
      class: 'attention';
      kind: 'talk';
      projectId: ProjectId;
      runId: string;
      title: string;
      state: Extract<CohorteTalkState, 'asks' | 'waits' | 'failed' | 'lost'>;
    }
  | { class: 'turnDone'; kind: 'settle'; sessionId: SessionId; status: SettleStatus };

/** A ticket's title is cut to this many characters in a banner, `…` included. */
export const TICKET_TITLE_MAX = 80;

const TICKET_ASK_REASON: Record<Exclude<CohorteAsk, 'checkpoint'>, string> = {
  validate: 'needs your validation',
  question: 'needs an answer',
  permission: 'an agent asks for a permission',
  lead: 'the lead waits for your reply',
  failed: 'failed',
  lost: 'lost, nobody is driving it',
};

const TICKET_CHECKPOINT_REASON: Record<CohorteCheckpoint, string> = {
  1: 'checkpoint 1, the plan is ready',
  2: 'checkpoint 2, needs your decision',
  3: 'checkpoint 3, ready to ship',
};

/** What a waiting ticket asks, in a banner. Cohorte's own reason is never included. */
export function ticketReason(ask: CohorteAsk, checkpoint?: CohorteCheckpoint): string {
  if (ask !== 'checkpoint') return TICKET_ASK_REASON[ask];
  return checkpoint === undefined ? 'waits at a checkpoint' : TICKET_CHECKPOINT_REASON[checkpoint];
}

const TALK_REASON: Record<Extract<NotifyTrigger, { kind: 'talk' }>['state'], string> = {
  asks: 'the product owner has questions',
  waits: 'the product owner waits for your reply',
  failed: 'the product owner stopped on an error',
  lost: 'lost, nobody is driving it',
};

/** What a waiting conversation with the product owner asks, in a banner. Its texts are never included. */
export function talkReason(state: Extract<NotifyTrigger, { kind: 'talk' }>['state']): string {
  return TALK_REASON[state];
}

/** Counted in code points, so that a cut never splits a surrogate pair. */
function cutTicketTitle(title: string): string {
  const chars = Array.from(title);
  return chars.length <= TICKET_TITLE_MAX ? title : `${chars.slice(0, TICKET_TITLE_MAX - 1).join('')}…`;
}

/** Notification title — a stable identity so pings group under the app name. */
export const NOTIFICATION_TITLE = 'Francois';

/** Reason phrase for a settled turn, keyed by status. */
export const SETTLE_REASON: Record<SettleStatus, string> = {
  idle: 'turn finished',
  error: 'error',
  done: 'done',
};

/**
 * The OS notification body: "<session name> · <reason>" (FR-11).
 *  approval → "api-refactor · needs approval: Bash"
 *  question → "api-refactor · needs an answer"
 *  settle   → "api-refactor · turn finished" | "· error" | "· done"
 *  ticket   → "Export the invoices as CSV · checkpoint 1, the plan is ready"
 * The separator is U+00B7, matching the app's separators. The ask summary and
 * tool input are deliberately NOT included — they would leak command text and
 * paths into the OS notification history.
 *
 *  talk     → "Block a slot for a break · the product owner has questions"
 *
 * `name`: the session's name, or the ticket's or conversation's title, which this function cuts.
 */
export function notificationBody(name: string, t: NotifyTrigger): string {
  if (t.kind === 'ticket') return `${cutTicketTitle(name)} · ${ticketReason(t.ask, t.checkpoint)}`;
  if (t.kind === 'talk') return `${cutTicketTitle(name)} · ${talkReason(t.state)}`;
  const reason =
    t.kind === 'approval' ? `needs approval: ${t.toolName}`
    : t.kind === 'question' ? 'needs an answer'
    : SETTLE_REASON[t.status];
  return `${name} · ${reason}`;
}

/** Type guard: does this status end a turn? */
export function isSettleStatus(s: SessionStatus): s is SettleStatus {
  return s === 'idle' || s === 'error' || s === 'done';
}

/** localStorage keys for the per-class toggles (FR-17). Absent ⇒ on. */
export const NOTIFY_ENABLED_KEYS: Record<NotifyClass, string> = {
  attention: 'francois.notify.attention',
  turnDone: 'francois.notify.turnDone',
};

/** Palette + chip label for each class (FR-18/FR-19). */
export const NOTIFY_CLASS_LABEL: Record<NotifyClass, string> = {
  attention: 'approvals, questions & tickets',
  turnDone: 'turn finished',
};
