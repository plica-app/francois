// The ticket's way from Ticket to Merge, one line per step on a spine. Only the line in hand
// opens (and the line Cohorte pins its ask to).

import type { CohortePullRequest, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { StateIcon } from '../../ui/StateIcon';
import { actionsLine } from './cohorte-actions';
import { askLine, isLostLine, LINE_NAMES, lineFigure, lineGlyph, lineWords, STATE_LABELS } from './cohorte-flow';
import CohorteActions from './CohorteActions';
import CohorteAskBlock from './CohorteAskBlock';
import './cohorte-detail.css';

function PullRequest({ pr }: { pr: CohortePullRequest }) {
  return (
    <dl className="cohorte-pr">
      <dt>Pull request</dt>
      <dd>#{pr.number}</dd>
      {!!pr.state && (
        <>
          <dt>State</dt>
          <dd>{pr.state}</dd>
        </>
      )}
      {!!pr.checks && (
        <>
          <dt>Checks</dt>
          <dd>{pr.checks}</dd>
        </>
      )}
    </dl>
  );
}

export default function CohorteFlow({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  const askAt = askLine(detail);
  const actionsAt = actionsLine(detail);
  // Cohorte does not always say which line is in hand: the actions then follow the flow.
  const unplaced = !detail.flow.some((l) => l.id === actionsAt);
  return (
    <>
      {detail.ask && askAt === null && (
        <div className="cohorte-flow__above">
          <CohorteAskBlock ask={detail.ask} plan={detail.plan} />
        </div>
      )}
      <ol className="cohorte-flow">
        {detail.flow.map((line) => {
          const current = line.id === detail.current;
          const words = lineWords(line, detail);
          return (
            <li
              key={line.id}
              className={`cohorte-line cohorte-line--${line.state}${current ? ' cohorte-line--current' : ''}${isLostLine(line, detail) ? ' cohorte-line--lost' : ''}`}
              aria-current={current ? 'step' : undefined}
            >
              <StateIcon kind={lineGlyph(line, detail)} size={16} className="cohorte-line__glyph" title={STATE_LABELS[line.state]} />
              <div className="cohorte-line__head">
                <span className="cohorte-line__name">{LINE_NAMES[line.id]}</span>
                <span className="cohorte-line__words truncate" title={words || undefined}>
                  {words}
                </span>
                <span className="cohorte-line__figure">{lineFigure(line, detail, now)}</span>
              </div>
              {detail.ask && askAt === line.id ? (
                <CohorteAskBlock ask={detail.ask} plan={detail.plan} />
              ) : (
                current && line.id === 'merge' && detail.pr && <PullRequest pr={detail.pr} />
              )}
              {line.id === actionsAt && <CohorteActions detail={detail} />}
            </li>
          );
        })}
      </ol>
      {unplaced && <CohorteActions detail={detail} />}
    </>
  );
}
