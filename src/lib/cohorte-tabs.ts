// The tabs of the chosen ticket (FR-4 to FR-6): which there are, which holds its ask, and which is
// selected. Pure; the store holds the choice. *Decide* is fed by the detailed read (decide-tab spec
// FR-1 to FR-4), which the *Changes* store keeps.

import type { CohorteTicketAsk, CohorteTicketDetail, CohorteTicketMore } from '../../contract/cohorte-tickets';
import { askId } from './cohorte-answers';
import { isTaken } from './cohorte-changes';

export type CohorteTab = 'decide' | 'question' | 'activity' | 'plan' | 'changes' | 'ticket';

export const TAB_LABELS: Record<CohorteTab, string> = {
  decide: 'Decide',
  question: 'Question',
  activity: 'Activity',
  plan: 'Plan',
  changes: 'Changes',
  ticket: 'Ticket',
};

/** What the detailed read says of the *Decide* and *Activity* tabs; nothing until it lands. */
export type DecideRead = Pick<CohorteTicketMore, 'decide' | 'red' | 'activity'> | null | undefined;

/** How long the tabs and content wait for the detailed read on a first read (FR-4). */
export const DECIDE_WAIT_MS = 10_000;

export const hasDecideTab = (more: DecideRead): boolean => !!(more?.decide || more?.red);

export const hasActivityTab = (more: DecideRead): boolean => !!more?.activity;

const isRunning = (detail: CohorteTicketDetail): boolean => detail.flow.some((l) => l.state === 'running');

/** The tab that holds what the ticket asks; `null`: it asks nothing. Never *Changes*. */
export function askTab(ask: CohorteTicketAsk | undefined, more?: DecideRead): CohorteTab | null {
  if (!ask) return null;
  if (ask.kind === 'question' || ask.kind === 'permission') return 'question';
  if (ask.kind === 'lead' || (ask.kind === 'checkpoint' && ask.checkpoint === 1)) return 'plan';
  return (ask.kind === 'checkpoint' || ask.kind === 'failed') && hasDecideTab(more) ? 'decide' : 'ticket';
}

/** `changes`: the *Changes* tab is there (cohorteChangesStore decides). `noticed`: *Question* has a
    notice or a send in flight to show. */
export function ticketTabs(detail: CohorteTicketDetail, changes = false, more?: DecideRead, noticed = false): CohorteTab[] {
  const decide: CohorteTab[] = hasDecideTab(more) ? ['decide'] : [];
  const question: CohorteTab[] = noticed || askTab(detail.ask) === 'question' ? ['question'] : [];
  const activity: CohorteTab[] = hasActivityTab(more) ? ['activity'] : [];
  const plan: CohorteTab[] = detail.plan || askTab(detail.ask) === 'plan' ? ['plan'] : [];
  return [...decide, ...question, ...activity, ...plan, ...(changes ? (['changes'] as const) : []), 'ticket'];
}

/** A ticket the detailed read is waited for on its first read (FR-4). Only a taken one is read. */
export function waitsForDecision(detail: CohorteTicketDetail): boolean {
  if (!isTaken(detail)) return false;
  const { ask } = detail;
  const stopped = ask?.kind === 'failed' || (ask?.kind === 'checkpoint' && (ask.checkpoint === 2 || ask.checkpoint === 3));
  return stopped || detail.pr !== undefined || isRunning(detail);
}

export interface TabChoice {
  tab: CohorteTab;
  /** The user chose it: a new ask does not move them. */
  picked: boolean;
  /** The ask of the last read, to tell another one from the same. */
  askId: string | null;
  /** A new ask was chosen while the detailed read ran: that read may still move it, once (FR-3). */
  awaitsRead?: boolean;
}

/** What a read of the ticket leaves of the choice. `null` in: the ticket was just chosen. */
export function nextTabChoice(
  prev: TabChoice | null,
  detail: CohorteTicketDetail,
  changes = false,
  more?: DecideRead,
  noticed = false,
): TabChoice {
  const id = detail.ask ? askId(detail.ask) : null;
  // FR-3: red checks with nothing asked open *Decide*, without a count; else a running ticket with
  // a run opens on *Activity*.
  const quiet: CohorteTab = more?.red ? 'decide' : isRunning(detail) && more?.activity?.runs.length ? 'activity' : 'ticket';
  const wanted = askTab(detail.ask, more) ?? quiet;
  if (prev === null || !ticketTabs(detail, changes, more, noticed).includes(prev.tab)) return { tab: wanted, picked: false, askId: id };
  if (!prev.picked && id !== null && id !== prev.askId) return { tab: wanted, picked: false, askId: id };
  return { ...prev, askId: id };
}
