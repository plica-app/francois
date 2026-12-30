// Where a keystroke is text, not a command. Pure: an element is read through the three members it
// needs, so it is unit-testable without a DOM (app/shortcut-guard.test.ts).

export interface KeyTargetLike {
  tagName: string;
  isContentEditable?: boolean;
  closest(selector: string): unknown;
}

/** Form fields, contenteditable, the terminal. */
export function isTypingTarget(el: KeyTargetLike | null): boolean {
  if (!el) return false;
  if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') return true;
  if (el.isContentEditable) return true;
  return el.closest('.xterm') !== null;
}
