// The bar at the foot of a ticket (frames 108, 109): what there is to say and the terminal above,
// then one row. Left, the quiet decisions; right, the actions, then the answers or the main decision,
// so that the one filled button is the last. A decision in hand takes the row's place.

import { useEffect, useRef } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import type { CohorteTab } from '../../lib/cohorte-tabs';
import { takesWords, type DecisionHand } from '../../lib/cohorte-confirm';
import { consumeReturnFocus, useCohorteStore } from '../../lib/cohorteStore';
import { useAnswerButtons, useAnswerMessages } from './useCohorteAnswer';
import { useQuestionButtons, useQuestionMessages } from './useCohorteQuestion';
import { barDecisions } from './cohorte-bar';
import { failureText, isLive } from './cohorte-decisions';
import { useTicketActions } from './CohorteActions';
import { ConfirmView, UnexpectedView, WordsView } from './CohorteConfirm';
import { DecisionButtons, DecisionTerminal } from './CohorteDecisions';
import { useRepairButton } from './CohorteRepair';
import './cohorte-terminal.css';
import './cohorte-ticket.css';

/** What takes the row's place, or `null` while the row stays. */
function HandView({ detail, hand }: { detail: CohorteTicketDetail; hand: DecisionHand }) {
  const words = useCohorteStore((s) => s.decisionWords);
  if (hand.phase === 'confirm' || hand.phase === 'sending') return <ConfirmView hand={hand} />;
  if (hand.phase === 'unexpected') return <UnexpectedView hand={hand} />;
  if (hand.phase === 'failed' || !takesWords(hand.decision)) return null;
  return (
    <WordsView
      detail={detail}
      decision={hand.decision}
      words={words[hand.decision] ?? ''}
      busy={hand.phase === 'starting'}
      failure={hand.phase === 'words' ? hand.failure : undefined}
    />
  );
}

/** Whether the hand replaces the row: all but a failure, and a start from a button still on it. */
function takesRow(hand: DecisionHand | null): boolean {
  if (hand === null || hand.phase === 'failed') return false;
  return hand.phase !== 'starting' || takesWords(hand.decision);
}

/** `tab` is `null` while the tabs wait for the detailed read. */
export default function CohorteBar({ detail, tab }: { detail: CohorteTicketDetail; tab: CohorteTab | null }) {
  const { terminal } = detail;
  const ended = useCohorteStore((s) => (terminal ? (s.terminals[terminal.shellId]?.ended ?? false) : false));
  const error = useCohorteStore((s) => s.decideError);
  const hand = useCohorteStore((s) => s.hand);
  const returnFocus = useCohorteStore((s) => s.returnFocus);
  const { quiet, main } = barDecisions(detail, isLive(terminal, ended));
  const actions = useTicketActions(detail);
  const messages = useAnswerMessages(detail);
  const answers = useAnswerButtons(detail, tab);
  const questionMessages = useQuestionMessages(detail);
  const question = useQuestionButtons(detail, tab);
  const repair = useRepairButton(detail, { main: main.length > 0, answers: !!answers || !!question });
  const root = useRef<HTMLDivElement>(null);
  const replaced = takesRow(hand);

  // After a cancel or a failure the focus returns to the button that opened the step.
  useEffect(() => {
    if (returnFocus === null || replaced) return;
    root.current?.querySelector<HTMLElement>(`[data-decision="${returnFocus}"]`)?.focus();
    consumeReturnFocus();
  }, [returnFocus, replaced]);

  if (replaced && hand) {
    const confirming = hand.phase === 'confirm' || hand.phase === 'sending';
    return (
      <div ref={root} className={confirming ? 'cohorte-bar cohorte-bar--confirm' : 'cohorte-bar'}>
        <HandView detail={detail} hand={hand} />
      </div>
    );
  }

  const failed = hand?.phase === 'failed' ? failureText(hand.failure) : null;
  const decisions = quiet.length > 0 || main.length > 0;
  const said = !!messages || !!questionMessages || !!actions.notes || error !== null || failed !== null || !!terminal;
  const row = decisions || !!answers || !!question || !!actions.buttons || !!repair;
  if (!said && !row) return null;
  // Only the empty focus holder: the row stays in the tree, out of the layout.
  const bare = !decisions && !answers && !question && !repair && actions.empty;

  return (
    <div ref={root} className="cohorte-bar">
      {said && (
        <div className="cohorte-bar__said">
          {messages}
          {questionMessages}
          {actions.notes}
          {failed !== null && (
            <p className="cohorte-decisions__error" role="alert">
              {failed}
            </p>
          )}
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
              <DecisionButtons detail={detail} buttons={quiet} />
            </div>
          )}
          <div className="cohorte-bar__group cohorte-bar__group--end">
            {actions.buttons}
            {answers}
            {question}
            {repair}
            {main.length > 0 && <DecisionButtons detail={detail} buttons={main} />}
          </div>
        </div>
      )}
    </div>
  );
}
