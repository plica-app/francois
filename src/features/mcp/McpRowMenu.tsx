// Screen 80a, the `···` of a row (mcp-manager FR-27). STUB of FRAN-125: FRAN-126 (MC-8) builds it. The
// props are final. Sign out, Reconnect, Refuse and Remove need no prop: they are `signOutOfMcpServer`,
// `reconnectMcpServer`, `decideMcpServer` and `removeMcpServer` of lib/mcpManagerStore.

import type { McpManagedServer, McpTarget } from '../../../contract/mcp-manager';

export interface McpRowMenuProps {
  target: McpTarget;
  server: McpManagedServer;
  projectName: string;
  onOpenDetails: () => void;
  /** Opens screen 83 on this server; offered with `actions.edit`. */
  onEdit: () => void;
  /** A command failed: the page shows the sentence under the table. Null clears it. */
  onError: (message: string | null) => void;
}

export default function McpRowMenu(_props: McpRowMenuProps): JSX.Element | null {
  return null;
}
