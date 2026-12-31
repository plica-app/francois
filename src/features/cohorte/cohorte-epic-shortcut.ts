// ⌘⏎ / Ctrl+⏎ on the epic page (FR-17, FR-18). It only ever opens the confirmation of *Start the
// run*: no shortcut starts a run or confirms one.

import { isSendChord } from './cohorte-answer';
import type { EpicActionsBlock } from './cohorte-epic';

/** Shown and taken only when *Start the run* is the bar's one button and nothing is in flight. */
export function startShortcutOffered(block: EpicActionsBlock, acting: boolean): boolean {
  return !acting && block.kind === 'buttons' && block.buttons.length === 1 && block.buttons[0] === 'start';
}

export type ChordEvent = Parameters<typeof isSendChord>[0] & { defaultPrevented: boolean; preventDefault: () => void };

export interface ChordPlace {
  offered: boolean;
  /** The epic page is drawn: not behind the list on a narrow window. */
  onScreen: boolean;
  focus: 'view' | 'nowhere' | 'elsewhere';
  inField: boolean;
  inDialog: boolean;
  inAskZone: boolean;
  /** The palette, a modal or another dialog is open. */
  overlayOpen: boolean;
}

export function onStartChord(e: ChordEvent, place: ChordPlace, open: () => void): void {
  const { offered, onScreen, focus, inField, inDialog, inAskZone, overlayOpen } = place;
  if (e.defaultPrevented || !offered || !onScreen || focus === 'elsewhere') return;
  if (inField || inDialog || inAskZone || overlayOpen || !isSendChord(e)) return;
  e.preventDefault();
  open();
}
