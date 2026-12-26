// What the chosen ticket asks: its title, Cohorte's reason, then the questions or the plan, what
// the lead asks, and at the foot the field for the user's words, then one row: the decisions that
// open a terminal (left) and the answers (right). No Allow or Deny: nothing is granted by a click.

import type { CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { AttentionBlock } from '../../ui/StepRow';
import { ANSWER_WORDS } from './cohorte-answer';
import { askTitle, noReasonText } from './cohorte-flow';
import CohorteAnswer from './CohorteAnswer';
import CohorteDecisions from './CohorteDecisions';
import CohorteLeadAsk from './CohorteLeadAsk';
import CohortePlanView from './CohortePlanView';
import './cohorte-detail.css';

export default function CohorteAskBlock({ detail, ask }: { detail: CohorteTicketDetail; ask: CohorteTicketAsk }) {
  const title = askTitle(ask);
  const { plan } = detail;
  return (
    <AttentionBlock label={title} className={ask.kind === 'failed' || ask.kind === 'lost' ? 'cohorte-ask cohorte-ask--danger' : 'cohorte-ask'}>
      <h3 className="attention-block__title cohorte-ask__title">{title}</h3>
      {!!ask.reason && <p className={ask.kind === 'permission' ? 'cohorte-ask__code' : 'cohorte-ask__reason'}>{ask.reason}</p>}
      {noReasonText(ask).map((text) => (
        <p key={text} className="cohorte-ask__missing">
          {text}
        </p>
      ))}
      {ask.questions.map((q, i) => (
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
      ))}
      {ask.answers.includes('approve') && <p className="cohorte-ask__reason">{ANSWER_WORDS.planIntro}</p>}
      {ask.checkpoint === 1 && (plan ? <CohortePlanView plan={plan} /> : <p className="cohorte-ask__missing">The plan is not available</p>)}
      {ask.lead && <CohorteLeadAsk lead={ask.lead} />}
      <CohorteAnswer detail={detail} decisions={<CohorteDecisions detail={detail} tone={ask.answers.length > 0 ? 'quiet' : 'attention'} />} />
    </AttentionBlock>
  );
}
