// The chosen epic (Figma 93): its head, the run's figures, its tickets in order and, beside them,
// its goal and what the run has used. While this is mounted the epic is read again each time its
// project changes (FR-8). The page answers nothing: a ticket is chosen to decide on it (FR-10).

import { useEffect, useRef } from 'react';
import type { CohorteEpicDetail as Epic } from '../../../contract/cohorte-tickets';
import { backFromEpic, epicKey, retryEpic, useCohorteEpicStore, watchEpic } from '../../lib/cohorteEpicStore';
import { chooseTicket, useCohorteStore } from '../../lib/cohorteStore';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { Button } from '../../ui/Button';
import { LoaderPane } from '../../ui/Loaders';
import { StateIcon } from '../../ui/StateIcon';
import { Tag } from '../../ui/Tag';
import CohorteEpicActions from './CohorteEpicActions';
import {
  EPIC_WORDS,
  epicActionsBlock,
  epicFacts,
  epicFailureText,
  epicFigures,
  epicHeadFigure,
  epicTicketViews,
  ticketCount,
} from './cohorte-epic';
import './cohorte-detail.css';
import './cohorte-epic.css';

function Order({ detail }: { detail: Epic }) {
  const snapshot = useCohorteStore((s) => s.snapshot);
  const confirming = useCohorteEpicStore((s) => s.confirming);
  const acting = useCohorteEpicStore((s) => !!s.acting[epicKey(detail)]);
  const failure = useCohorteEpicStore((s) => s.failures[epicKey(detail)]);
  const block = epicActionsBlock(detail, confirming);
  const tickets = epicTicketViews(detail, snapshot?.tickets ?? []);
  return (
    <div className="cohorte-epic__order">
      <div className="cohorte-epic__order-head">
        <h3 className="cohorte-facts__label">Order</h3>
        <span className="cohorte-epic__hint">{EPIC_WORDS.order}</span>
        <CohorteEpicActions detail={detail} block={block} />
      </div>
      {/* While an action runs, a failure is the previous screen's. */}
      {failure && !acting && (
        <p className="cohorte-epic__failure" role="alert">
          {epicFailureText(failure)}
        </p>
      )}
      {tickets.length === 0 ? (
        <p className="cohorte-epic__line">{EPIC_WORDS.noTicket}</p>
      ) : (
        <ol className="cohorte-epic__tickets">
          {tickets.map((t) => (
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
                    {t.title}
                  </span>
                  <span className="cohorte-epic__id">{t.id}</span>
                  {t.after.map((after) => (
                    <Tag key={after}>{after}</Tag>
                  ))}
                  {t.outside && <span className="cohorte-epic__outside">{EPIC_WORDS.outside}</span>}
                </span>
                <span className={`cohorte-epic__right cohorte-epic__right--${t.tone}`}>{t.right}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
      {block.kind === 'buttons' && block.lines.length > 0 && <p className="cohorte-epic__line">{block.lines.join(' ')}</p>}
    </div>
  );
}

function Page({ detail, failed }: { detail: Epic; failed: boolean }) {
  const now = useElapsedClock(true, 30_000);
  const figures = epicFigures(detail);
  const facts = epicFacts(detail, now);
  return (
    <>
      <div className="cohorte-detail__main" tabIndex={0} role="region" aria-label="Epic tickets">
        {failed && (
          <p className="cohorte-detail__stale" role="status">
            Could not refresh this epic
          </p>
        )}
        <header className="cohorte-detail__head">
          <div className="cohorte-detail__ids">
            <span className="cohorte-detail__id">{detail.id}</span>
            <Tag>epic</Tag>
            <Tag>{ticketCount(detail.tickets.length)}</Tag>
            <span className="cohorte-detail__branch">{epicHeadFigure(detail)}</span>
          </div>
          <h2 className="cohorte-detail__title">{detail.title}</h2>
        </header>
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
        <Order detail={detail} />
      </div>
      {(!!detail.goal || facts.length > 0) && (
        <aside className="cohorte-facts" aria-label="Epic facts">
          {!!detail.goal && (
            <>
              <h3 className="cohorte-facts__label">Goal</h3>
              <p className="cohorte-facts__text">{detail.goal}</p>
            </>
          )}
          {facts.length > 0 && (
            <dl className="cohorte-facts__list">
              {facts.map((f) => (
                <div key={f.label} className="cohorte-facts__row">
                  <dt>{f.label}</dt>
                  <dd>{f.value}</dd>
                </div>
              ))}
            </dl>
          )}
        </aside>
      )}
    </>
  );
}

export default function CohorteEpicDetail() {
  const detail = useCohorteEpicStore((s) => s.detail);
  const failed = useCohorteEpicStore((s) => s.failed);
  const atList = useCohorteEpicStore((s) => s.atList);
  const back = useRef<HTMLDivElement>(null);

  useEffect(() => watchEpic(), []);

  // On a narrow screen the chosen row is gone: the focus follows to *Back*, which is only drawn
  // there (`offsetParent` is null while it is not).
  useEffect(() => {
    const button = back.current?.querySelector('button');
    if (!atList && button && button.offsetParent !== null) button.focus();
  }, [atList]);

  return (
    <section className="cohorte-detail" aria-label="Epic">
      <div ref={back} className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backFromEpic}>
          Back to tickets
        </Button>
      </div>
      {detail ? (
        <Page detail={detail} failed={failed} />
      ) : failed ? (
        <div className="cohorte-detail__failed" role="alert">
          <p>Could not read this epic</p>
          <Button size="sm" onClick={retryEpic}>
            Try again
          </Button>
        </div>
      ) : (
        <LoaderPane label="Reading the epic" />
      )}
    </section>
  );
}
