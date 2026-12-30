// The ticket's buttons and its terminal. A button of a decision runs it up to Cohorte's
// confirmation, or opens the field of its words; only *Open the terminal* and *Correct…* open one.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { inFlight, takesWords } from '../../lib/cohorte-confirm';
import { decide, openDecisionWords, startDecision, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import type { DecisionButton } from './cohorte-decisions';
import CohorteTerminal from './CohorteTerminal';
import './cohorte-terminal.css';

export function DecisionButtons({ detail, buttons }: { detail: CohorteTicketDetail; buttons: DecisionButton[] }) {
  const key = ticketKey(detail);
  const deciding = useCohorteStore((s) => s.deciding);
  const hand = useCohorteStore((s) => s.hand);
  const acting = useCohorteStore((s) => !!s.acting[key] || s.answers[key]?.status === 'busy' || s.requests[key]?.status === 'busy');
  return buttons.map((b) => (
    <Button
      key={b.decision}
      data-decision={b.decision}
      size="sm"
      variant={b.variant}
      busy={deciding === b.decision || (hand?.phase === 'starting' && hand.decision === b.decision)}
      disabled={deciding !== null || inFlight(hand) || acting}
      onClick={() => {
        if (b.decision === 'answer' || b.decision === 'correct') void decide(b.decision);
        else if (takesWords(b.decision)) openDecisionWords(b.decision);
        else void startDecision(detail, b.decision);
      }}
    >
      {b.label}
    </Button>
  ));
}

/** Keyed by its shell: nothing that changes around it remounts it (FR-13). */
export function DecisionTerminal({ detail }: { detail: CohorteTicketDetail }) {
  const { terminal } = detail;
  if (!terminal) return null;
  return (
    <CohorteTerminal
      key={terminal.shellId}
      terminal={terminal}
      owner={{ kind: 'cohorte', projectId: detail.projectId, ticketId: detail.id }}
    />
  );
}
