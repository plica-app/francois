// The words of the Question tab (spec §8) and who is said to ask.

import type { MouseEvent } from 'react';
import type { CohorteTicketAsk } from '../../../contract/cohorte-tickets';
import { formatRelativeTime } from '../../../contract/fleet-board';
import { isOpenModifier } from '../../lib/open-target';
import { LINE_NAMES } from './cohorte-flow';

/** FR-10: a plain click on a link of a choice's text picks it too; Ctrl/⌘-click only opens. */
export const choicePicks = ({ onLink, modifier, locked }: { onLink: boolean; modifier: boolean; locked: boolean }): boolean =>
  onLink && !modifier && !locked;

/** On the choice's `<label>`, which a click on a link never activates: its input is clicked for it. */
export function pickFromLink(e: MouseEvent<HTMLElement>): void {
  const input = e.currentTarget.querySelector('input');
  const onLink = !!(e.target as Element).closest('a');
  if (choicePicks({ onLink, modifier: isOpenModifier(e), locked: input?.disabled ?? true })) input?.click();
}

export const QUESTION_WORDS = {
  multi: 'Several answers are possible',
  recommended: 'recommended',
  orOwn: 'Or in your own words',
  own: 'Your own words',
  placeholder: 'Your answer, sent as you type it',
  wordsWin: 'Not used: your words are the answer.',
  choiceWins: 'Not used: the choice above is the answer.',
  shortened: 'Shortened. The rest is in Cohorte.',
  permission: 'Cohorte takes this answer only in the terminal that runs the stage.',
  askedBy: 'Asked by',
  meanwhile: 'Meanwhile',
  waits: 'The stage waits for you.',
  confirm: 'When you ship, Cohorte asks you to confirm this answer.',
  dismiss: 'Dismiss',
} as const;

export interface AskedBy {
  stage: string;
  /** Absent when Cohorte publishes no time. */
  ago?: string;
}

const capitalized = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

export function askedBy(ask: CohorteTicketAsk, now: number): AskedBy | null {
  const word = ask.request?.stage;
  const stage = word ? capitalized(word) : ask.line ? LINE_NAMES[ask.line] : null;
  if (stage === null) return null;
  const at = ask.kind === 'permission' ? ask.since : ask.request?.at;
  if (at === undefined) return { stage };
  const relative = formatRelativeTime(at, now);
  return { stage, ago: relative === 'now' ? 'just now' : `${relative} ago` };
}
