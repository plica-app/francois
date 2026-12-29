// One Escape, one layer: the roster's listener among the others that hear Escape.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { escapeClosesForm } from '../features/cohorte/cohorte-talk';
import { useDismiss } from './hooks/useDismiss';
import { listenEscape } from './take-escape';

// No DOM here: the hook's effect runs at once.
vi.mock('react', () => ({ useEffect: (effect: () => unknown) => void effect() }));

/** The two nodes these listeners sit on, walked in the DOM's order; `stopPropagation` ends the walk
 *  after the current node, so its other listeners still run. */
function fakeDom() {
  type Listener = (e: KeyboardEvent) => void;
  const listeners = new Map<string, Set<Listener>>();
  const at = (slot: string) => listeners.get(slot) ?? listeners.set(slot, new Set()).get(slot)!;
  const node = (name: string) => {
    const slot = (type: string, capture?: boolean) => at(`${name} ${type} ${capture ? 'capture' : 'bubble'}`);
    return {
      addEventListener: (type: string, l: Listener, capture?: boolean) => void slot(type, capture).add(l),
      removeEventListener: (type: string, l: Listener, capture?: boolean) => void slot(type, capture).delete(l),
    };
  };
  const press = (init: { defaultPrevented?: boolean } = {}) => {
    let stopped = false;
    const e = {
      key: 'Escape',
      metaKey: false,
      ctrlKey: false,
      altKey: false,
      shiftKey: false,
      isComposing: false,
      keyCode: 27,
      defaultPrevented: false,
      ...init,
      preventDefault: () => void (e.defaultPrevented = true),
      stopPropagation: () => void (stopped = true),
    };
    for (const phase of ['window keydown capture', 'document keydown capture', 'document keydown bubble', 'window keydown bubble']) {
      for (const listener of [...at(phase)]) listener(e as unknown as KeyboardEvent);
      if (stopped) break;
    }
  };
  return { window: node('window'), document: node('document'), press };
}

let dom: ReturnType<typeof fakeDom>;
const closeForm = vi.fn();
const act = vi.fn();

beforeEach(() => {
  dom = fakeDom();
  vi.stubGlobal('window', dom.window);
  vi.stubGlobal('document', dom.document);
  // The new ticket form, as `CohorteNewTicket` listens.
  dom.window.addEventListener('keydown', (e) => {
    if (escapeClosesForm(e, { need: '', fieldDrawn: true, overlayOpen: false, target: null, inForm: false })) closeForm();
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('the roster Escape listener', () => {
  it('leaves an Escape the palette took, though the palette is closed by then', () => {
    let paletteOpen = true;
    // As `useAppShortcuts` does it: window capture, added at mount, so before the roster's.
    dom.window.addEventListener(
      'keydown',
      (e) => {
        e.preventDefault();
        e.stopPropagation();
        paletteOpen = false;
      },
      true,
    );
    listenEscape(act, () => paletteOpen);
    dom.press();
    expect(paletteOpen).toBe(false);
    expect(act).not.toHaveBeenCalled();
    expect(closeForm).not.toHaveBeenCalled();
  });

  it('leaves an Escape a popover took (the project scope picker)', () => {
    listenEscape(act, () => false);
    const closePopover = vi.fn();
    useDismiss({ current: null }, { onEscape: closePopover });
    dom.press();
    expect(closePopover).toHaveBeenCalledOnce();
    expect(act).not.toHaveBeenCalled();
    expect(closeForm).not.toHaveBeenCalled();
  });

  it('leaves an Escape a field took with preventDefault alone', () => {
    listenEscape(act, () => false);
    dom.press({ defaultPrevented: true });
    expect(act).not.toHaveBeenCalled();
  });

  it('takes the Escape before the form, which stays open', () => {
    listenEscape(act, () => false);
    dom.press();
    expect(act).toHaveBeenCalledOnce();
    expect(closeForm).not.toHaveBeenCalled();
  });

  it('lets it through while another layer covers the roster', () => {
    listenEscape(act, () => true);
    dom.press();
    expect(act).not.toHaveBeenCalled();
  });

  it('hears nothing once removed', () => {
    listenEscape(act, () => false)();
    dom.press();
    expect(act).not.toHaveBeenCalled();
    expect(closeForm).toHaveBeenCalledOnce();
  });
});
