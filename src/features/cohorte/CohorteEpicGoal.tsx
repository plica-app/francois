// The *Goal* tab of an epic (frame 113): the goal and its value, the record beside them. What Cohorte
// does not give is not drawn; the goal and its value are formatted.

import type { CohorteEpicDetail } from '../../../contract/cohorte-tickets';
import { EPIC_WORDS, epicRecord } from './cohorte-epic';
import { Section } from './CohortePlanView';
import { CohorteText } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';

export default function CohorteEpicGoal({ detail, now }: { detail: CohorteEpicDetail; now: number }) {
  const { goal, value } = detail;
  return (
    <div className="cohorte-cols">
      <div className="cohorte-cols__main">
        {!!goal && (
          <Section label="Goal">
            <CohorteText className="cohorte-plan__text" text={goal} />
          </Section>
        )}
        {!!value && (
          <Section label="Value">
            <CohorteText className="cohorte-plan__text" text={value} />
          </Section>
        )}
        {!goal && !value && <p className="cohorte-ask__missing">{EPIC_WORDS.nothingWritten}</p>}
      </div>
      <div className="cohorte-cols__side">
        <Section label="Record">
          <dl className="cohorte-facts__list">
            {epicRecord(detail, now).map((f) => (
              <div key={f.label} className="cohorte-facts__row">
                <dt>{f.label}</dt>
                <dd>{f.value}</dd>
              </div>
            ))}
          </dl>
        </Section>
      </div>
    </div>
  );
}
