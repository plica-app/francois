// What the chosen ticket asks on the Ticket tab: its title, Cohorte's reason, what it published and
// the field for the user's words. Its buttons are in the bar. A stage's question and an agent's
// permission request are in the Question tab (CohorteQuestionTab.tsx); Francois offers no Allow or
// Deny there either, Cohorte takes that answer only in the terminal that runs the stage.

import type { CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { AttentionBlock } from '../../ui/StepRow';
import { ANSWER_WORDS } from './cohorte-answer';
import { ANSWER_ELSEWHERE, answeredElsewhere } from './cohorte-decisions';
import { askTitle, noReasonText } from './cohorte-flow';
import CohorteAnswerField from './CohorteAnswer';
import { CohorteInline, CohorteText } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';

/** Cohorte's reason. What a permission asks to run is drawn to the character (FR-2). */
export function AskReason({ kind, text }: { kind: CohorteTicketAsk['kind']; text: string }) {
  if (kind === 'permission') return <p className="cohorte-ask__reason">{text}</p>;
  return <CohorteText className="cohorte-ask__reason" text={text} />;
}

/** The options Cohorte publishes with a question, to read only. */
export function AskQuestions({ ask }: { ask: CohorteTicketAsk }) {
  return ask.questions.map((q, i) => (
    <div key={i} className="cohorte-ask__question">
      <CohorteText className="cohorte-ask__reason" text={q.question} />
      {q.options.length > 0 && (
        <ul className="cohorte-ask__options">
          {q.options.map((option, j) => (
            <li key={j}>
              <CohorteInline text={option} />
            </li>
          ))}
        </ul>
      )}
    </div>
  ));
}

/** Where to answer, when it cannot be done from here. */
export function AskElsewhere({ detail }: { detail: CohorteTicketDetail }) {
  return (
    <>
      {detail.ask?.terminalOnly && <p className="cohorte-ask__missing">{ANSWER_WORDS.terminalOnly}</p>}
      {answeredElsewhere(detail) && <p className="cohorte-ask__missing">{ANSWER_ELSEWHERE}</p>}
    </>
  );
}

export default function CohorteAskBlock({ detail, ask }: { detail: CohorteTicketDetail; ask: CohorteTicketAsk }) {
  const title = askTitle(ask);
  return (
    <AttentionBlock label={title} className={ask.kind === 'failed' || ask.kind === 'lost' ? 'cohorte-ask cohorte-ask--danger' : 'cohorte-ask'}>
      <h3 className="attention-block__title cohorte-ask__title">{title}</h3>
      {!!ask.reason && <AskReason kind={ask.kind} text={ask.reason} />}
      {noReasonText(ask).map((text) => (
        <p key={text} className="cohorte-ask__missing">
          {text}
        </p>
      ))}
      <AskQuestions ask={ask} />
      <AskElsewhere detail={detail} />
      <CohorteAnswerField detail={detail} />
    </AttentionBlock>
  );
}
