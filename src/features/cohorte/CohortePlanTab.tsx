// The Plan tab (frame 109): the plan, and what asks about it. At checkpoint 1 the field follows the
// plan; when the lead waits, its words and the field come first.

import type { CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import { ANSWER_WORDS } from './cohorte-answer';
import { askTitle, noReasonText, sameAsTitle } from './cohorte-flow';
import CohorteAnswerField from './CohorteAnswer';
import { AskElsewhere, AskQuestions, AskReason } from './CohorteAskBlock';
import CohorteLeadAsk from './CohorteLeadAsk';
import { PlanBeside, PlanParts, Section } from './CohortePlanView';
import { CohorteText } from './CohorteText';
import './cohorte-ticket.css';

function Heading({ detail, ask }: { detail: CohorteTicketDetail; ask: CohorteTicketAsk }) {
  const title = askTitle(ask);
  return (
    <div className="cohorte-why">
      <h3 className="cohorte-why__title">{title}</h3>
      {!!ask.reason && !sameAsTitle(ask.reason, title) && <AskReason kind={ask.kind} text={ask.reason} />}
      {noReasonText(ask).map((text) => (
        <p key={text} className="cohorte-ask__missing">
          {text}
        </p>
      ))}
      {ask.answers.includes('approve') && <p className="cohorte-ask__reason">{ANSWER_WORDS.planIntro}</p>}
      <AskQuestions ask={ask} />
      <AskElsewhere detail={detail} />
    </div>
  );
}

export default function CohortePlanTab({ detail }: { detail: CohorteTicketDetail }) {
  const { plan } = detail;
  const ask = askTab(detail.ask) === 'plan' ? detail.ask : undefined;
  const lead = ask?.kind === 'lead';
  const summary = plan?.summary ? <CohorteText className="cohorte-plan__text" text={plan.summary} /> : null;
  const answerable = (ask?.answers.length ?? 0) > 0;
  // With nothing to answer, refused words are on the Ticket tab (FR-15).
  const field = answerable ? (
    <div className="cohorte-words">
      <div className="cohorte-section__head">
        <h3 className="cohorte-plan__label">{ANSWER_WORDS.field}</h3>
        {ask?.answers.includes('approve') && <span className="cohorte-words__hint">{ANSWER_WORDS.optional}</span>}
      </div>
      <CohorteAnswerField detail={detail} />
    </div>
  ) : null;

  return (
    <div className="cohorte-cols">
      <div className="cohorte-cols__main">
        {ask && <Heading detail={detail} ask={ask} />}
        {lead && ask.lead && <CohorteLeadAsk lead={ask.lead} />}
        {lead && field}
        {ask && !lead && !plan && <p className="cohorte-ask__missing">The plan is not available</p>}
        {summary && (ask && !lead ? summary : <Section label="Summary">{summary}</Section>)}
        {plan && <PlanParts plan={plan} />}
        {!lead && field}
      </div>
      <div className="cohorte-cols__side">{plan && <PlanBeside plan={plan} />}</div>
    </div>
  );
}
