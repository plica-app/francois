// PLIC-28 (MI-8): the pure half of the mission card — what may be pressed when, and the lines
// it shows. Every value is rendered as plain text by the component; nothing here is markup.

import { revealHidden } from '../../lib/ask-content';
import type { MissionCard, MissionCurrent } from '../../../contract/mission-offer';

type Current = Exclude<MissionCurrent, null>;

/**
 * Start is enabled only on a ready card the core has seen visible long enough (`startableAt` is
 * null until the webview reported it visible — PLIC-31 F7), not yet expired.
 */
export function canStart(current: MissionCurrent, now: number): boolean {
  if (!current || current.status !== 'ready' || current.startableAt === null) return false;
  return now >= current.startableAt && now < current.expiresAt;
}

/**
 * What to tell the core about the card on screen (PLIC-31 F7): a ready card is reported visible
 * or hidden with the page; anything else has nothing to start, so nothing is reported.
 */
export function visibilityReport(
  status: string | undefined,
  visibility: DocumentVisibilityState,
): boolean | null {
  if (status !== 'ready') return null;
  return visibility === 'visible';
}

/**
 * Start takes a pointer click only: a keyboard activation of the button (Enter or Space — a
 * click event whose `detail` is 0) never starts a mission.
 */
export function isPointerClick(detail: number): boolean {
  return detail > 0;
}

/** Enter and Escape refuse — Refuse is the card's default. Any other key does nothing. */
export function keyAction(key: string): 'refuse' | null {
  return key === 'Enter' || key === 'Escape' ? 'refuse' : null;
}

/** Still asking the person (the expiry applies); the other statuses report an outcome. */
export function isWaiting(current: Current): boolean {
  return current.status === 'preparing' || current.status === 'blocked' || current.status === 'ready';
}

/** `m:ss` left before the offer expires, `0:00` once it has. */
export function timeLeft(current: Current, now: number): string {
  const s = Math.max(0, Math.ceil((current.expiresAt - now) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A local date-time, or `unknown`. */
export function when(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return 'unknown';
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

export interface CardLine {
  label: string;
  value: string;
  /** Text that came from the repository, not from Francois. */
  fromRepository?: boolean;
  /** A line about what the session can do that deserves attention. */
  note?: boolean;
}

/** The plan as lines, in the spec's order. */
export function cardLines(card: MissionCard): CardLine[] {
  const lines: CardLine[] = [
    { label: 'Requested through', value: card.requestedThrough },
    { label: 'Ticket', value: card.ticket.key },
    { label: 'Project', value: card.project.name || card.project.id },
    { label: 'Folder', value: card.folder },
    { label: 'Commit', value: card.head.hash },
  ];
  if (card.head.subject || card.head.author) {
    lines.push({
      label: 'Commit says',
      value: `${card.head.subject} — ${card.head.author}, ${card.head.date}`,
      fromRepository: true,
    });
  }
  lines.push(
    { label: 'Branch to create', value: card.branch },
    { label: 'Worktree', value: card.worktree },
    { label: 'Tool', value: card.tool.label },
    { label: 'Program', value: card.tool.program },
    { label: 'Git', value: `${card.git.program} (${card.git.version})` },
    { label: 'Account', value: card.account.label ?? card.account.id },
    { label: 'Model', value: card.model ?? "the tool's default" },
    { label: 'Effort', value: card.effort ?? "the tool's default" },
    { label: 'Response mode', value: card.responseMode ?? 'none' },
    { label: 'Mode', value: `${card.mode} (read-only)` },
  );
  for (const n of card.tool.notes) lines.push({ label: 'Note', value: n, note: true });
  for (const d of card.disabled) lines.push({ label: 'Off', value: d });
  lines.push({ label: 'Your rules', value: card.yourRules });
  lines.push({
    label: 'Jira',
    value: card.jira.startWrite
      ? 'The start transition WILL be written to Jira (your local setting).'
      : 'Nothing is written to Jira.',
    note: card.jira.startWrite,
  });
  return lines.map((l) => ({ ...l, value: revealHidden(l.value) }));
}

/**
 * The line above the untrusted block (PLIC-31 F8): Jira's reporter is named as such — it filed
 * the ticket; the text may since have been written by someone else.
 */
export function untrustedMeta(t: MissionCard['ticket']): string {
  return revealHidden(`${t.key} · Jira reporter: ${t.reporter ?? 'unknown'} · last modified: ${when(t.updatedAt)}`);
}

/** The ticket as the session will read it, hidden characters named (PLIC-31 V6-2). */
export function untrustedText(t: MissionCard['ticket']): string {
  return revealHidden(
    [
      t.summary,
      t.description,
      ...t.criteria.map((c) => `- ${c}`),
      ...t.comments.map((c) => `${c.author}, ${when(c.createdAt)}: ${c.body}`),
    ]
      .filter(Boolean)
      .join('\n\n'),
  );
}
