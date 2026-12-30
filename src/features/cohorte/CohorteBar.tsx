// The bar at the foot of a ticket (frames 108, 109): what there is to say and the terminal above,
// then one row. Left, the quiet decisions; right, the actions, then the answers or the main decision,
// so that the one filled button is the last.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import type { CohorteTab } from '../../lib/cohorte-tabs';
import { useCohorteStore } from '../../lib/cohorteStore';
import { useAnswerButtons, useAnswerMessages } from './useCohorteAnswer';
import { useQuestionButtons, useQuestionMessages } from './useCohorteQuestion';
import { barDecisions } from './cohorte-bar';
import { DECISIONS_HINT, isLive } from './cohorte-decisions';
import { useTicketActions } from './CohorteActions';
import { DecisionButtons, DecisionTerminal } from './CohorteDecisions';
import { useRepairButton } from './CohorteRepair';
import './cohorte-terminal.css';
import './cohorte-ticket.css';

/** `tab` is `null` while the tabs wait for the detailed read. */
export default function CohorteBar({ detail, tab }: { detail: CohorteTicketDetail; tab: CohorteTab | null }) {
  const { terminal } = detail;
  const ended = useCohorteStore((s) => (terminal ? (s.terminals[terminal.shellId]?.ended ?? false) : false));
  const error = useCohorteStore((s) => s.decideError);
  const { quiet, main } = barDecisions(detail, isLive(terminal, ended));
  const actions = useTicketActions(detail);
  const messages = useAnswerMessages(detail);
  const answers = useAnswerButtons(detail, tab);
  const questionMessages = useQuestionMessages(detail);
  const question = useQuestionButtons(detail, tab);
  const repair = useRepairButton(detail, { main: main.length > 0, answers: !!answers || !!question });
  const hint = quiet.length > 0 || main.length > 0;
  const said = hint || !!messages || !!questionMessages || !!actions.notes || error !== null || !!terminal;
  const row = hint || !!answers || !!question || !!actions.buttons || !!repair;
  if (!said && !row) return null;
  // Only the empty focus holder: the row stays in the tree, out of the layout.
  const bare = !hint && !answers && !question && !repair && actions.empty;

  return (
    <div className="cohorte-bar">
      {said && (
        <div className="cohorte-bar__said">
          {hint && <p className="cohorte-decisions__hint">{DECISIONS_HINT}</p>}
          {messages}
          {questionMessages}
          {actions.notes}
          {error !== null && (
            <p className="cohorte-decisions__error" role="alert">
              {error}
            </p>
          )}
          <DecisionTerminal detail={detail} />
        </div>
      )}
      {row && (
        <div className={bare ? 'cohorte-bar__row cohorte-bar__row--empty' : 'cohorte-bar__row'}>
          {quiet.length > 0 && (
            <div className="cohorte-bar__group">
              <DecisionButtons buttons={quiet} />
            </div>
          )}
          <div className="cohorte-bar__group cohorte-bar__group--end">
            {actions.buttons}
            {answers}
            {question}
            {repair}
            {main.length > 0 && <DecisionButtons buttons={main} />}
          </div>
        </div>
      )}
    </div>
  );
}
