// *Start the run*, *Pause*, *Keep going* and *Stop* on the right of the epic's *Order* heading
// (Figma 93). *Start the run* and *Stop* are confirmed in place (FR-7). No shortcut sends any.

import { useCallback, useEffect, useRef } from 'react';
import type { CohorteEpicAction, CohorteEpicDetail } from '../../../contract/cohorte-tickets';
import { actOnEpic, askConfirm, cancelConfirm, epicKey, useCohorteEpicStore } from '../../lib/cohorteEpicStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button, type ButtonKind } from '../../ui/Button';
import { confirmationFocus } from './cohorte-actions';
import { confirmClick, EPIC_ACTION_LABELS, type EpicActionsBlock } from './cohorte-epic';
import './cohorte-epic.css';

export default function CohorteEpicActions({ detail, block }: { detail: CohorteEpicDetail; block: EpicActionsBlock }) {
  const acting = useCohorteEpicStore((s) => s.acting[epicKey(detail)]);
  const root = useRef<HTMLDivElement>(null);
  const confirming = block.kind === 'confirm' ? block.action : null;
  const asked = useRef<string | null>(null);

  // *Cancel* takes the focus when a confirmation opens, its opening button gets it back.
  useEffect(() => {
    if (confirming === asked.current) return;
    const opener = asked.current;
    asked.current = confirming;
    const target = confirmationFocus(confirming !== null, !!acting);
    const selector = target === 'cancel' ? '[data-epic-cancel]' : `[data-epic-action="${opener}"]`;
    const button = target === 'block' ? null : root.current?.querySelector<HTMLButtonElement>(selector);
    (button ?? root.current)?.focus();
  }, [confirming, acting]);

  const close = useCallback(() => cancelConfirm(), []);
  useDismiss(root, { onEscape: close, enabled: confirming !== null });

  const button = (action: CohorteEpicAction, onClick: (event: { detail: number }) => void, label = EPIC_ACTION_LABELS[action]) => {
    const variant: ButtonKind = action === 'stop' ? 'danger' : 'secondary';
    return (
      <Button key={action} size="sm" variant={variant} data-epic-action={action} busy={acting === action} disabled={!!acting} onClick={onClick}>
        {label}
      </Button>
    );
  };
  const send = (action: CohorteEpicAction) => void actOnEpic(detail, action);

  return (
    <div ref={root} className="cohorte-epic__actions" tabIndex={-1}>
      {block.kind === 'confirm' ? (
        <div className="cohorte-epic__confirm" role="group" aria-label={`Confirm ${block.action}`}>
          <span className="cohorte-epic__question">{block.text}</span>
          <Button size="sm" variant="ghost" data-epic-cancel onClick={close}>
            Cancel
          </Button>
          {button(block.action, confirmClick(() => send(block.action)), block.action === 'stop' ? 'Stop now' : undefined)}
        </div>
      ) : (
        block.buttons.map((a) => button(a, () => (a === 'start' || a === 'stop' ? askConfirm(a) : send(a))))
      )}
    </div>
  );
}
