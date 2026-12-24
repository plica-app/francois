// PLIC-31 V6-1 — the ONE key listener of the approval zone. The zone shows one request at a time, so a
// key can only be meant for that one; whether it does something is the gate's to say (ask-gate), which
// the zone asks as it would for a click. Decided here, once per press:
//
//   - the zone is on screen: else the key goes on its way;
//   - a fresh press, not a key held down;
//   - no text field, editor or terminal under the caret.
//
// A press the zone knows but does not take is swallowed: it must not move the focus to another pane.

import { useStore } from './store';
import { isTypingTarget } from './typing-target';

export interface AskKeyZone {
  inSight: () => boolean;
  /** What `key` does; null when it is none of its keys. */
  act: (key: string) => (() => void) | null;
}

/** null: not for the zone. `run: null`: taken, and nothing is answered. */
export function routeAskKey(zone: AskKeyZone | null, press: { key: string; repeat: boolean }): { run: (() => void) | null } | null {
  const act = zone?.act(press.key) ?? null;
  if (zone === null || act === null || !zone.inSight()) return null;
  return { run: press.repeat ? null : act };
}

// ---------- the listener ----------

/** The zone there is; the last one, for the moment two of them overlap while one replaces the other. */
const zones: AskKeyZone[] = [];

function onKey(e: KeyboardEvent): void {
  if (e.metaKey || e.ctrlKey || e.altKey || e.isComposing) return;
  const el = document.activeElement as HTMLElement | null;
  if (isTypingTarget(el)) return;
  if (e.key === 'Enter') {
    // A focused button answers ⏎ with its own click, and the roster opens its highlighted row.
    if (el?.closest('button, a, [role="button"]')) return;
    if (useStore.getState().focusedPane !== 'main' && !el?.closest('.ask-zone')) return;
  }
  const verdict = routeAskKey(zones[zones.length - 1] ?? null, { key: e.key, repeat: e.repeat });
  if (verdict === null) return;
  e.preventDefault();
  e.stopPropagation();
  verdict.run?.();
}

export function registerAskZone(zone: AskKeyZone): () => void {
  if (zones.length === 0) window.addEventListener('keydown', onKey, true);
  zones.push(zone);
  return () => {
    zones.splice(zones.indexOf(zone), 1);
    if (zones.length === 0) window.removeEventListener('keydown', onKey, true);
  };
}
