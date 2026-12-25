// "Account: Personal" (mcp-manager FR-18): the Claude account whose servers and sign-ins the page shows.
// Arrows move, Enter picks, Esc closes and gives the focus back.

import { useRef, useState, type KeyboardEvent } from 'react';
import type { AccountId } from '../../../contract/common';
import type { Account } from '../../../contract/multi-account';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button } from '../../ui/Button';

export interface McpAccountPickerProps {
  /** The Claude accounts. */
  accounts: Account[];
  current: Account;
  onPick: (id: AccountId) => void;
}

export default function McpAccountPicker({ accounts, current, onPick }: McpAccountPickerProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) ref.current?.querySelector('button')?.focus();
  };
  useDismiss(ref, { enabled: open, onEscape: () => close(true), onOutsideClick: () => close(false) });

  const move = (e: KeyboardEvent<HTMLElement>) => {
    const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    items[(to + items.length) % items.length]?.focus();
  };

  return (
    <div ref={ref} className="mcps-account">
      <Button aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <span className="mcps-account__label">Account: {current.label}</span>
      </Button>
      {open && (
        <div
          role="menu"
          aria-label="Claude account"
          className="mcps-account__menu"
          onKeyDown={move}
          onBlur={(e) => {
            if (!ref.current?.contains(e.relatedTarget as Node | null)) close(false);
          }}
        >
          {accounts.map((a) => (
            <button
              key={a.id}
              type="button"
              role="menuitemradio"
              aria-checked={a.id === current.id}
              tabIndex={-1}
              autoFocus={a.id === current.id}
              className={a.id === current.id ? 'mcps-account__item mcps-account__item--current' : 'mcps-account__item'}
              onClick={() => {
                close(true);
                if (a.id !== current.id) onPick(a.id);
              }}
            >
              <span>{a.label}</span>
              {a.email && a.email !== a.label && <span className="mcps-account__email">{a.email}</span>}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
