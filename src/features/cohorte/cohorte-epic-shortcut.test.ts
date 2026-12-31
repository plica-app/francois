// ⌘⏎ on the epic page (FR-17, FR-18): it opens the question, and never starts a run.
import { describe, expect, it, vi } from 'vitest';
import { onStartChord, startShortcutOffered, type ChordEvent, type ChordPlace } from './cohorte-epic-shortcut';

const press = (over: Partial<ChordEvent> = {}): ChordEvent => ({
  key: 'Enter',
  metaKey: true,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  isComposing: false,
  keyCode: 13,
  repeat: false,
  defaultPrevented: false,
  preventDefault: vi.fn(),
  ...over,
});
const place = (over: Partial<ChordPlace> = {}): ChordPlace => ({
  offered: true,
  onScreen: true,
  focus: 'view',
  inField: false,
  inDialog: false,
  inAskZone: false,
  overlayOpen: false,
  ...over,
});
const fire = (e: ChordEvent, where: ChordPlace) => {
  const open = vi.fn();
  onStartChord(e, where, open);
  return { open, e };
};

describe('when it is offered', () => {
  const block = (buttons: ('start' | 'pause' | 'resume' | 'stop')[]) => ({ kind: 'buttons' as const, buttons, lines: [] });

  it('is for Start the run alone, with nothing in flight', () => {
    expect(startShortcutOffered(block(['start']), false)).toBe(true);
    expect(startShortcutOffered(block(['start']), true)).toBe(false);
    expect(startShortcutOffered(block(['start', 'resume']), false)).toBe(false);
    expect(startShortcutOffered(block(['resume']), false)).toBe(false);
    expect(startShortcutOffered(block([]), false)).toBe(false);
    expect(startShortcutOffered({ kind: 'confirm', action: 'start', text: '?' }, false)).toBe(false);
  });
});

describe('where it is heard', () => {
  it('opens the confirmation on ⌘⏎ and on Ctrl+⏎, from the view or from nowhere', () => {
    for (const [e, where] of [
      [press(), place()],
      [press({ metaKey: false, ctrlKey: true }), place({ focus: 'nowhere' })],
    ] as const) {
      const { open } = fire(e, where);
      expect(open).toHaveBeenCalledTimes(1);
      expect(e.preventDefault).toHaveBeenCalled();
    }
  });

  it.each<[string, Partial<ChordPlace>, Partial<ChordEvent>]>([
    ['not offered', { offered: false }, {}],
    ['the page not on screen', { onScreen: false }, {}],
    ['the focus elsewhere', { focus: 'elsewhere' }, {}],
    ['a field', { inField: true }, {}],
    ['a dialog', { inDialog: true }, {}],
    ['the approval zone', { inAskZone: true }, {}],
    ['the palette or a modal', { overlayOpen: true }, {}],
    ['a repeated key', {}, { repeat: true }],
    ['a composing key', {}, { isComposing: true }],
    ['Enter alone', {}, { metaKey: false }],
    ['with Shift', {}, { shiftKey: true }],
    ['already taken', {}, { defaultPrevented: true }],
  ])('takes nothing: %s', (_case, where, key) => {
    const { open, e } = fire(press(key), place(where));
    expect(open).not.toHaveBeenCalled();
    expect(e.preventDefault).not.toHaveBeenCalled();
  });
});
