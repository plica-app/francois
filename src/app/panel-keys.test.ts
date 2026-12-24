// FRAN-179: the panel views' keys must be live once the view is open, however it was opened.
import { beforeEach, describe, expect, it } from 'vitest';
import { useStore } from '../lib/store';
import { buildShortcutActions, PANEL_TABS, type PanelTab, type ShortcutActionsContext } from './appShell';
import { isOverlayOpen, isPanelFocused, suppressPanelKey, type PanelKeyEvent } from './panel-keys';
import type { KeyTargetLike } from './shortcut-guard';

const KEY_OF: Record<PanelTab, string> = { agents: '3', mcp: '4', skills: '5', workflows: '6' };

function press(key: string): void {
  const s = useStore.getState();
  const ctx = {
    getMainTab: () => useStore.getState().mainTab,
    setFocusedPane: s.setFocusedPane,
    setMainTab: s.setMainTab,
  } as unknown as ShortcutActionsContext;
  buildShortcutActions(ctx)[key]!();
}

const live = () => PANEL_TABS.filter((p) => isPanelFocused(useStore.getState(), p));

beforeEach(() => {
  useStore.setState({ mainTab: 'session', focusedPane: 'sidebar', extraPanes: [], focusedPaneIndex: 0 });
});

describe('isPanelFocused', () => {
  it.each(PANEL_TABS)('%s owns the keys once its number key opened it, and it alone', (panel) => {
    press(KEY_OF[panel]);
    expect(live()).toEqual([panel]);
    press(KEY_OF[panel]); // back to the conversation
    expect(live()).toEqual([]);
  });

  it.each(PANEL_TABS)('%s owns the keys after a click in it, which the panel host answers with main', (panel) => {
    useStore.setState({ mainTab: panel });
    useStore.getState().setFocusedPane(panel);
    useStore.getState().setFocusedPane('main');
    expect(live()).toEqual([panel]);
  });

  it('leaves the arrows to the roster while the roster has the focus', () => {
    press('3');
    press('1');
    expect(live()).toEqual([]);
    press('2');
    expect(live()).toEqual(['agents']);
  });

  it('is silent when another view is shown, even with a stale panel focus', () => {
    useStore.setState({ mainTab: 'diff', focusedPane: 'agents' });
    expect(live()).toEqual([]);
  });

  it('split: no panel is live over the panes, and one at most when it covers them', () => {
    useStore.setState({ extraPanes: [{ kind: 'session', sessionId: 's2', tab: 'diff' }], focusedPaneIndex: 1, focusedPane: 'main' });
    expect(live()).toEqual([]);
    useStore.setState({ mainTab: 'agents' }); // the roster strip and the palette set it directly
    expect(live()).toEqual(['agents']);
  });
});

describe('isOverlayOpen', () => {
  it('is false with nothing open', () => {
    expect(isOverlayOpen(useStore.getState())).toBe(false);
  });

  it.each([
    'newSessionOpen',
    'newAgentOpen',
    'adoptCloudOpen',
    'mcpAttachOpen',
    'permissionsOpen',
    'profilesOpen',
    'projectsOpen',
    'accountsOpen',
    'extensionsOpen',
    'updateModalOpen',
  ] as const)('is true under %s', (flag) => {
    expect(isOverlayOpen({ ...useStore.getState(), [flag]: true })).toBe(true);
  });

  it('is true under the session settings sheet', () => {
    expect(isOverlayOpen({ ...useStore.getState(), sessionSettingsId: 's1' })).toBe(true);
  });
});

describe('suppressPanelKey', () => {
  const key = (k: string, over: Partial<PanelKeyEvent> = {}): PanelKeyEvent => ({
    key: k,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    defaultPrevented: false,
    ...over,
  });
  /** An element matched by (or inside) each of the selectors in `inside`. */
  const el = (tagName: string, ...inside: string[]): KeyTargetLike => ({
    tagName,
    closest: (sel) => (sel.split(',').some((s) => inside.includes(s.trim())) ? {} : null),
  });
  const free = { overlayOpen: false, target: null };
  const KEYS = ['ArrowUp', 'ArrowDown', 'Enter', 'x'];

  it('lets the keys through when nothing else wants them', () => {
    for (const k of KEYS) {
      expect(suppressPanelKey(key(k), free)).toBe(false);
      expect(suppressPanelKey(key(k), { ...free, target: el('BODY') })).toBe(false);
    }
  });

  it('is silent while typing, in the terminal included', () => {
    for (const target of [el('INPUT'), el('TEXTAREA'), el('SELECT'), el('DIV', '.xterm'), { ...el('DIV'), isContentEditable: true }])
      for (const k of KEYS) expect(suppressPanelKey(key(k), { ...free, target })).toBe(true);
  });

  it('is silent with a modifier held: ⌘X is a cut, not a stop', () => {
    for (const mod of ['metaKey', 'ctrlKey', 'altKey'] as const) expect(suppressPanelKey(key('x', { [mod]: true }), free)).toBe(true);
  });

  it('is silent under a modal or the palette, and inside a popover', () => {
    for (const k of KEYS) {
      expect(suppressPanelKey(key(k), { ...free, overlayOpen: true })).toBe(true);
      for (const role of ['[role="dialog"]', '[role="menu"]', '[role="listbox"]'])
        expect(suppressPanelKey(key(k), { ...free, target: el('BUTTON', role) })).toBe(true);
    }
  });

  it('skips a key another handler already answered', () => {
    expect(suppressPanelKey(key('ArrowDown', { defaultPrevented: true }), free)).toBe(true);
  });

  it('leaves ⏎ to a focused button, but not the arrows', () => {
    const target = el('BUTTON', 'button');
    expect(suppressPanelKey(key('Enter'), { ...free, target })).toBe(true);
    expect(suppressPanelKey(key('ArrowDown'), { ...free, target })).toBe(false);
  });
});
