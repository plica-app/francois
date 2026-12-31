// The chosen epic (frames 112, 113), on the frame of the ticket page: head and tabs at the top, the
// chosen tab scrolling, the bar at the foot. While this is mounted the epic is read again each time
// its project changes.

import { useEffect, useRef } from 'react';
import type { CohorteEpicDetail as Epic } from '../../../contract/cohorte-tickets';
import { backFromEpic, pickEpicTab, retryEpic, useCohorteEpicStore, watchEpic, type CohorteEpicTab } from '../../lib/cohorteEpicStore';
import { useCohorteStore } from '../../lib/cohorteStore';
import { cohorteName } from '../../lib/cohorte-rows';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { Button } from '../../ui/Button';
import { LoaderPane } from '../../ui/Loaders';
import { TabStrip } from '../../ui/TabStrip';
import { Tag } from '../../ui/Tag';
import CohorteEpicActions from './CohorteEpicActions';
import CohorteEpicGoal from './CohorteEpicGoal';
import CohorteEpicTickets from './CohorteEpicTickets';
import { CohorteParts } from './CohorteText';
import { epicHeadFigure, ticketCount } from './cohorte-epic';
import './cohorte-detail.css';
import './cohorte-ticket.css';
import './cohorte-epic.css';

function Page({ detail, failed, page }: { detail: Epic; failed: boolean; page: React.RefObject<HTMLElement> }) {
  const tab = useCohorteEpicStore((s) => s.tab);
  const snapshot = useCohorteStore((s) => s.snapshot);
  const grouped = snapshot?.projects.some((p) => p.projectId === detail.projectId && p.grouped) ?? false;
  const now = useElapsedClock(true, 30_000);
  const count = detail.tickets.length;
  return (
    <>
      <div className="cohorte-ticket__top">
        {failed && (
          <p className="cohorte-detail__stale" role="status">
            Could not refresh this epic
          </p>
        )}
        <header className="cohorte-detail__head">
          <div className="cohorte-detail__ids">
            <span className="cohorte-detail__id truncate" title={detail.id}>
              {cohorteName(detail)}
            </span>
            <Tag>epic</Tag>
            <Tag>{ticketCount(count)}</Tag>
            <span className="cohorte-detail__branch">{epicHeadFigure(detail)}</span>
          </div>
          <h2 className="cohorte-detail__title">
            <CohorteParts text={detail.title} parts={detail.titleParts} />
          </h2>
        </header>
        <TabStrip<CohorteEpicTab>
          idBase="cohorte-epic"
          label="Epic views"
          selected={tab}
          onSelect={pickEpicTab}
          tabs={[
            { id: 'tickets', label: 'Tickets', count, countLabel: ticketCount(count) },
            { id: 'goal', label: 'Goal' },
          ]}
        />
      </div>
      {/* Keyed: a selected tab opens at its top. */}
      <div key={tab} className="cohorte-ticket__content" id="cohorte-epic-panel" role="tabpanel" aria-labelledby={`cohorte-epic-tab-${tab}`} tabIndex={0}>
        {tab === 'goal' ? (
          <CohorteEpicGoal detail={detail} now={now} />
        ) : (
          <CohorteEpicTickets detail={detail} tickets={snapshot?.tickets ?? []} grouped={grouped} now={now} />
        )}
      </div>
      <CohorteEpicActions detail={detail} page={page} />
    </>
  );
}

export default function CohorteEpicDetail() {
  const detail = useCohorteEpicStore((s) => s.detail);
  const failed = useCohorteEpicStore((s) => s.failed);
  const atList = useCohorteEpicStore((s) => s.atList);
  const root = useRef<HTMLElement>(null);
  const back = useRef<HTMLDivElement>(null);

  useEffect(() => watchEpic(), []);

  // On a narrow screen the chosen row is gone: the focus follows to *Back*, which is only drawn
  // there (`offsetParent` is null while it is not).
  useEffect(() => {
    const button = back.current?.querySelector('button');
    if (!atList && button && button.offsetParent !== null) button.focus();
  }, [atList]);

  return (
    <section ref={root} className="cohorte-ticket" aria-label="Epic">
      <div ref={back} className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backFromEpic}>
          Back to tickets
        </Button>
      </div>
      {detail ? (
        <Page detail={detail} failed={failed} page={root} />
      ) : failed ? (
        <div className="cohorte-detail__failed" role="alert">
          <p>Could not read this epic</p>
          <Button size="sm" onClick={retryEpic}>
            Try again
          </Button>
        </div>
      ) : (
        <LoaderPane label="Reading the epic" />
      )}
    </section>
  );
}
