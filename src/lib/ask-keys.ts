// PLIC-31 V6-1 — the ONE key listener of the cards that wait on you (approvals and questions). Each
// card used to listen for itself, so one press of `1` allowed every pending request, on screen or
// not. A card now only says what a key would do; whether it does it is decided here, once per press:
//
//   - one request waiting in the focused session, and no other: with two, no key answers any;
//   - that card whole on screen, uncovered, for a moment (ask-sight);
//   - a fresh press, not a key held down;
//   - no text field, editor or terminal under the caret.
//
// A press meant for a card on screen that may not answer it is swallowed: it must not move the
// focus to another pane instead.

import { isArmed, type AskSight } from './ask-sight';
import { focusedSessionId } from './layoutStore';
import { requestsChangedAt, subscribeRequestReplies, waitingRequestIds } from './request-replies';
import { useStore } from './store';
import { isTypingTarget } from './typing-target';

export interface AskKeyCard {
  sessionId: string;
  blockId: string;
  /** Since when the whole card is on screen; null when it is not. */
  sight: () => AskSight | null;
  /** What `key` does on this card; null when it is none of its keys. */
  act: (key: string) => (() => void) | null;
}

export interface AskKeyContext {
  key: string;
  repeat: boolean;
  /** The focused session. */
  sessionId: string | null;
  /** Every request known to wait in it, on screen or not. */
  pending: readonly string[];
  /** When a request last arrived or was settled, or the window took the focus. */
  changedAt: number;
  now: number;
}

/** null: not for a card. `run: null`: taken, and nothing is answered. */
export function routeAskKey(cards: readonly AskKeyCard[], ctx: AskKeyContext): { run: (() => void) | null } | null {
  const own = cards.filter((c) => c.sessionId === ctx.sessionId);
  const shown = own.filter((c) => c.sight() !== null && c.act(ctx.key) !== null);
  if (shown.length === 0) return null;
  if (ctx.repeat || waitingCount(own, ctx.pending) !== 1) return { run: null };
  const ready = shown.find((c) => isArmed(c.sight(), ctx.changedAt, ctx.now));
  return { run: ready?.act(ctx.key) ?? null };
}

/** The same request may be on two cards (two panes, a workflow's tab): it counts once. */
function waitingCount(own: readonly AskKeyCard[], pending: readonly string[]): number {
  return new Set([...pending, ...own.map((c) => c.blockId)]).size;
}

// ---------- the listener ----------

const cards = new Set<AskKeyCard>();
const listeners = new Set<() => void>();
let focusedAt = 0;

const notify = () => {
  for (const l of listeners) l();
};

function onKey(e: KeyboardEvent): void {
  if (e.metaKey || e.ctrlKey || e.altKey || e.isComposing) return;
  const el = document.activeElement as HTMLElement | null;
  if (isTypingTarget(el)) return;
  // A focused button answers ⏎ with its own click.
  if (e.key === 'Enter' && el?.closest('button, a, [role="button"]')) return;
  const sessionId = focusedSessionId(useStore.getState());
  const verdict = routeAskKey([...cards], {
    key: e.key,
    repeat: e.repeat,
    sessionId,
    pending: sessionId === null ? [] : waitingRequestIds(sessionId),
    changedAt: Math.max(requestsChangedAt(), focusedAt),
    now: Date.now(),
  });
  if (verdict === null) return;
  e.preventDefault();
  e.stopPropagation();
  verdict.run?.();
}

const onFocus = () => {
  focusedAt = Date.now();
};

export function registerAskCard(card: AskKeyCard): () => void {
  if (cards.size === 0) {
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('focus', onFocus);
  }
  cards.add(card);
  notify();
  return () => {
    cards.delete(card);
    if (cards.size === 0) {
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('focus', onFocus);
    }
    notify();
  };
}

/** True when this request is the only one waiting in its session, so its keys work. */
export function askKeysWork(sessionId: string): boolean {
  return waitingCount([...cards].filter((c) => c.sessionId === sessionId), waitingRequestIds(sessionId)) <= 1;
}

export function subscribeAskKeys(listener: () => void): () => void {
  listeners.add(listener);
  const off = subscribeRequestReplies(listener);
  return () => {
    listeners.delete(listener);
    off();
  };
}
