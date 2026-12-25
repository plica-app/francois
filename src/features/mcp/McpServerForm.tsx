// Screen 83, add or edit a server (mcp-manager FR-52 to FR-55). STUB of FRAN-125: FRAN-127 (MC-9) builds
// it. The props are final, and none of them is tied to Settings: the session's MCP tab opens it too.

import type { McpTarget } from '../../../contract/mcp-manager';
import { Button } from '../../ui/Button';
import { Modal, ModalBody } from '../../ui/Modal';

export type McpServerFormMode = { kind: 'add' } | { kind: 'edit'; serverId: string };

export interface McpServerFormProps {
  target: McpTarget;
  /** For "Only me, in `<project>`"; null for a session without a project. */
  projectName: string | null;
  mode: McpServerFormMode;
  onClose: () => void;
  /** Added or saved, and a sign-in comes next: the caller starts it and opens window 82 in this one's place. */
  onSignIn: (serverId: string, serverName: string) => void;
}

export default function McpServerForm({ mode, onClose }: McpServerFormProps): JSX.Element {
  const title = mode.kind === 'add' ? 'Add an MCP server' : 'Edit this MCP server';
  return (
    <Modal width={440} align="center" closeOnEscape closeOnBackdropClick ariaLabel={title} onClose={onClose}>
      <ModalBody>
        <strong>{title}</strong>
        <span>Not available here yet. In a session, use ⌘K › Attach MCP server.</span>
        <Button onClick={onClose}>Close</Button>
      </ModalBody>
    </Modal>
  );
}
