// "Project settings" asked from another screen: the project is parked, Settings is opened, and the
// project pages select it once their registry has landed.

import type { ProjectId } from '../../contract/common';
import { useStore } from './store';

let pending: ProjectId | null = null;

export function requestProjectSettings(projectId: ProjectId, open: () => void = () => useStore.getState().setProjectsOpen(true)): void {
  pending = projectId;
  open();
}

/** The parked project, once. */
export function takeProjectSettingsRequest(): ProjectId | null {
  const was = pending;
  pending = null;
  return was;
}
