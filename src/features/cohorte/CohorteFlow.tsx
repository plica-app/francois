// The ticket's way from Ticket to Merge, one line per step on a spine. Only the line in hand
// opens (and the line Cohorte pins its ask to).

import type { CohortePullRequest, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { useCohorteStore } from '../../lib/cohorteStore';
import { StateIcon } from '../../ui/StateIcon';
import { actionsLine } from './cohorte-actions';
import { showsDecisionBox } from './cohorte-decisions';
import { askLine, isLostLine, LINE_NAMES, lineFigure, lineGlyph, lineWords, STATE_LABELS } from './cohorte-flow';
import CohorteActions from './CohorteActions';
import CohorteAnswer from './CohorteAnswer';
import CohorteAskBlock from './CohorteAskBlock';
import CohorteDecisions from './CohorteDecisions';
import './cohorte-detail.css';
import './cohorte-terminal.css';

/** Frame 92: the pull request, and *Merge…* at its foot when nothing is asked. */
function PullRequest({ detail, pr }: { detail: CohorteTicketDetail; pr: CohortePullRequest }) {
  return (
    <div className="cohorte-pr-block">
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
      {!detail.ask && <CohorteDecisions detail={detail} tone="neutral" />}
    </div>
  );
}

export default function CohorteFlow({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  const askAt = askLine(detail);
  const snapshot = useCohorteStore((s) => s.snapshot);
  const actionsAt = actionsLine(detail, snapshot);
  // Cohorte does not always say which line is in hand: the actions then follow the flow.
  const unplaced = !detail.flow.some((l) => l.id === actionsAt);
  // With no ask and no pull request block, the terminal and the decisions sit in the line in hand,
  // else above the flow (FR-7).
  const inPr = detail.current === 'merge' && !!detail.pr;
  const error = useCohorteStore((s) => s.decideError);
  const boxed = showsDecisionBox(detail, error, inPr);
  const boxLine = boxed && detail.flow.some((l) => l.id === detail.current) ? detail.current : null;
  const box = (
    <div className="cohorte-decide-box">
      <CohorteDecisions detail={detail} tone="neutral" />
    </div>
  );
  return (
    <>
      {detail.ask && askAt === null && (
        <div className="cohorte-flow__above">
          <CohorteAskBlock detail={detail} ask={detail.ask} />
        </div>
      )}
      {/* The ticket moved on: a refused answer's words and reason stay in view. */}
      {!detail.ask && (
        <div className="cohorte-flow__orphan">
          <CohorteAnswer detail={detail} />
        </div>
      )}
      {boxed && boxLine === null && <div className="cohorte-flow__above">{box}</div>}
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
                <CohorteAskBlock detail={detail} ask={detail.ask} />
              ) : (
                current && line.id === 'merge' && detail.pr && <PullRequest detail={detail} pr={detail.pr} />
              )}
              {boxLine === line.id && box}
              {line.id === actionsAt && <CohorteActions detail={detail} />}
            </li>
          );
        })}
      </ol>
      {unplaced && <CohorteActions detail={detail} />}
    </>
  );
}
