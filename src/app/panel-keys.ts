// When the four panel views (Agents · MCP · Skills · Workflows) own the
// keyboard. Each panel is mounted once and stays mounted while hidden, so every
// one of them has to know whether its keys are live.
//
// FRAN-179: "live" is derived from the view on screen, never from a click that
// marks the panel as focused. The panel host sets the focus back to 'main' on
// every click, and so do the keys 3–6, so such a mark cannot hold.

import { isPaletteOpen } from '../features/palette/palette';
import { useStore, type AppState } from '../lib/store';
import type { PanelTab } from './appShell';
import { isTypingTarget, type KeyLike, type KeyTargetLike } from './shortcut-guard';

/**
 * True while `panel` is the view on screen and the roster does not own the
 * arrows. Reads `mainTab` raw, as App's panel host does: a panel covers the
 * whole main view, split or not, and only one can be shown at a time.
 */
export function isPanelFocused(s: Pick<AppState, 'mainTab' | 'focusedPane'>, panel: PanelTab): boolean {
  return s.mainTab === panel && s.focusedPane !== 'sidebar';
}

export function usePanelFocused(panel: PanelTab): boolean {
  return useStore((s) => isPanelFocused(s, panel));
}

type OverlayState = Pick<
  AppState,
  | 'newSessionOpen'
  | 'newAgentOpen'
  | 'adoptCloudOpen'
  | 'mcpAttachOpen'
  | 'permissionsOpen'
  | 'profilesOpen'
  | 'projectsOpen'
  | 'accountsOpen'
  | 'extensionsOpen'
  | 'updateModalOpen'
  | 'sessionSettingsId'
>;

/** A modal, or the Settings view (its flags are `projectsOpen` / `accountsOpen`), is over the panel. */
export function isOverlayOpen(s: OverlayState): boolean {
  return (
    s.newSessionOpen ||
    s.newAgentOpen ||
    s.adoptCloudOpen ||
    s.mcpAttachOpen ||
    s.permissionsOpen ||
    s.profilesOpen ||
    s.projectsOpen ||
    s.accountsOpen ||
    s.extensionsOpen ||
    s.updateModalOpen ||
    s.sessionSettingsId !== null
  );
}

export type PanelKeyEvent = KeyLike & Pick<KeyboardEvent, 'defaultPrevented'>;

/** True when a panel must ignore this keydown: it is a chord, it is text, or something else owns it. */
export function suppressPanelKey(e: PanelKeyEvent, ctx: { overlayOpen: boolean; target: KeyTargetLike | null }): boolean {
  if (ctx.overlayOpen || e.defaultPrevented) return true;
  if (e.metaKey || e.ctrlKey || e.altKey) return true;
  const { target } = ctx;
  if (!target) return false;
  if (isTypingTarget(target)) return true;
  if (target.closest('[role="dialog"], [role="menu"], [role="listbox"]') !== null) return true;
  // A focused control answers ⏎ with its own click.
  return e.key === 'Enter' && target.closest('button, a[href], [role="button"]') !== null;
}

/** `isPaletteOpen` or `isOverlayOpen`, against the live store. */
export function isCovered(): boolean {
  return isPaletteOpen() || isOverlayOpen(useStore.getState());
}

/** `suppressPanelKey` against the live store and document, for a panel's keydown listener. */
export function panelKeySuppressed(e: KeyboardEvent): boolean {
  return suppressPanelKey(e, {
    overlayOpen: isCovered(),
    target: document.activeElement as HTMLElement | null,
  });
}
