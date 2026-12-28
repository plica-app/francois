// The published plan of a ticket at checkpoint 1. An empty part is not drawn, and every text
// is Cohorte's, rendered plain: never Markdown, never a link.

import type { ReactNode } from 'react';
import type { CohortePlan } from '../../../contract/cohorte-tickets';
import './cohorte-detail.css';

function Part({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="cohorte-plan__part">
      <h4 className="cohorte-plan__label">{label}</h4>
      {children}
    </div>
  );
}

function Items({ label, items }: { label: string; items: string[] }) {
  if (items.length === 0) return null;
  return (
    <Part label={label}>
      <ul className="cohorte-plan__list">
        {items.map((item, i) => (
          <li key={i}>{item}</li>
        ))}
      </ul>
    </Part>
  );
}

export default function CohortePlanView({ plan }: { plan: CohortePlan }) {
  return (
    <div className="cohorte-plan">
      {plan.summary !== '' && (
        <Part label="Summary">
          <p className="cohorte-plan__text">{plan.summary}</p>
        </Part>
      )}
      <Items label="Points that clash" items={plan.coherence} />
      {plan.criteria.length > 0 && (
        <Part label={`Criteria · ${plan.criteria.length}`}>
          <ul className="cohorte-plan__criteria">
            {plan.criteria.map((c, i) => (
              <li key={i}>
                <span className="cohorte-plan__id">{c.id}</span>
                <span className="cohorte-plan__text">{c.text}</span>
              </li>
            ))}
          </ul>
        </Part>
      )}
      {!!plan.contract && (
        <Part label="Contract">
          <p className="cohorte-plan__text">{plan.contract}</p>
        </Part>
      )}
      {plan.surfaces.map((s, i) => (
        <Items key={i} label={`Tasks · ${s.key}`} items={s.tasks} />
      ))}
      <Items label="Risks" items={plan.risks} />
      <Items label="Assumptions" items={plan.assumptions} />
      <Items label="Open questions" items={plan.questions} />
    </div>
  );
}
