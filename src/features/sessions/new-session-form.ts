import type { RuntimeModelRef } from '../../../contract/common';
import type { Account } from '../../../contract/multi-account';
import type { SessionProfile } from '../../../contract/session-profiles';
import { wslUncToLinux } from '../../../contract/wsl-filesystem';
import { accountIsRetired, profileIsRetired } from '../../lib/runtimeCapability';

/** Last segment of a POSIX or Windows path. */
export function basename(path: string): string {
  const segments = path.split(/[\\/]/).filter(Boolean);
  return segments[segments.length - 1] ?? path;
}

/**
 * The New task hint under the runtime chips when WSL is chosen. Same rule as the
 * core's `wsl_base_args`: a WSL directory runs in the distro its path names, any
 * other directory in the default one.
 */
export function wslRuntimeHint(cwd: string): string {
  const distro = wslUncToLinux(cwd)?.distro;
  return distro
    ? `WSL directory — claude will run inside ${distro}`
    : 'runs `claude` inside your default WSL distro (wsl.exe translates the directory)';
}

export interface ProfileRuntimeMismatch { reason: string; offerCreatePiCopy: false }

/** Saved Pi selections stay visible until the user explicitly replaces them. */
export function profileRuntimeMismatch(profile: SessionProfile | null, account: Account | null): ProfileRuntimeMismatch | null {
  return profileIsRetired(profile) || accountIsRetired(account)
    ? { reason: 'Pi is unavailable. Choose an available account and profile.', offerCreatePiCopy: false }
    : null;
}

export function modelSelectionMismatch(account: Account | null, _modelId: string, runtimeModel: RuntimeModelRef | undefined): string | null {
  if (accountIsRetired(account)) return 'Pi is unavailable. Choose an available account.';
  if (runtimeModel) return 'Choose an available account and model explicitly.';
  return null;
}
