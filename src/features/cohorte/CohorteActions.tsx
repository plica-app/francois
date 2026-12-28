// *Take*, *Pause after this stage*, *Keep going* and *Stop now* under the line in hand (Figma 86),
// with what Cohorte answered when it did not go through. A click changes only its button: the
// state shown is Cohorte's (FR-6).

import { useCallback, useEffect, useRef } from 'react';
import type { CohorteAction, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { actOnTicket, askStop, cancelStop, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button, type ButtonKind } from '../../ui/Button';
import { actionsBlock, confirmationFocus, failureView, WORDS } from './cohorte-actions';
import './cohorte-actions.css';

export default function CohorteActions({ detail }: { detail: CohorteTicketDetail }) {
  const key = ticketKey(detail);
  const acting = useCohorteStore((s) => s.acting[key]);
  const failure = useCohorteStore((s) => s.failures[key]);
  const answering = useCohorteStore((s) => s.answers[key]?.status === 'busy');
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
    const selector = target === 'cancel' ? '.cohorte-actions__row .btn' : '.cohorte-actions__row .btn--danger';
    const button = target === 'block' ? null : root.current?.querySelector<HTMLButtonElement>(selector);
    (button ?? root.current)?.focus();
  }, [open, acting]);

  const close = useCallback(() => cancelStop(), []);
  useDismiss(root, { onEscape: close, enabled: open });

  if (!block && !shown) return null;

  const run = (action: CohorteAction) => void actOnTicket(detail, action);
  const button = (label: string, onClick: () => void, variant: ButtonKind = 'secondary', action?: CohorteAction) => (
    <Button size="sm" variant={variant} busy={action !== undefined && acting === action} disabled={!!acting || answering} onClick={onClick}>
      {label}
    </Button>
  );
  const stopNow = button('Stop now', askStop, 'danger', 'stop');

  return (
    <div ref={root} className="cohorte-actions" tabIndex={-1}>
      {block?.kind === 'take' && (
        <>
          <div className="cohorte-actions__row">{button('Take', () => run('take'), 'secondary', 'take')}</div>
          <p className="cohorte-actions__note">{WORDS.takeNote}</p>
          {block.unfinished.length > 0 && (
            <p className="cohorte-actions__note">
              {WORDS.unfinished} {block.unfinished.join(', ')}
            </p>
          )}
        </>
      )}
      {block?.kind === 'running' && (
        <>
          <div className="cohorte-actions__row">
            {block.pause && button('Pause after this stage', () => run('pause'), 'secondary', 'pause')}
            {block.stop && stopNow}
          </div>
          <p className="cohorte-actions__note">{WORDS.runsNote}</p>
        </>
      )}
      {block?.kind === 'confirm' && (
        <div className="cohorte-actions__row" role="group" aria-label="Confirm stop">
          <span className="cohorte-actions__confirm">{WORDS.confirm}</span>
          {button('Cancel', close, 'ghost')}
          {button('Stop now', () => run('stop'), 'danger', 'stop')}
        </div>
      )}
      {block?.kind === 'pausing' && (
        <>
          <p className="cohorte-actions__note">{WORDS.pausing}</p>
          <div className="cohorte-actions__row">
            {block.resume && button('Keep going', () => run('resume'), 'secondary', 'resume')}
            {block.stop && stopNow}
          </div>
        </>
      )}
      {block?.kind === 'stopping' && <p className="cohorte-actions__note">{WORDS.stopping}</p>}
      {block?.kind === 'reason' && <p className="cohorte-actions__note">{block.text}</p>}
      {shown?.kind === 'alert' && (
        <p className="cohorte-actions__failure" role="alert">
          {shown.title ? `${shown.title} ${shown.text}` : shown.text}
        </p>
      )}
      {shown?.kind === 'paused' && (
        <p className="cohorte-actions__note" role="status">
          {WORDS.alreadyPaused}
        </p>
      )}
    </div>
  );
}
