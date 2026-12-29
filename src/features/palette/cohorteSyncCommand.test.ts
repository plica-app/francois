// *Cohorte: Sync with Jira* (FR-12): enabled like the header's button, opens the view and syncs.
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

import type { PaletteContext } from '../../../contract/command-palette';
import { useCohorteStore } from '../../lib/cohorteStore';
import { useStore } from '../../lib/store';
import { paletteCommands } from './palette';
import { registerBuiltinCommands } from './paletteCommands';

const ctx: PaletteContext = { activeSessionId: null, runningAgentCount: 0 };
const command = () => {
  const found = paletteCommands().find((c) => c.id === 'cohorte-sync');
  if (!found) throw new Error('cohorte-sync not registered');
  return found;
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue({ ok: true, data: [] });
  useStore.setState({ mainTab: 'session', focusedPane: 'sidebar', activeProjectId: null, projects: [] });
  useCohorteStore.setState({ snapshot: null, syncAsking: false, syncError: null });
  registerBuiltinCommands(); // idempotent
});

describe('Cohorte: Sync with Jira', () => {
  it('is disabled while nothing is known', () => {
    expect(command().name).toBe('Cohorte: Sync with Jira');
    expect(command().enabled?.(ctx)).toBe(false);
  });

  it('gives the number of sessions, opens the view and syncs', () => {
    const project = { projectId: 'p1', read: 'ready' as const, revision: 1, source: 1, tracker: 'jira' as const };
    useCohorteStore.setState({
      snapshot: { planned: true, projects: [{ ...project, sync: { state: 'idle' } }], tickets: [], talks: [], epics: [] },
    });
    expect(command().enabled?.(ctx)).toBe(true);
    expect(command().hint?.()).toBe('starts 1 Claude session');
    command().run(ctx);
    expect(useStore.getState().mainTab).toBe('cohorte');
    expect(invoke).toHaveBeenCalledWith('cohorte_sync', {});
  });
});
