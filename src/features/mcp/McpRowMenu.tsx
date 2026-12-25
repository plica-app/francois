// Screen 80a, the `···` of a row (mcp-manager FR-27; Figma 499:64187). What it offers is decided in
// server-page.ts. Arrows move, Enter picks, Esc closes and gives the focus back.
//
// The table clips what leaves its frame, so the list is placed against the window, and closes when
// something scrolls under it.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from 'react';
import type { Result } from '../../../contract/common';
import type { McpManagedServer, McpSnapshot, McpTarget } from '../../../contract/mcp-manager';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { decideMcpServer, reconnectMcpServer, signOutOfMcpServer } from '../../lib/mcpManagerStore';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import RemoveServerDialog from './RemoveServerDialog';
import { rowMenuItems, type McpMenuAction } from './server-page';
import { useMcpActivity } from './useMcpManager';
import './server-page.css';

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

const GAP = 4;

export default function McpRowMenu({ target, server, projectName, onOpenDetails, onEdit, onError }: McpRowMenuProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [place, setPlace] = useState<CSSProperties>({});
  const ref = useRef<HTMLSpanElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const busy = useMcpActivity(target)(server.id).pending !== undefined;

  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    if (refocus) ref.current?.querySelector('button')?.focus();
  }, []);
  useDismiss(ref, { enabled: open, onEscape: () => close(true), onOutsideClick: () => close(false) });

  useLayoutEffect(() => {
    const button = ref.current?.querySelector('button')?.getBoundingClientRect();
    if (!open || !button || !list.current) return;
    const height = list.current.offsetHeight;
    const below = button.bottom + GAP + height <= window.innerHeight;
    setPlace({ top: below ? button.bottom + GAP : Math.max(GAP, button.top - GAP - height), right: document.documentElement.clientWidth - button.right });
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const away = () => close(false);
    window.addEventListener('scroll', away, true);
    window.addEventListener('resize', away);
    return () => {
      window.removeEventListener('scroll', away, true);
      window.removeEventListener('resize', away);
    };
  }, [open, close]);

  const move = (e: KeyboardEvent<HTMLElement>) => {
    const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not([disabled])')];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    items[(to + items.length) % items.length]?.focus();
  };

  const run = (call: Promise<Result<McpSnapshot> | null>) => {
    onError(null);
    void call.then((res) => {
      if (res && !res.ok) onError(res.error.message);
    });
  };
  const pick = (action: McpMenuAction) => {
    // Before anything opens: a window gives the focus back to what had it.
    close(true);
    switch (action) {
      case 'details':
        return onOpenDetails();
      case 'edit':
        return onEdit();
      case 'reconnect':
        return run(reconnectMcpServer(target, server.id));
      case 'signOut':
        return run(signOutOfMcpServer(target, server.id));
      case 'refuse':
        return run(decideMcpServer(target, server.id, 'refuse'));
      case 'remove':
        return setRemoving(true);
    }
  };

  const label = `More for ${server.name}`;
  return (
    <span ref={ref} className="mcp-menu">
      <IconButton size={24} title={label} aria-haspopup="menu" aria-expanded={open} on={open} onClick={() => setOpen((o) => !o)}>
        <Icon name="dots" size={14} />
      </IconButton>
      {open && (
        <div
          ref={list}
          role="menu"
          aria-label={label}
          className="mcp-menu__list"
          style={place}
          onKeyDown={move}
          onBlur={(e) => {
            if (!ref.current?.contains(e.relatedTarget as Node | null)) close(false);
          }}
        >
          {rowMenuItems(server).map((item) => (
            <button
              key={item.action}
              type="button"
              role="menuitem"
              tabIndex={-1}
              autoFocus={item.action === 'details'}
              disabled={busy && item.action !== 'details' && item.action !== 'edit'}
              className={item.danger ? 'mcp-menu__item mcp-menu__item--danger' : 'mcp-menu__item'}
              onMouseEnter={(e) => e.currentTarget.focus()}
              onClick={() => pick(item.action)}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
      {removing && <RemoveServerDialog target={target} server={server} projectName={projectName} onClose={() => setRemoving(false)} />}
    </span>
  );
}
