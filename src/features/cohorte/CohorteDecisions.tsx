// The ticket's terminal and the buttons that open one. A button decides nothing.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { decide, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import type { DecisionButton } from './cohorte-decisions';
import CohorteTerminal from './CohorteTerminal';
import './cohorte-terminal.css';

export function DecisionButtons({ buttons }: { buttons: DecisionButton[] }) {
  const deciding = useCohorteStore((s) => s.deciding);
  return buttons.map((b) => (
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
