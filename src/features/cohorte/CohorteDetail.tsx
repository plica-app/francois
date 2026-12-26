// The chosen ticket (Figma 85–92): its head, its flow and its facts, or why there is none yet.
// While this is mounted the ticket is read again each time its project changes (FR-3).

import { useEffect, useRef } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { backToTickets, consumeRefocus, consumeReveal, retryTicket, useCohorteStore, watchTicket } from '../../lib/cohorteStore';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { Button } from '../../ui/Button';
import { LoaderPane } from '../../ui/Loaders';
import { Tag } from '../../ui/Tag';
import { costText } from './cohorte-flow';
import CohorteFacts from './CohorteFacts';
import CohorteFlow from './CohorteFlow';
import './cohorte-detail.css';

function Head({ detail }: { detail: CohorteTicketDetail }) {
  const spent = detail.costUsd === undefined ? null : costText(detail.costUsd);
  return (
    <header className="cohorte-detail__head">
      <div className="cohorte-detail__ids">
        <span className="cohorte-detail__id">{detail.id}</span>
        {[detail.kind, detail.priority, detail.size].map((tag, i) => (tag ? <Tag key={i}>{tag}</Tag> : null))}
        <span className="cohorte-detail__branch">{[detail.branch, spent].filter(Boolean).join(' · ')}</span>
      </div>
      <h2 className="cohorte-detail__title">{detail.title}</h2>
    </header>
  );
}

export default function CohorteDetail() {
  const detail = useCohorteStore((s) => s.detail);
  const failed = useCohorteStore((s) => s.failed);
  const atList = useCohorteStore((s) => s.atList);
  const reveal = useCohorteStore((s) => s.reveal);
  const refocus = useCohorteStore((s) => s.refocus);
  const root = useRef<HTMLElement>(null);
  const back = useRef<HTMLDivElement>(null);
  const running = detail?.flow.some((l) => l.state === 'running') ?? false;
  const now = useElapsedClock(true, running ? 1000 : 30_000);

  useEffect(() => watchTicket(), []);

  // On a narrow screen the chosen row is gone: the focus follows to *Back*, which is only drawn
  // there (`offsetParent` is null while it is not).
  useEffect(() => {
    const button = back.current?.querySelector('button');
    if (!atList && button && button.offsetParent !== null) button.focus();
  }, [atList]);

  // FR-11: only right after a choice, never on a refresh. A choice made on the epic page also
  // hands the focus to the panel.
  useEffect(() => {
    if (!reveal || !detail) return;
    root.current?.querySelector('.cohorte-ask')?.scrollIntoView({ block: 'nearest' });
    if (useCohorteStore.getState().focusPanel) {
      root.current?.querySelector<HTMLElement>('.cohorte-detail__main')?.focus({ preventScroll: true });
    }
    consumeReveal();
  }, [reveal, detail]);

  // After a terminal closes, the focus returns to the decisions, else to the ticket.
  useEffect(() => {
    if (!refocus) return;
    const decision = root.current?.querySelector<HTMLElement>('.cohorte-decisions__row button:not(:disabled)');
    (decision ?? root.current?.querySelector<HTMLElement>('.cohorte-detail__main'))?.focus();
    consumeRefocus();
  }, [refocus]);

  return (
    <section ref={root} className="cohorte-detail" aria-label="Ticket">
      <div ref={back} className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backToTickets}>
          Back to tickets
        </Button>
      </div>
      {detail ? (
        <>
          <div className="cohorte-detail__main" tabIndex={0} role="region" aria-label="Ticket flow">
            {failed && (
              <p className="cohorte-detail__stale" role="status">
                Could not refresh this ticket
              </p>
            )}
            <Head detail={detail} />
            <CohorteFlow detail={detail} now={now} />
          </div>
          <CohorteFacts detail={detail} now={now} />
        </>
      ) : failed ? (
        <div className="cohorte-detail__failed" role="alert">
          <p>Could not read this ticket</p>
          <Button size="sm" onClick={retryTicket}>
            Try again
          </Button>
        </div>
      ) : (
        <LoaderPane label="Reading the ticket" />
      )}
    </section>
  );
}
