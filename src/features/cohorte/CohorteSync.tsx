// The header's sync with the tracker (Figma 534:47766, 534:48293): when it was last done and
// *Sync*, or that it is being read. The words are a live region that takes the focus from the
// button it replaces.

import { useCallback, useLayoutEffect, useRef, useState } from 'react';
import { syncFocus, syncHeader } from '../../lib/cohorte-sync';
import { syncTickets, useCohorteStore } from '../../lib/cohorteStore';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { StateIcon } from '../../ui/StateIcon';
import './cohorte-sync.css';

export default function CohorteSync({ now, narrow }: { now: number; narrow: boolean }) {
  const snapshot = useCohorteStore((s) => s.snapshot);
  const activeProjectId = useStore((s) => s.activeProjectId);
  const projects = useStore((s) => s.projects);
  const name = (id: string) => projects.find((p) => p.id === id)?.name ?? id;
  const header = syncHeader(snapshot, activeProjectId, name, now, narrow);

  const [relay] = useState(syncFocus);
  const text = useRef<HTMLSpanElement>(null);
  const box = useRef<HTMLSpanElement | null>(null);
  // Told of the box's removal before the node leaves the page, while the focus is still in it.
  const holdBox = useCallback(
    (node: HTMLSpanElement | null) => {
      if (!node) relay.leaving(box.current?.contains(document.activeElement) === true);
      box.current = node;
    },
    [relay],
  );
  const reading = header?.state === 'reading';
  useLayoutEffect(() => {
    const to = relay.next(reading, document.activeElement === text.current);
    if (to === 'text') text.current?.focus();
    if (to === 'button') box.current?.querySelector('button')?.focus();
  }, [relay, reading]);

  if (!header) return null;
  const { state, button } = header;
  const textClass = ['cohorte-sync__text', `cohorte-sync__text--${state}`, header.hidden ? 'cohorte-sync__text--hidden' : ''];
  return (
    <span className="cohorte-sync">
      <span ref={text} className={textClass.join(' ').trim()} role="status" tabIndex={-1} title={header.textTooltip}>
        {header.text}
        {reading && <StateIcon kind="running" size={16} />}
      </span>
      {button && (
        <span ref={holdBox} className="cohorte-sync__action">
          <Button variant="ghost" size="sm" title={button.tooltip} onClick={() => void syncTickets(button.request.projectId ?? null)}>
            Sync
          </Button>
        </span>
      )}
    </span>
  );
}
