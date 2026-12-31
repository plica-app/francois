// The *Tickets* tab of an epic (frame 112): the run's figures, its tickets in order and, beside them,
// the facts of the run. The page answers nothing: a ticket is chosen to decide on it.

import type { CohorteEpicDetail, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { chooseTicket } from '../../lib/cohorteStore';
import { StateIcon } from '../../ui/StateIcon';
import { Tag } from '../../ui/Tag';
import { EPIC_WORDS, epicFacts, epicFigures, epicTicketViews } from './cohorte-epic';
import { Section } from './CohortePlanView';
import { CohorteParts } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';
import './cohorte-epic.css';

export interface CohorteEpicTicketsProps {
  detail: CohorteEpicDetail;
  tickets: CohorteTicketRow[];
  /** The project's Cohorte says what each ticket waits for. */
  grouped: boolean;
  now: number;
}

export default function CohorteEpicTickets({ detail, tickets, grouped, now }: CohorteEpicTicketsProps) {
  const figures = epicFigures(detail);
  const facts = epicFacts(detail, now);
  const views = epicTicketViews(detail, tickets, grouped);
  return (
    <div className="cohorte-cols">
      <div className="cohorte-cols__main">
        {figures.length > 0 && (
          <dl className="cohorte-epic__figures">
            {figures.map((f) => (
              <div key={f.label} className="cohorte-epic__figure">
                <dt>{f.label}</dt>
                <dd className={f.tone ? `cohorte-epic__value--${f.tone}` : undefined}>{f.value}</dd>
              </div>
            ))}
          </dl>
        )}
        <div className="cohorte-epic__order">
          <div className="cohorte-epic__order-head">
            <h3 className="cohorte-facts__label">Order</h3>
            <span className="cohorte-epic__hint">{EPIC_WORDS.order}</span>
          </div>
          {views.length === 0 ? (
            <p className="cohorte-epic__line">{EPIC_WORDS.noTicket}</p>
          ) : (
            <ol className="cohorte-epic__tickets">
              {views.map((t) => (
                <li key={t.id}>
                  <button
                    type="button"
                    className={t.tint ? `cohorte-epic__ticket cohorte-epic__ticket--${t.tint}` : 'cohorte-epic__ticket'}
                    title={t.error}
                    disabled={!t.listed}
                    // This button goes with the page: the ticket's panel takes the focus.
                    onClick={() => chooseTicket({ projectId: detail.projectId, id: t.id }, { focusPanel: true })}
                  >
                    <span className="cohorte-epic__position">{t.position}</span>
                    <StateIcon kind={t.kind} size={16} className="cohorte-epic__state" />
                    <span className="cohorte-epic__name">
                      <span
                        className={t.muted ? 'cohorte-epic__title cohorte-epic__title--muted truncate' : 'cohorte-epic__title truncate'}
                        title={t.error ?? t.title}
                      >
                        <CohorteParts text={t.title} parts={t.titleParts} />
                      </span>
                      <span className="cohorte-epic__id truncate" title={t.id}>
                        {t.name}
                      </span>
                      {t.after.map((after) => (
                        <Tag key={after} className="cohorte-epic__after" title={after}>
                          {after}
                        </Tag>
                      ))}
                      {t.outside && <span className="cohorte-epic__outside">{EPIC_WORDS.outside}</span>}
                    </span>
                    <span className={`cohorte-epic__right cohorte-epic__right--${t.tone}`}>{t.right}</span>
                  </button>
                </li>
              ))}
            </ol>
          )}
        </div>
      </div>
      {facts.length > 0 && (
        <div className="cohorte-cols__side">
          <Section label="Run">
            <dl className="cohorte-facts__list">
              {facts.map((f) => (
                <div key={f.label} className="cohorte-facts__row">
                  <dt>{f.label}</dt>
                  <dd>{f.value}</dd>
                </div>
              ))}
            </dl>
          </Section>
        </div>
      )}
    </div>
  );
}
