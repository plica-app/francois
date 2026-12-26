// The foot of the ask (or of the pull request) block: the ticket's terminal, then the decisions
// while none runs. A button opens a terminal and decides nothing.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { decide, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import {
  ANSWER_ELSEWHERE,
  answeredElsewhere,
  decisionButtons,
  DECISIONS_HINT,
  type DecisionTone,
  isLive,
} from './cohorte-decisions';
import CohorteTerminal from './CohorteTerminal';
import './cohorte-terminal.css';

export default function CohorteDecisions({ detail, tone }: { detail: CohorteTicketDetail; tone: DecisionTone }) {
  const { terminal } = detail;
  const ended = useCohorteStore((s) => (terminal ? (s.terminals[terminal.shellId]?.ended ?? false) : false));
  const deciding = useCohorteStore((s) => s.deciding);
  const error = useCohorteStore((s) => s.decideError);
  const buttons = isLive(terminal, ended) ? [] : decisionButtons(detail.decisions, tone);
  const elsewhere = answeredElsewhere(detail);
  if (!terminal && buttons.length === 0 && !elsewhere && error === null) return null;

  return (
    <div className={terminal ? 'cohorte-decisions cohorte-decisions--terminal' : 'cohorte-decisions'}>
      {terminal && (
        <CohorteTerminal
          key={terminal.shellId}
          terminal={terminal}
          owner={{ kind: 'cohorte', projectId: detail.projectId, ticketId: detail.id }}
        />
      )}
      {buttons.length > 0 && (
        <>
          <div className="cohorte-decisions__row">
            {buttons.map((b) => (
              <Button
                key={b.decision}
                size="sm"
                variant={b.variant}
                busy={deciding === b.decision}
                disabled={deciding !== null}
                onClick={() => void decide(b.decision)}
              >
                {b.label}
              </Button>
            ))}
          </div>
          <p className="cohorte-decisions__hint">{DECISIONS_HINT}</p>
        </>
      )}
      {error !== null && (
        <p className="cohorte-decisions__error" role="alert">
          {error}
        </p>
      )}
      {elsewhere && <p className="cohorte-decisions__elsewhere">{ANSWER_ELSEWHERE}</p>}
    </div>
  );
}
