// The Decide tab (frame L105): what is proven, what is not, what was decided for the user and what
// failed, with the ask's title and field. Buttons stay in the bar. What Cohorte wrote is formatted; a
// place and everything a CI says are drawn plain.

import { CircleDashed, TriangleAlert } from 'lucide-react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import { useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import { StateIcon } from '../../ui/StateIcon';
import CohorteAnswerField from './CohorteAnswer';
import { ANSWER_WORDS } from './cohorte-answer';
import { AskElsewhere, AskQuestions, AskReason } from './CohorteAskBlock';
import { DECIDE_WORDS, decideView, isOneLine, type DecideChanges, type DecideGlyph, type DecideItem, type DecideSection } from './cohorte-decide';
import CohorteRedChecks from './CohorteRedChecks';
import { CohorteInline, CohorteText } from './CohorteText';
import { useAnswer } from './useCohorteAnswer';
import './cohorte-decide.css';
import './cohorte-detail.css';
import './cohorte-ticket.css';

export default function CohorteDecideTab({ detail }: { detail: CohorteTicketDetail }) {
  const more = useCohorteChangesStore((s) => s.more);
  const changes = useCohorteChangesStore((s) => s.changes);
  const reading = useCohorteChangesStore((s) => s.reading);
  const view = decideView({ detail, decide: more?.decide, red: more?.red, changes, reading });
  const { ask } = detail;
  // Words refused on an ask that moved on keep their field here too.
  const answer = useAnswer(detail).view;
  const answerable = askTab(ask, more) === 'decide' && answer.field !== null;

  return (
    <div className="cohorte-cols cohorte-decide">
      <div className="cohorte-cols__main">
        {view.heading && (
          <div className="cohorte-decide__why">
            <h3 className={ask?.kind === 'failed' ? 'cohorte-why__title cohorte-decide__why--danger' : 'cohorte-why__title'}>{view.heading.title}</h3>
            {!!view.heading.reason && ask && <AskReason kind={ask.kind} text={view.heading.reason} />}
            {view.heading.missing.map((text) => (
              <p key={text} className="cohorte-ask__missing">
                {text}
              </p>
            ))}
            {ask && <AskQuestions ask={ask} />}
            <AskElsewhere detail={detail} />
          </div>
        )}
        {!!view.status && (
          <p className="cohorte-decide__muted" role="status">
            {view.status}
          </p>
        )}
        {view.unread !== null && (
          <div className="cohorte-decide__item">
            <TriangleAlert size={16} className="cohorte-decide__warn" aria-hidden />
            <div className="cohorte-decide__text">
              <p className="cohorte-decide__what">{DECIDE_WORDS.unread}</p>
              <p className="cohorte-decide__muted">{view.unread}</p>
            </div>
          </div>
        )}
        {more?.red && <CohorteRedChecks red={more.red} />}
        {view.sections.map((s) => (
          <Section key={s.key} section={s} />
        ))}
        {view.cut && <p className="cohorte-decide__muted">{DECIDE_WORDS.shortened}</p>}
        {answerable && (
          <div className="cohorte-words">
            <h3 className="cohorte-plan__label">{ANSWER_WORDS.field}</h3>
            <CohorteAnswerField detail={detail} />
          </div>
        )}
      </div>
      <div className="cohorte-cols__side">
        {view.changes && <Changes changes={view.changes} />}
        {view.leftAside && (
          <section className="cohorte-section cohorte-decide__section">
            <Head label="Left aside by the review" figure={view.leftAside.figure} />
            {!!view.leftAside.first && <CohorteText className="cohorte-decide__what" text={view.leftAside.first} />}
          </section>
        )}
        {view.costs.length > 0 && (
          <section className="cohorte-section cohorte-decide__section">
            <Head label="Cost and time" />
            <dl className="cohorte-decide__costs">
              {view.costs.map((c) => (
                <div key={c.label} className="cohorte-decide__cost">
                  <dt>{c.label}</dt>
                  <dd>{c.value}</dd>
                </div>
              ))}
            </dl>
          </section>
        )}
      </div>
    </div>
  );
}

function Head({ label, figure, tone }: { label: string; figure?: string | null; tone?: 'attention' | 'success' }) {
  return (
    <div className="cohorte-section__head">
      <h3 className="cohorte-plan__label">{label}</h3>
      {!!figure && <span className={tone ? `cohorte-decide__figure cohorte-decide__figure--${tone}` : 'cohorte-decide__figure'}>{figure}</span>}
    </div>
  );
}

function Section({ section }: { section: DecideSection }) {
  return (
    <section className="cohorte-section cohorte-decide__section">
      <Head label={section.label} figure={section.figure} tone={section.tone} />
      {!!section.provenBy && (
        <p className="cohorte-decide__muted">
          {DECIDE_WORDS.provenBy}{' '}
          {section.provenBy.map((by, i) => (
            <span key={i}>
              {i > 0 && ', '}
              <CohorteInline text={by} />
            </span>
          ))}
        </p>
      )}
      {section.items.map((item, i) => (
        <Item key={i} item={item} />
      ))}
      {!!section.more && <p className="cohorte-decide__muted">{section.more}</p>}
    </section>
  );
}

function Glyph({ glyph }: { glyph: DecideGlyph }) {
  if (glyph === 'unknown') return <CircleDashed size={16} className="cohorte-decide__dashed" aria-hidden />;
  return <StateIcon kind={glyph} size={16} />;
}

function Item({ item }: { item: DecideItem }) {
  const what = item.glyph === 'unknown' ? 'cohorte-decide__muted' : 'cohorte-decide__what';
  const joined = item.chosen !== undefined && isOneLine(item.text) && isOneLine(item.chosen);
  return (
    <div className="cohorte-decide__item">
      <Glyph glyph={item.glyph} />
      <div className="cohorte-decide__text">
        {item.chosen === undefined ? (
          <CohorteText className={what} text={item.text} />
        ) : (
          <div className={joined ? `${what} cohorte-joined` : what}>
            <CohorteText text={item.text} />
            <CohorteText text={item.chosen} />
          </div>
        )}
        {!!item.why && <CohorteText className="cohorte-decide__muted" text={item.why} />}
        {!!item.where && <p className="cohorte-decide__muted">{item.where}</p>}
        {item.deferred && <p className="cohorte-decide__muted">{DECIDE_WORDS.deferred}</p>}
        {item.needs !== undefined &&
          (item.needs === null ? (
            <p className="cohorte-decide__muted">{DECIDE_WORDS.noNeed}</p>
          ) : (
            <div className={isOneLine(item.needs) ? 'cohorte-decide__needs cohorte-joined' : 'cohorte-decide__needs'}>
              <span className="cohorte-decide__needs-label">{DECIDE_WORDS.needs}</span>{' '}
              <CohorteText text={item.needs} />
            </div>
          ))}
      </div>
    </div>
  );
}

function Changes({ changes }: { changes: DecideChanges }) {
  return (
    <section className="cohorte-section cohorte-decide__section">
      <Head label="Changes" figure={changes.figure} />
      {changes.error !== null && <p className="cohorte-decide__muted">{changes.error}</p>}
      {changes.parts.map((part, i) => (
        <div key={i} className="cohorte-decide__part">
          <span className="cohorte-decide__what">{part.name}</span>
          <span className="cohorte-decide__muted">{part.files}</span>
          <span className="cohorte-decide__lines">
            <span className="cohorte-decide__added">+{part.additions}</span>
            <span className="cohorte-decide__removed">−{part.deletions}</span>
          </span>
        </div>
      ))}
      {!!changes.more && <p className="cohorte-decide__muted">{changes.more}</p>}
    </section>
  );
}
