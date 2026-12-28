// The facts beside the flow: the need, the value, the criteria and what Cohorte says of the
// ticket. An unpublished fact is not drawn; a missing need or criteria says so.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { NOT_AVAILABLE, ticketFacts } from './cohorte-flow';
import './cohorte-detail.css';

export default function CohorteFacts({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  const facts = ticketFacts(detail, now);
  return (
    <aside className="cohorte-facts" aria-label="Ticket facts">
      <h3 className="cohorte-facts__label">Need</h3>
      <p className={detail.need ? 'cohorte-facts__text' : 'cohorte-facts__missing'}>{detail.need || NOT_AVAILABLE}</p>
      {!!detail.value && (
        <>
          <h3 className="cohorte-facts__label">Value</h3>
          <p className="cohorte-facts__text">{detail.value}</p>
        </>
      )}
      <h3 className="cohorte-facts__label">
        {detail.criteria.length > 0 ? `Acceptance criteria · ${detail.criteria.length}` : 'Acceptance criteria'}
      </h3>
      {detail.criteria.length > 0 ? (
        <ol className="cohorte-facts__criteria">
          {detail.criteria.map((c, i) => (
            <li key={i}>
              <span className="cohorte-facts__number" aria-hidden>
                {i + 1}
              </span>
              <span>{c}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p className="cohorte-facts__missing">{NOT_AVAILABLE}</p>
      )}
      {facts.length > 0 && (
        <dl className="cohorte-facts__list">
          {facts.map((f) => (
            <div key={f.label} className="cohorte-facts__row">
              <dt>{f.label}</dt>
              <dd className={f.mono ? 'cohorte-facts__mono' : undefined}>{f.value}</dd>
            </div>
          ))}
        </dl>
      )}
    </aside>
  );
}
