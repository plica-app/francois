// The Ticket tab (frame 108): what was asked, and the record beside it. What Cohorte does not
// publish is not drawn. An ask that is not about the plan, a question or a permission sits at the top.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import { useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import { useCohorteStore } from '../../lib/cohorteStore';
import { cohorteNamer } from '../../lib/cohorte-rows';
import CohorteAnswerField from './CohorteAnswer';
import CohorteAskBlock from './CohorteAskBlock';
import { ticketFacts } from './cohorte-flow';
import { Section } from './CohortePlanView';
import { CohorteNotes, CohorteText } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';

export default function CohorteTicketTab({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  const { ask, criteria, feedback } = detail;
  const more = useCohorteChangesStore((s) => s.more);
  const owner = askTab(ask, more);
  // FR-15: words refused on a ticket that moved on have no ask left to sit in.
  const orphan = owner === null || (owner !== 'ticket' && ask?.answers.length === 0);
  const tickets = useCohorteStore((s) => s.snapshot?.tickets);
  const facts = ticketFacts(detail, now, cohorteNamer(tickets?.filter((t) => t.projectId === detail.projectId) ?? []));

  return (
    <div className="cohorte-cols">
      <div className="cohorte-cols__main">
        {ask && owner === 'ticket' && <CohorteAskBlock detail={detail} ask={ask} />}
        {orphan && <CohorteAnswerField detail={detail} />}
        {!!detail.need && (
          <Section label="Need">
            <CohorteText className="cohorte-plan__text" text={detail.need} />
          </Section>
        )}
        {!!detail.value && (
          <Section label="Value">
            <CohorteText className="cohorte-plan__text" text={detail.value} />
          </Section>
        )}
        {criteria.length > 0 && (
          <Section label="Acceptance criteria" count={criteria.length}>
            <ol className="cohorte-facts__criteria">
              {criteria.map((text, i) => (
                <li key={i}>
                  <span className="cohorte-facts__number">{i + 1}</span>
                  <CohorteText className="cohorte-facts__criterion" text={text} />
                </li>
              ))}
            </ol>
          </Section>
        )}
        {!!detail.notes && (
          <Section label="Notes">
            <CohorteNotes text={detail.notes} />
            {detail.notesCut && <p className="cohorte-ask__missing">Shortened. The rest is in Cohorte.</p>}
          </Section>
        )}
        {feedback.length > 0 && (
          <Section label="Your feedback" count={feedback.length}>
            <ul className="cohorte-plan__list">
              {feedback.map((text, i) => (
                <li key={i}>
                  <CohorteText text={text} />
                </li>
              ))}
            </ul>
          </Section>
        )}
      </div>
      <div className="cohorte-cols__side">
        {facts.length > 0 && (
          <Section label="Record">
            <dl className="cohorte-facts__list">
              {facts.map((fact) => (
                <div key={fact.label} className="cohorte-facts__row">
                  <dt>{fact.label}</dt>
                  <dd className={fact.mono ? 'cohorte-facts__mono' : undefined}>{fact.value}</dd>
                </div>
              ))}
            </dl>
          </Section>
        )}
      </div>
    </div>
  );
}
