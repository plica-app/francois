// The bar at the foot of an epic's page: the run's line, *Start the run*, *Pause*, *Keep going* and
// *Stop…*, with what Cohorte refused. *Start the run* and *Stop* are confirmed in place. The one
// shortcut only opens the question of *Start the run* (FR-17).

import { useCallback, useEffect, useRef, type KeyboardEvent, type RefObject } from 'react';
import type { CohorteEpicAction, CohorteEpicDetail } from '../../../contract/cohorte-tickets';
import { actOnEpic, askConfirm, cancelConfirm, epicKey, useCohorteEpicStore } from '../../lib/cohorteEpicStore';
import { zoneHasFocus } from '../../lib/ask-keys';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { isTypingTarget } from '../../lib/typing-target';
import { Button, type ButtonKind } from '../../ui/Button';
import { confirmationFocus } from './cohorte-actions';
import { confirmClick, EPIC_ACTION_LABELS, epicActionsBlock, epicFailureText } from './cohorte-epic';
import { onStartChord, startShortcutOffered, type ChordPlace } from './cohorte-epic-shortcut';
import './cohorte-epic.css';
import './cohorte-ticket.css';

const VARIANTS: Record<CohorteEpicAction, ButtonKind> = { start: 'primary', pause: 'secondary', resume: 'secondary', stop: 'danger' };

/** Where a key lands, read from the document at the time it is pressed. */
function chordPlace(page: HTMLElement | null, offered: boolean): ChordPlace {
  const active = document.activeElement as HTMLElement | null;
  const nowhere = active === null || active === document.body;
  return {
    offered,
    onScreen: !!page && page.offsetParent !== null,
    focus: nowhere ? 'nowhere' : active.closest('.cohorte') ? 'view' : 'elsewhere',
    inField: isTypingTarget(active),
    inDialog: !!active?.closest('[role="dialog"], [role="alertdialog"]'),
    inAskZone: zoneHasFocus(),
    overlayOpen: document.querySelector('[aria-modal="true"], [role="dialog"]') !== null,
  };
}

export default function CohorteEpicActions({ detail, page }: { detail: CohorteEpicDetail; page: RefObject<HTMLElement> }) {
  const acting = useCohorteEpicStore((s) => s.acting[epicKey(detail)]);
  const failure = useCohorteEpicStore((s) => s.failures[epicKey(detail)]);
  const confirmingAction = useCohorteEpicStore((s) => s.confirming);
  const block = epicActionsBlock(detail, confirmingAction);
  const offered = startShortcutOffered(block, !!acting);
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

  useEffect(() => {
    if (!offered) return;
    const onKey = (e: globalThis.KeyboardEvent) => onStartChord(e, chordPlace(page.current, true), () => askConfirm('start'));
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [offered, page]);

  const close = useCallback(() => cancelConfirm(), []);
  useDismiss(root, { onEscape: close, enabled: confirming !== null });

  // No shortcut confirms: ⌘⏎ on the confirm button does nothing.
  const noChord = (e: KeyboardEvent) => {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) e.preventDefault();
  };
  const button = (action: CohorteEpicAction, onClick: (event: { detail: number }) => void, confirm = false) => (
    <Button
      key={action}
      size="sm"
      variant={VARIANTS[action]}
      data-epic-action={action}
      shortcut={offered && action === 'start' ? '⌘⏎' : undefined}
      busy={acting === action}
      disabled={!!acting}
      onClick={onClick}
      onKeyDown={confirm ? noChord : undefined}
    >
      {confirm && action === 'stop' ? 'Stop now' : EPIC_ACTION_LABELS[action]}
    </Button>
  );
  const send = (action: CohorteEpicAction) => void actOnEpic(detail, action);
  const line = block.kind === 'buttons' ? block.lines.join(' ') : '';
  // While an action runs, a failure is the previous screen's.
  const said = failure && !acting ? epicFailureText(failure) : null;
  const empty = block.kind === 'buttons' && block.buttons.length === 0 && !line && said === null;

  return (
    <div
      ref={root}
      className={['cohorte-bar', 'cohorte-epic__bar', confirming !== null && 'cohorte-bar--confirm', empty && 'cohorte-bar__row--empty'].filter(Boolean).join(' ')}
      tabIndex={-1}
    >
      {said !== null && (
        <div className="cohorte-bar__said">
          <p className="cohorte-epic__failure" role="alert">
            {said}
          </p>
        </div>
      )}
      {block.kind === 'confirm' ? (
        <div className="cohorte-bar__row" role="group" aria-label={`Confirm ${block.action}`}>
          <span className="cohorte-epic__question">{block.text}</span>
          <div className="cohorte-bar__group cohorte-bar__group--end">
            <Button size="sm" variant="ghost" data-epic-cancel onClick={close}>
              Cancel
            </Button>
            {button(
              block.action,
              confirmClick(() => send(block.action)),
              true,
            )}
          </div>
        </div>
      ) : (
        <div className="cohorte-bar__row">
          {!!line && <p className="cohorte-epic__line">{line}</p>}
          <div className="cohorte-bar__group cohorte-bar__group--end">
            {block.buttons.map((a) => button(a, () => (a === 'start' || a === 'stop' ? askConfirm(a) : send(a))))}
          </div>
        </div>
      )}
    </div>
  );
}
