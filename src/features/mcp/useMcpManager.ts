// mcp-manager — one target's servers for a component: watches it while mounted, and reads the store.

import { useCallback, useEffect, useState } from 'react';
import type { AppError } from '../../../contract/common';
import type { McpSignIn, McpSnapshot, McpTarget } from '../../../contract/mcp-manager';
import {
  serverKey,
  signInsOf,
  snapshotOf,
  targetKey,
  useMcpManagerStore,
  watchMcp,
  type McpPending,
  type McpSignInRequest,
} from '../../lib/mcpManagerStore';

/** What the store knows of one server beside its snapshot. */
export interface McpServerActivity {
  signIn: McpSignIn | undefined;
  request: McpSignInRequest | undefined;
  pending: McpPending | undefined;
}

/** Reads without watching: window 82 works from any surface, watched or not. */
export function useMcpActivity(target: McpTarget | null): (serverId: string) => McpServerActivity {
  const signIns = useMcpManagerStore((s) => signInsOf(s, target));
  const requests = useMcpManagerStore((s) => s.requests);
  const pending = useMcpManagerStore((s) => s.pending);
  return (serverId) => {
    const key = target ? serverKey(target, serverId) : '';
    return { signIn: signIns[serverId], request: requests[key], pending: pending[key] };
  };
}

export interface McpManager {
  /** The last list, which may be from an earlier visit until the new one arrives; null before the first. */
  snapshot: McpSnapshot | null;
  /** The target itself cannot be read, e.g. its project was removed. */
  error: AppError | null;
  reload: () => void;
}

export function useMcpManager(target: McpTarget | null): McpManager {
  const snapshot = useMcpManagerStore((s) => snapshotOf(s, target));
  const [error, setError] = useState<AppError | null>(null);
  const [attempt, setAttempt] = useState(0);
  const reload = useCallback(() => setAttempt((n) => n + 1), []);
  const key = target ? targetKey(target) : null;

  useEffect(() => {
    setError(null);
    if (!target) return;
    return watchMcp(target, setError);
    // `key` stands for `target`, which callers build on each render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, attempt]);

  return { snapshot, error, reload };
}
