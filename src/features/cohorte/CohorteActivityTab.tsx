// The Activity tab (frame L106, 534:48711): the live log beside the runs and the review's findings.
// Read-only. The log is followed only while the tab is seen (FR-5).

import { useEffect, useRef, useState } from 'react';
import { CircleDashed } from 'lucide-react';
import type { CohorteRun, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import { followLog, projectMoved } from '../../lib/cohorteLogStore';
import { useCohorteStore } from '../../lib/cohorteStore';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { StateIcon } from '../../ui/StateIcon';
import { ACTIVITY_WORDS, findingsView, runRow, type FindingsSection, type RunGlyph } from './cohorte-activity';
import CohorteLog from './CohorteLog';
import { CohorteParts, CohorteText } from './CohorteText';
import { costText } from './cohorte-flow';
import './cohorte-activity.css';
import './cohorte-detail.css';
import './cohorte-ticket.css';

export default function CohorteActivityTab({ detail }: { detail: CohorteTicketDetail }) {
  const activity = useCohorteChangesStore((s) => s.more?.activity);
  const revision = useCohorteStore((s) => s.snapshot?.projects.find((p) => p.projectId === detail.projectId)?.revision ?? 0);
  const running = activity?.runs.some((r) => r.state === 'running') ?? false;
  const now = useElapsedClock(true, running ? 1000 : 30_000);
  const root = useRef<HTMLDivElement>(null);
  const seen = useSeen(root);
  const { projectId, id } = detail;

  const latestRevision = useRef(revision);
  latestRevision.current = revision;
  useEffect(() => (seen ? followLog({ projectId, id }, latestRevision.current) : undefined), [seen, projectId, id]);
  useEffect(() => projectMoved(revision), [revision]);

  if (!activity) return null;
  return (
    <div ref={root} className="cohorte-activity">
      <div className="cohorte-activity__main">
        <CohorteLog runs={activity.runs} now={now} />
      </div>
      <div className="cohorte-activity__side">
        {activity.runs.length > 0 && <Stages runs={activity.runs} costUsd={detail.costUsd} now={now} />}
        {findingsView(activity).map((s) => (
          <Findings key={s.title} section={s} />
        ))}
        {activity.cut && <p className="cohorte-activity__muted">{ACTIVITY_WORDS.cut}</p>}
      </div>
    </div>
  );
}

/** False while the panel is drawn nowhere: on a narrow screen *Back* hides it without unmounting it. */
function useSeen(ref: React.RefObject<HTMLElement>): boolean {
  const [seen, setSeen] = useState(true);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setSeen(el.offsetWidth > 0));
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return seen;
}

function Glyph({ glyph }: { glyph: RunGlyph }) {
  if (glyph === 'unknown') return <CircleDashed size={16} className="cohorte-activity__dashed" aria-hidden />;
  return <StateIcon kind={glyph} size={16} />;
}

function Stages({ runs, costUsd, now }: { runs: CohorteRun[]; costUsd?: number; now: number }) {
  return (
    <section className="cohorte-section">
      <div className="cohorte-section__head">
        <h3 className="cohorte-plan__label">{ACTIVITY_WORDS.stages}</h3>
        {costUsd !== undefined && <span className="cohorte-activity__total">{costText(costUsd)}</span>}
      </div>
      <ul className="cohorte-activity__runs">
        {runs.map((run) => {
          const row = runRow(run, now);
          return (
            <li key={run.id} className={`cohorte-run cohorte-run--${run.state}`}>
              <Glyph glyph={row.glyph} />
              <div className="cohorte-run__body">
                <div className="cohorte-run__head">
                  <span className="cohorte-run__stage">{run.stage}</span>
                  {!row.wordShown && <span className="sr-only">{row.word}</span>}
                  {!!row.model && <span className="cohorte-run__model">{row.model}</span>}
                  <span className="cohorte-run__figures">{row.figures}</span>
                </div>
                {(row.wordShown || !!row.verdict) && (
                  <p className="cohorte-run__sub">{[row.wordShown ? row.word : null, row.verdict].filter(Boolean).join(' · ')}</p>
                )}
                {!!row.note && (
                  <p className="cohorte-run__sub">
                    <CohorteParts text={row.note} parts={row.noteParts} />
                  </p>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Findings({ section }: { section: FindingsSection }) {
  const open = section.title === ACTIVITY_WORDS.findings;
  return (
    <section className="cohorte-section">
      <div className="cohorte-section__head">
        <h3 className="cohorte-plan__label">{section.title}</h3>
        {!!section.figure && (
          <span className={open ? 'cohorte-activity__count cohorte-activity__count--open' : 'cohorte-activity__count'}>{section.figure}</span>
        )}
      </div>
      {!!section.empty && <p className="cohorte-activity__muted">{section.empty}</p>}
      {section.items.map((f, i) => (
        <div key={i} className="cohorte-finding">
          <CohorteText className="cohorte-finding__problem" text={f.problem} />
          <p className="cohorte-finding__meta">
            <span>{f.severity}</span>
            {!!f.where && <span className="cohorte-finding__where">{f.where}</span>}
          </p>
        </div>
      ))}
    </section>
  );
}
