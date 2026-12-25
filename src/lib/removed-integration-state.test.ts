// The Cohorte integration was removed (specs/remove-cohorte-integration.md §4). Older
// builds persisted window state shaped for it — `cohorte:<root>[/<ticket>]` main tabs,
// a `cohorte` session-panel tab, a `cohorte` Settings page and `francois.cohorte.*`
// prefs — and loading it must fall back to the defaults, never strand a pane.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mainPaneBranch } from '../app/appShell';
import { isProjectPage, resolveSettingsPage, type SettingsPage } from '../app/settings/settings-nav';
import type { MainTab } from './agentTabStore';
import { clampToPaneTab, parseSplitState, SPLIT_STORAGE_KEY } from './layoutStore';
import { parseSessionPanelTab, SESSION_PANEL_TABS } from './sessionPanelStore';

const STALE_TAB = 'cohorte:/repo/orbit/T-42';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.resetModules();
});

describe('window state saved for the removed integration falls back to the defaults', () => {
  it('a persisted `cohorte` panel tab reads as Changes', () => {
    expect(SESSION_PANEL_TABS).not.toContain('cohorte');
    expect(parseSessionPanelTab('cohorte')).toBe('changes');
  });

  it('a persisted `cohorte:` main tab shows SESSION, in the single pane and in a split', () => {
    const stale = STALE_TAB as MainTab;
    expect(mainPaneBranch(stale)).toBe('session');
    expect(clampToPaneTab(stale)).toBe('session');
    const raw = JSON.stringify({ extraPanes: [{ kind: 'session', sessionId: 's1', tab: STALE_TAB }], focusedPaneIndex: 1 });
    expect(parseSplitState(raw).extraPanes).toEqual([{ kind: 'session', sessionId: 's1', tab: 'session' }]);
  });

  it('a lingering `cohorte` Settings page resolves to General', () => {
    const stale = 'cohorte' as SettingsPage;
    const projects = { projectsOpen: true, accountsOpen: false };
    expect(isProjectPage(stale)).toBe(false);
    expect(resolveSettingsPage(projects, projects, stale)).toBe('general');
  });

  it('boots the store from an older build’s storage, the old prefs ignored', async () => {
    const stored: Record<string, string> = {
      'francois.cohorte.showPanelTab': '1',
      'francois.cohorte.notifyOnGate': '1',
      'francois.sessionPanelTab': 'cohorte',
      [SPLIT_STORAGE_KEY]: JSON.stringify({ extraPanes: [{ sessionId: 's1', tab: STALE_TAB }], focusedPaneIndex: 0 }),
    };
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => (k in stored ? stored[k] : null),
      setItem: (k: string, v: string) => {
        stored[k] = v;
      },
      removeItem: (k: string) => {
        delete stored[k];
      },
    });
    const { useStore } = await import('./store');
    const s = useStore.getState();
    expect(s.sessionPanelTab).toBe('changes');
    expect(s.extraPanes).toEqual([{ kind: 'session', sessionId: 's1', tab: 'session' }]);
    expect(s.mainTab.startsWith('cohorte:')).toBe(false);
    expect(Object.keys(s).filter((k) => /cohorte/i.test(k))).toEqual([]);
  });
});
