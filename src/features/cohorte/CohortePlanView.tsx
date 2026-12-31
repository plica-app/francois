// A headed part of a ticket's tab, and the parts of a published plan. An empty part is not drawn,
// and every text is Cohorte's Markdown, formatted (CohorteText.tsx).

import type { ReactNode } from 'react';
import type { CohortePlan } from '../../../contract/cohorte-tickets';
import { CohorteText } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';

export function Section({ label, count, children }: { label: string; count?: number; children: ReactNode }) {
  return (
    <section className="cohorte-section">
      <div className="cohorte-section__head">
        <h3 className="cohorte-plan__label">{label}</h3>
        {count !== undefined && <span className="cohorte-section__count">{count}</span>}
      </div>
      {children}
    </section>
  );
}

function Items({ label, items, count }: { label: string; items: string[]; count?: boolean }) {
  if (items.length === 0) return null;
  return (
    <Section label={label} count={count ? items.length : undefined}>
      <ul className="cohorte-plan__list">
        {items.map((item, i) => (
          <li key={i}>
            <CohorteText text={item} />
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** Criteria, tasks per surface, contract, points that clash. */
export function PlanParts({ plan }: { plan: CohortePlan }) {
  return (
    <>
      {plan.criteria.length > 0 && (
        <Section label="Criteria" count={plan.criteria.length}>
          <ul className="cohorte-plan__criteria">
            {plan.criteria.map((c, i) => (
              <li key={i}>
                <span className="cohorte-plan__id">{c.id}</span>
                <CohorteText className="cohorte-plan__text" text={c.text} />
              </li>
            ))}
          </ul>
        </Section>
      )}
      {plan.surfaces.map((s, i) => (
        <Items key={i} label={`Tasks · ${s.key}`} items={s.tasks} />
      ))}
      {!!plan.contract && (
        <Section label="Contract">
          <CohorteText className="cohorte-plan__text" text={plan.contract} />
        </Section>
      )}
      <Items label="Points that clash" items={plan.coherence} />
    </>
  );
}

export function PlanBeside({ plan }: { plan: CohortePlan }) {
  return (
    <>
      <Items label="Open questions" items={plan.questions} count />
      <Items label="Risks" items={plan.risks} />
      <Items label="Taken for granted" items={plan.assumptions} />
    </>
  );
}
