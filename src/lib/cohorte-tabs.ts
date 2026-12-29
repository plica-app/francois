// The tabs of the chosen ticket (FR-4 to FR-6): which there are, which holds its ask, and which is
// selected. Pure; the store holds the choice.

import type { CohorteTicketAsk, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { askId } from './cohorte-answers';

export type CohorteTab = 'plan' | 'ticket';

export const TAB_LABELS: Record<CohorteTab, string> = { plan: 'Plan', ticket: 'Ticket' };

/** The tab that holds what the ticket asks; `null`: it asks nothing. */
export function askTab(ask: CohorteTicketAsk | undefined): CohorteTab | null {
  if (!ask) return null;
  return ask.kind === 'lead' || (ask.kind === 'checkpoint' && ask.checkpoint === 1) ? 'plan' : 'ticket';
}

export function ticketTabs(detail: CohorteTicketDetail): CohorteTab[] {
  return detail.plan || askTab(detail.ask) === 'plan' ? ['plan', 'ticket'] : ['ticket'];
}

export interface TabChoice {
  tab: CohorteTab;
  /** The user chose it: a new ask does not move them. */
  picked: boolean;
  /** The ask of the last read, to tell another one from the same. */
  askId: string | null;
}

/** What a read of the ticket leaves of the choice. `null` in: the ticket was just chosen. */
export function nextTabChoice(prev: TabChoice | null, detail: CohorteTicketDetail): TabChoice {
  const id = detail.ask ? askId(detail.ask) : null;
  const wanted = askTab(detail.ask) ?? 'ticket';
  if (prev === null || !ticketTabs(detail).includes(prev.tab)) return { tab: wanted, picked: false, askId: id };
  if (!prev.picked && id !== null && id !== prev.askId) return { tab: wanted, picked: false, askId: id };
  return { ...prev, askId: id };
}
