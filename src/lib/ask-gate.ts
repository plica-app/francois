// PLIC-31 — the ONE rule every approval goes through, whatever the hand that gives it: a click, a key,
// Enter or Space on a focused button. It is asked again at the very moment of the action, never read
// off what is drawn. What it looks at is in ./ask-sight; ui/AskFrame is the only place that asks it.

import { ASK_ARM_MS, ASK_REPLACED_MS, isSettled, type AskSight } from './ask-sight';

/** `grant` lets something run, start or be sent. `refuse` does not, but a key may still be a slip. */
export type AskAnswer = 'grant' | 'refuse';

/** Why an answer does not count: the request is not all there, not settled on screen, or not read. */
export type AskBar = 'cut' | 'soon' | 'unread';

export interface AskLook {
  /** The name, the content, the warning and the buttons of the one request, seen together. */
  sight: AskSight | null;
  /** False when what the card holds is not the whole request. */
  whole: boolean;
  /** A part of the request has not been on screen yet. */
  unread: boolean;
  /** It took the place of a request that went away by itself: the hand may still be meant for that one. */
  replaces?: boolean;
}

export function askBar(answer: AskAnswer, look: AskLook, now: number): AskBar | null {
  if (answer === 'grant' && !look.whole) return 'cut';
  if (!isSettled(look.sight, now, look.replaces ? ASK_REPLACED_MS : ASK_ARM_MS)) return 'soon';
  return answer === 'grant' && look.unread ? 'unread' : null;
}
