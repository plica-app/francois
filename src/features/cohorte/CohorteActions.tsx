// *Take*, *Pause after this stage*, *Keep going* and *Stop now* in the bar, with their notes and what
// Cohorte answered when it did not go through. A click changes only its button: the state shown is
// Cohorte's (FR-6).

import { useCallback, useEffect, useRef, type ReactNode } from 'react';
import type { CohorteAction, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { inFlight } from '../../lib/cohorte-confirm';
import { actOnTicket, askStop, cancelStop, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button, type ButtonKind } from '../../ui/Button';
import { actionsBlock, confirmationFocus, failureView, WORDS } from './cohorte-actions';
import './cohorte-actions.css';

/**
 * `notes` go above the row, `buttons` in it; either is `null` when there is nothing to draw.
 * `buttons` outlives its last button, so the focus it holds is not dropped (C7); `empty` says so.
 */
export function useTicketActions(detail: CohorteTicketDetail): { notes: ReactNode; buttons: ReactNode; empty: boolean } {
  const key = ticketKey(detail);
  const acting = useCohorteStore((s) => s.acting[key]);
  const failure = useCohorteStore((s) => s.failures[key]);
  const answering = useCohorteStore(
    (s) => s.answers[key]?.status === 'busy' || s.requests[key]?.status === 'busy' || inFlight(s.hand),
  );
  const confirming = useCohorteStore((s) => s.confirming);
  const snapshot = useCohorteStore((s) => s.snapshot);
  const block = actionsBlock(detail, snapshot, confirming);
  // While the action runs, a failure is the previous screen's.
  const shown = !acting && failure ? failureView(failure, detail) : null;
  const root = useRef<HTMLDivElement>(null);
  const open = block?.kind === 'confirm';
  const wasOpen = useRef(false);

  // *Cancel* takes the focus when the confirmation opens, *Stop now* gets it back when it closes.
  useEffect(() => {
    if (open === wasOpen.current) return;
    wasOpen.current = open;
    const target = confirmationFocus(open, !!acting);
    const selector = target === 'cancel' ? '.btn' : '.btn--danger';
    const button = target === 'block' ? null : root.current?.querySelector<HTMLButtonElement>(selector);
    (button ?? root.current)?.focus();
  }, [open, acting]);

  const close = useCallback(() => cancelStop(), []);
  useDismiss(root, { onEscape: close, enabled: open });

  const run = (action: CohorteAction) => void actOnTicket(detail, action);
  const button = (label: string, onClick: () => void, variant: ButtonKind = 'secondary', action?: CohorteAction) => (
    <Button size="sm" variant={variant} busy={action !== undefined && acting === action} disabled={!!acting || answering} onClick={onClick}>
      {label}
    </Button>
  );
  const stopNow = button('Stop now', askStop, 'danger', 'stop');
  const note = (text: string) => <p className="cohorte-actions__note">{text}</p>;

  let buttons: ReactNode = null;
  let text: ReactNode = null;
  switch (block?.kind) {
    case 'take':
      buttons = button('Take', () => run('take'), 'secondary', 'take');
      text = (
        <>
          {note(WORDS.takeNote)}
          {block.unfinished.length > 0 && note(`${WORDS.unfinished} ${block.unfinished.join(', ')}`)}
        </>
      );
      break;
    case 'running':
      buttons = (
        <>
          {block.pause && button('Pause after this stage', () => run('pause'), 'secondary', 'pause')}
          {block.stop && stopNow}
        </>
      );
      text = note(WORDS.runsNote);
      break;
    case 'confirm':
      buttons = (
        <span className="cohorte-actions__group" role="group" aria-label="Confirm stop">
          <span className="cohorte-actions__confirm">{WORDS.confirm}</span>
          {button('Cancel', close, 'ghost')}
          {button('Stop now', () => run('stop'), 'danger', 'stop')}
        </span>
      );
      break;
    case 'pausing':
      buttons = (
        <>
          {block.resume && button('Keep going', () => run('resume'), 'secondary', 'resume')}
          {block.stop && stopNow}
        </>
      );
      text = note(WORDS.pausing);
      break;
    case 'stopping':
      text = note(WORDS.stopping);
      break;
    case 'reason':
      text = note(block.text);
      break;
  }

  let alert: ReactNode = null;
  if (shown?.kind === 'alert') {
    alert = (
      <p className="cohorte-actions__failure" role="alert">
        {shown.title ? `${shown.title} ${shown.text}` : shown.text}
      </p>
    );
  } else if (shown?.kind === 'paused') {
    alert = (
      <p className="cohorte-actions__note" role="status">
        {WORDS.alreadyPaused}
      </p>
    );
  }

  return {
    notes: text || alert ? (
      <>
        {text}
        {alert}
      </>
    ) : null,
    buttons:
      block || shown ? (
        <div ref={root} className="cohorte-actions" tabIndex={-1}>
          {buttons}
        </div>
      ) : null,
    empty: buttons === null,
  };
}
