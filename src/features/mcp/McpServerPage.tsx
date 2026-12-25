// Screen 81, one server (mcp-manager FR-29 to FR-33). STUB of FRAN-125: FRAN-126 (MC-8) builds it. The
// props are final. It takes the table's place inside Settings › MCP servers, which goes on watching
// `target`: read the server with `snapshotOf`, and its tools with `mcpServerPage`.

import type { McpTarget } from '../../../contract/mcp-manager';
import { Button } from '../../ui/Button';
import { SettingsHeader } from '../../ui/Settings';

export interface McpServerPageProps {
  target: McpTarget;
  serverId: string;
  projectName: string;
  accountLabel: string;
  onBack: () => void;
  /** Opens screen 83 on this server. */
  onEdit: () => void;
  /** Starts a sign-in and opens window 82, or reopens it on the one in progress. */
  onSignIn: () => void;
  /** Opens window 82c. */
  onSetUpClientId: () => void;
}

export default function McpServerPage({ serverId, projectName, onBack }: McpServerPageProps): JSX.Element {
  return (
    <SettingsHeader
      crumbs={[projectName, 'MCP servers', serverId]}
      title={serverId}
      action={<Button onClick={onBack}>Back</Button>}
    />
  );
}
