// Window 82c, a server that needs a client ID (mcp-manager FR-44). STUB of FRAN-125: FRAN-127 (MC-9)
// builds it. The props are final.

import type { McpTarget } from '../../../contract/mcp-manager';
import { Button } from '../../ui/Button';
import { Modal, ModalBody } from '../../ui/Modal';

export interface ClientIdDialogProps {
  target: McpTarget;
  serverId: string;
  serverName: string;
  onClose: () => void;
  /** The client ID is saved: the caller starts the sign-in and opens window 82 in this one's place. */
  onSignIn: (serverId: string, serverName: string) => void;
}

export default function ClientIdDialog({ serverName, onClose }: ClientIdDialogProps): JSX.Element {
  const title = `${serverName} needs a client ID`;
  return (
    <Modal width={440} align="center" closeOnEscape closeOnBackdropClick ariaLabel={title} onClose={onClose}>
      <ModalBody>
        <strong>{title}</strong>
        <span>This server does not register apps by itself. Entering a client ID is not available yet.</span>
        <Button onClick={onClose}>Close</Button>
      </ModalBody>
    </Modal>
  );
}
