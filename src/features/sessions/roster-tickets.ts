// The Cohorte tickets and conversations of NEEDS YOU: what their row says, what `/` matches, and
// how they join the group. Pure; TicketRosterRow.tsx draws them.

import type { CohorteAsk, CohorteCheckpoint, CohorteTalk, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { isTalk, rowName, rowTone, type CohorteRowItem } from '../../lib/cohorte-rows';
import { STATE_LABEL, stateGroupKey, type RosterStateNode } from './state-groups';

/** FR-6. A checkpoint is worded by its number, below. */
const ASK_LINES: Record<Exclude<CohorteAsk, 'checkpoint'>, string> = {
  validate: 'to validate',
  question: 'asks a question',
  permission: 'an agent asks for a permission',
  lead: 'the lead waits for your reply',
  failed: 'failed',
  lost: 'lost, nobody is driving it',
};

/** Checkpoints 1 and 3 always ask the same thing: fixed words, no detail after them. */
const FIXED_LINES: Partial<Record<CohorteCheckpoint, string>> = {
  1: 'the plan is ready for you',
  3: 'ready to ship',
};

function askWords(row: CohorteTicketRow): { words: string; fixed: boolean } {
  if (row.ask !== 'checkpoint') return { words: row.ask ? ASK_LINES[row.ask] : 'waits for you', fixed: false };
  const fixed = row.checkpoint === undefined ? undefined : FIXED_LINES[row.checkpoint];
  if (fixed) return { words: fixed, fixed: true };
  return { words: row.checkpoint === 2 ? 'checkpoint 2' : 'checkpoint', fixed: false };
}

/** A conversation with the product owner that waits (write-a-new-ticket §8). */
function talkLineWords(talk: CohorteTalk): string {
  const n = talk.questions.length;
  switch (talk.state) {
    case 'asks':
      return n > 0 ? `the product owner asks ${n} question${n === 1 ? '' : 's'}` : 'the product owner waits for your reply';
    case 'failed':
      return 'the product owner stopped on an error';
    case 'lost':
      return 'lost, nobody is driving it';
    default:
      return 'the product owner waits for your reply';
  }
}

export function ticketLine(row: CohorteRowItem): { text: string; tone: 'attention' | 'danger' } {
  const tone = rowTone(row) === 'danger' ? 'danger' : 'attention';
  if (isTalk(row)) return { text: `Cohorte · ${talkLineWords(row)}`, tone };
  const { words, fixed } = askWords(row);
  return { text: ['Cohorte', words, fixed ? undefined : row.detail].filter(Boolean).join(' · '), tone };
}

export function ticketTooltip(row: CohorteRowItem, projectName: string | null): string {
  return [row.title, rowName(row), projectName].filter(Boolean).join(' · ');
}

/** FR-10: the `/` query over title, key and id (a conversation's run id), ignoring case. */
export function filterTickets(tickets: readonly CohorteRowItem[], query: string | null): CohorteRowItem[] {
  const q = (query ?? '').toLowerCase();
  return tickets.filter((t) => (isTalk(t) ? [t.title, t.runId] : [t.title, t.key, t.id]).some((v) => v?.toLowerCase().includes(q)));
}

/** Adds the tickets to NEEDS YOU, after its sessions; creates the group, first, when it is absent. */
export function withWaitingTickets(nodes: readonly RosterStateNode[], tickets: CohorteRowItem[]): readonly RosterStateNode[] {
  if (tickets.length === 0) return nodes;
  if (nodes.some((n) => n.state === 'attention')) {
    return nodes.map((n) => (n.state === 'attention' ? { ...n, count: n.count + tickets.length, tickets } : n));
  }
  const attention: RosterStateNode = {
    key: stateGroupKey('attention'),
    state: 'attention',
    label: STATE_LABEL.attention,
    count: tickets.length,
    sessions: [],
    tickets,
  };
  return [attention, ...nodes];
}
