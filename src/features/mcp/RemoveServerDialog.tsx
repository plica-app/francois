// Screen 81a, removing a server (mcp-manager FR-33; Figma 499:64249). It stays open while the core
// works and when it fails. A server of `.mcp.json` may come from a parent folder: that file is named
// before the button works (§7).

import { useEffect, useId, useRef, useState } from 'react';
import type { McpManagedServer, McpTarget } from '../../../contract/mcp-manager';
import { useMounted } from '../../lib/hooks/useMounted';
import { removeMcpServer } from '../../lib/mcpManagerStore';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import { Modal } from '../../ui/Modal';
import { removeFailure, removeText } from './server-page';
import { useMcpActivity } from './useMcpManager';
import { useMcpServerPage } from './useMcpServerPage';
import './sign-in.css';

export interface RemoveServerDialogProps {
  target: McpTarget;
  server: McpManagedServer;
  projectName: string;
  onClose: () => void;
  /** The server is gone. */
  onRemoved?: () => void;
}

export default function RemoveServerDialog({ target, server, projectName, onClose, onRemoved }: RemoveServerDialogProps): JSX.Element {
  const { page, error: unread, inherited } = useMcpServerPage(target, server);
  const busy = useMcpActivity(target)(server.id).pending !== undefined;
  const [removing, setRemoving] = useState(false);
  const [failure, setFailure] = useState<{ message: string; before: McpManagedServer['status'] } | null>(null);
  const mounted = useMounted();
  const cancel = useRef<HTMLSpanElement>(null);
  const titleId = useId();
  const textId = useId();

  // On Cancel as it opens, and again after a failure: the button that was pressed has lost the focus.
  useEffect(() => {
    cancel.current?.querySelector('button')?.focus();
  }, [failure]);

  const remove = async () => {
    const before = server.status;
    setFailure(null);
    setRemoving(true);
    const res = await removeMcpServer(target, server.id);
    if (!mounted.current) return;
    setRemoving(false);
    if (res?.ok) {
      onClose();
      onRemoved?.();
    } else {
      setFailure({ message: res?.error.message ?? 'Francois is still busy with this server. Try again.', before });
    }
  };
  // Closing would hide how it ends.
  const close = () => {
    if (!removing) onClose();
  };

  const error = failure ? removeFailure(failure.message, server.name, failure.before, server.status) : unread;
  return (
    <Modal width={440} align="center" className="mcp-sign-in" closeOnEscape closeOnBackdropClick ariaLabelledBy={titleId} onClose={close}>
      <div className="mcp-sign-in__body">
        <div className="mcp-sign-in__head">
          <h2 id={titleId} className="mcp-sign-in__title">
            Remove {server.name}?
          </h2>
          <IconButton size={24} title="Close" disabled={removing} onClick={close}>
            <Icon name="x" size={15} />
          </IconButton>
        </div>
        <p id={textId} className="mcp-sign-in__text">
          {removeText(server, projectName, inherited)}
        </p>
        {error && (
          <div className="mcp-sign-in__hint mcp-sign-in__hint--error" role="alert">
            {error}
          </div>
        )}
        <div className="mcp-sign-in__footer">
          <span ref={cancel}>
            <Button variant="ghost" aria-describedby={textId} disabled={removing} onClick={close}>
              Cancel
            </Button>
          </span>
          <Button variant="danger" busy={removing} disabled={busy || (server.scope === 'project' && !page)} onClick={() => void remove()}>
            Remove
          </Button>
        </div>
      </div>
    </Modal>
  );
}
