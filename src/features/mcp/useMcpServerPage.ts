// mcp-manager FR-29, FR-30 — what the snapshot does not hold about one server: its tools and the file
// that declares it. Read again when its state changes; an answer that arrives late is dropped.

import { useEffect, useState } from 'react';
import type { McpManagedServer, McpServerPage, McpTarget } from '../../../contract/mcp-manager';
import { mcpServerPage } from '../../lib/mcp-api';
import { serverKey } from '../../lib/mcpManagerStore';
import { useStore } from '../../lib/store';
import { inheritedFile } from './server-page';

export interface McpServerDetails {
  /** The last answer, kept while a newer one is read; null before the first. */
  page: McpServerPage | null;
  error: string | null;
  /** The `.mcp.json` of a parent folder, when that is what declares the server (§7). */
  inherited: string | null;
}

export function useMcpServerPage(target: McpTarget, server: McpManagedServer): McpServerDetails {
  const [page, setPage] = useState<McpServerPage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const root = useStore((s) => (target.kind === 'project' ? s.projects.find((p) => p.id === target.projectId)?.root : undefined));
  const key = serverKey(target, server.id);

  useEffect(() => {
    let late = false;
    mcpServerPage({ target, serverId: server.id }).then(
      (res) => {
        if (late) return;
        if (res.ok) setPage(res.data);
        setError(res.ok ? null : res.error.message);
      },
      () => {
        if (!late) setError('Could not reach the core');
      },
    );
    return () => {
      late = true;
    };
    // `key` stands for `target` and `server.id`; callers build the target on each render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, server.status, server.toolCount, server.scope]);

  return { page, error, inherited: server.scope === 'project' ? inheritedFile(page?.definedIn ?? null, root) : null };
}
