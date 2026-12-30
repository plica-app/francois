// *Repair* in the bar (FR-13, SEC-2): two clicks on a visible button, confirmed in place. No key
// chord starts one; Escape and a click elsewhere cancel.

import { useCallback, useEffect, useRef, type ReactNode } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { inFlight } from '../../lib/cohorte-confirm';
import { useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import { askRepair, cancelRepair, repairTicket, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button } from '../../ui/Button';
import { repairBar, repairVariant } from './cohorte-bar';
import './cohorte-actions.css';

export const REPAIR_WORDS = {
  repair: 'Repair',
  confirm: 'Repair the pull request? Cohorte starts agents, which costs money, and may push to it.',
} as const;

/** `null` when there is nothing to offer. */
export function useRepairButton(detail: CohorteTicketDetail, beside: { main: boolean; answers: boolean }): ReactNode {
  const key = ticketKey(detail);
  const red = useCohorteChangesStore((s) => s.more?.red);
  const asked = useCohorteStore((s) => s.repairAsked);
  const acting = useCohorteStore((s) => s.acting[key]);
  const answering = useCohorteStore((s) => s.answers[key]?.status === 'busy');
  const handBusy = useCohorteStore((s) => inFlight(s.hand));
  // `red` is from before until the detailed read lands: it may offer a repair just accepted.
  const reading = useCohorteChangesStore((s) => s.reading);
  const step = repairBar(red, asked);
  const open = step === 'confirm';
  const root = useRef<HTMLDivElement>(null);
  const wasOpen = useRef(false);

  // *Cancel* takes the focus when the confirmation opens, *Repair* gets it back when it closes.
  useEffect(() => {
    if (open === wasOpen.current) return;
    wasOpen.current = open;
    const button = root.current?.querySelector<HTMLButtonElement>('.btn:not(:disabled)');
    // A click elsewhere keeps the focus it took; the removed buttons leave it on the body.
    const held = document.activeElement === document.body || !!root.current?.contains(document.activeElement);
    if (open) button?.focus();
    else if (held) (button ?? root.current)?.focus();
  }, [open, acting]);

  const close = useCallback(() => cancelRepair(), []);
  useDismiss(root, { onEscape: close, onOutsideClick: close, enabled: open });

  if (step === null || !red) return null;
  const variant = repairVariant(beside.main, beside.answers);
  return (
    <div ref={root} className="cohorte-actions" tabIndex={-1}>
      {open ? (
        <span className="cohorte-actions__group" role="group" aria-label="Confirm repair">
          <span className="cohorte-actions__confirm">{REPAIR_WORDS.confirm}</span>
          <Button size="sm" variant="ghost" onClick={close}>
            Cancel
          </Button>
          <Button size="sm" variant={variant} disabled={reading} onClick={() => void repairTicket(detail, red.pr)}>
            {REPAIR_WORDS.repair}
          </Button>
        </span>
      ) : (
        <Button size="sm" variant={variant} busy={acting === 'repair'} disabled={!!acting || answering || handBusy || reading} onClick={() => askRepair(red.pr)}>
          {REPAIR_WORDS.repair}
        </Button>
      )}
    </div>
  );
}
