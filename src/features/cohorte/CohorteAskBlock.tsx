// What the chosen ticket asks when it is not about the plan: its title, Cohorte's reason, the
// questions, and the field for the user's words. Its buttons are in the bar. No Allow or Deny:
// nothing is granted by a click.

import type { CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { AttentionBlock } from '../../ui/StepRow';
import { ANSWER_WORDS } from './cohorte-answer';
import { ANSWER_ELSEWHERE, answeredElsewhere } from './cohorte-decisions';
import { askTitle, noReasonText } from './cohorte-flow';
import CohorteAnswerField from './CohorteAnswer';
import './cohorte-detail.css';
import './cohorte-ticket.css';

/** The options Cohorte publishes with a question, to read only. */
export function AskQuestions({ ask }: { ask: CohorteTicketAsk }) {
  return ask.questions.map((q, i) => (
    <div key={i} className="cohorte-ask__question">
      <p className="cohorte-ask__reason">{q.question}</p>
      {q.options.length > 0 && (
        <ul className="cohorte-ask__options">
          {q.options.map((option, j) => (
            <li key={j}>{option}</li>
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
      {!!ask.reason && <p className={ask.kind === 'permission' ? 'cohorte-ask__code' : 'cohorte-ask__reason'}>{ask.reason}</p>}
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
