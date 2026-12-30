import { describe, expect, it, vi } from 'vitest';
import { projectPickCohorteFolder } from './api';
import { cohorteFolders } from './cohorte-api';

const invoke = vi.hoisted(() => vi.fn(async (cmd: string) => ({ ok: true, data: cmd === 'cohorte_folders' ? { folders: [] } : null })));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));

describe('Cohorte folder wrappers', () => {
  it('asks for the folders of one project', async () => {
    await expect(cohorteFolders({ projectId: 'p1' })).resolves.toEqual({ ok: true, data: { folders: [] } });
    expect(invoke).toHaveBeenCalledWith('cohorte_folders', { projectId: 'p1' });
  });

  it('opens the folder picker with no payload', async () => {
    await expect(projectPickCohorteFolder()).resolves.toEqual({ ok: true, data: null });
    expect(invoke).toHaveBeenCalledWith('project_pick_cohorte_folder', undefined);
  });
});
