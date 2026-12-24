// PLIC-31 V6-1 — the ONE key listener of the approval zone. The zone shows one request at a time, so a
// key can only be meant for that one; whether it does something is the gate's to say (ask-gate), which
// the zone asks as it would for a click. Decided here, once per press:
//
//   - the zone is on screen: else the key goes on its way;
//   - the zone has the focus — a click in it, *Review*, Tab: nobody types an answer by chance (V10-1);
//   - a fresh press, not a key held down;
//   - no text field, editor or terminal under the caret.
//
// While a request waits, its digits are not shortcuts of the app either: pressed elsewhere they do
// nothing at all. A press meant for something else starts the wait of the request again.

import { isTypingTarget } from './typing-target';

export interface AskKeyZone {
  inSight: () => boolean;
  /** What `key` does; null when it is none of its keys. */
  act: (key: string) => (() => void) | null;
  /** The request has to be on screen for the whole wait again. */
  restart: () => void;
}

export interface AskPress {
  key: string;
  repeat: boolean;
  /** With ⌘, Ctrl or Alt, or while a letter is being composed. */
  modified: boolean;
  /** The focus is in the zone. */
  inZone: boolean;
  /** A text field, an editor or a terminal has the caret. */
  typing: boolean;
  /** A button or a link has the focus: it answers ⏎ and Space by itself. */
  onButton: boolean;
}

export interface AskVerdict {
  /** The key goes no further. */
  taken: boolean;
  run: (() => void) | null;
  /** It was meant for something else, or came to nothing. */
  restart: boolean;
}

const PASS: AskVerdict = { taken: false, run: null, restart: false };
/** They say nothing by themselves; Tab is also the way into the zone. */
const SILENT = new Set(['Tab', 'Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock']);

export function routeAskKey(zone: AskKeyZone | null, press: AskPress): AskVerdict {
  if (zone === null || !zone.inSight()) return PASS;
  const { key, repeat, modified, inZone, typing, onButton } = press;
  const plain = !modified && !typing;
  if (!inZone) {
    const digit = plain && key !== 'Enter' && zone.act(key) !== null;
    return { taken: digit, run: null, restart: !SILENT.has(key) };
  }
  if (!plain) return PASS;
  if (onButton && (key === 'Enter' || key === ' ')) return { ...PASS, restart: repeat };
  const run = zone.act(key);
  // Letters typed at the zone were meant for a text; what moves around in it is not.
  if (run === null) return { ...PASS, restart: key.length === 1 && key !== ' ' };
  return { taken: true, run: repeat ? null : run, restart: repeat };
}

/** The focus is in the approval zone: its keys are heard. */
export function zoneHasFocus(): boolean {
  return document.activeElement?.closest('.ask-zone') != null;
}

// ---------- the listener ----------

/** The zone there is; the last one, for the moment two of them overlap while one replaces the other. */
const zones: AskKeyZone[] = [];

function onKey(e: KeyboardEvent): void {
  const zone = zones[zones.length - 1] ?? null;
  const el = document.activeElement as HTMLElement | null;
  const verdict = routeAskKey(zone, {
    key: e.key,
    repeat: e.repeat,
    modified: e.metaKey || e.ctrlKey || e.altKey || e.isComposing,
    inZone: zoneHasFocus(),
    typing: isTypingTarget(el),
    onButton: el?.closest('button, a, [role="button"]') != null,
  });
  if (verdict.restart) zone?.restart();
  if (!verdict.taken) return;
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
