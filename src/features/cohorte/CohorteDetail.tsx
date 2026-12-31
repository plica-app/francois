// The chosen ticket (frames 108, 109): its head, steps and tabs stay at the top, the answers and
// decisions at the foot, and only the selected tab scrolls between them (FR-8). While this is
// mounted the ticket is read again each time its project changes.

import { useEffect, useRef, type KeyboardEvent } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { changedCountLabel } from '../../lib/cohorte-changes';
import { askTab, nextTabChoice, TAB_LABELS, ticketTabs, type CohorteTab } from '../../lib/cohorte-tabs';
import { hasChangesTab, useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import {
  answerQuestion,
  backToTickets,
  consumeRefocus,
  consumeReveal,
  holdsQuestion,
  pickTab,
  retryTicket,
  ticketKey,
  useCohorteStore,
  watchTicket,
} from '../../lib/cohorteStore';
import { cohorteName } from '../../lib/cohorte-rows';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { Button } from '../../ui/Button';
import { LoaderPane } from '../../ui/Loaders';
import { TabStrip } from '../../ui/TabStrip';
import { Tag } from '../../ui/Tag';
import { isSendChord } from './cohorte-answer';
import CohorteActivityTab from './CohorteActivityTab';
import CohorteBar from './CohorteBar';
import CohorteQuestionTab from './CohorteQuestionTab';
import CohorteChangesTab from './CohorteChangesTab';
import CohorteDecideTab from './CohorteDecideTab';
import { costText } from './cohorte-flow';
import CohortePlanTab from './CohortePlanTab';
import CohorteSteps from './CohorteSteps';
import CohorteTicketTab from './CohorteTicketTab';
import { CohorteParts } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';

function Head({ detail }: { detail: CohorteTicketDetail }) {
  const spent = detail.costUsd === undefined ? null : costText(detail.costUsd);
  return (
    <header className="cohorte-detail__head">
      <div className="cohorte-detail__ids">
        <span className="cohorte-detail__id truncate" title={detail.id}>
          {cohorteName(detail)}
        </span>
        {[detail.kind, detail.priority, detail.size].map((tag, i) => (tag ? <Tag key={i}>{tag}</Tag> : null))}
        <span className="cohorte-detail__branch">{[detail.branch, spent].filter(Boolean).join(' · ')}</span>
      </div>
      <h2 className="cohorte-detail__title">
        <CohorteParts text={detail.title} parts={detail.titleParts} />
      </h2>
    </header>
  );
}

function Ticket({ detail, now, failed }: { detail: CohorteTicketDetail; now: number; failed: boolean }) {
  const choice = useCohorteStore((s) => s.tab);
  const changes = useCohorteChangesStore(hasChangesTab);
  const files = useCohorteChangesStore((s) => s.changes?.files ?? 0);
  const noticed = useCohorteStore((s) => holdsQuestion(s, ticketKey(detail)));
  const more = useCohorteChangesStore((s) => s.more);
  // FR-4: the tabs and the content wait for the detailed read; the head, steps and bar do not.
  const waiting = useCohorteChangesStore((s) => s.held === true);
  const tabs = ticketTabs(detail, changes, more, noticed);
  const tab: CohorteTab = choice && tabs.includes(choice.tab) ? choice.tab : nextTabChoice(null, detail, changes, more, noticed).tab;
  const asking = askTab(detail.ask, more);
  const counted = (id: CohorteTab) => {
    if (id === asking) return { count: 1, countLabel: '1 waiting for you' };
    return id === 'changes' ? { count: files, countLabel: changedCountLabel(files) } : {};
  };
  // ⌘⏎ with the focus inside the Question tab (FR-13). The store holds the button's conditions.
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const { key, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat } = e;
    const { isComposing } = e.nativeEvent;
    if (!isSendChord({ key, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat, isComposing })) return;
    e.preventDefault();
    void answerQuestion(detail);
  };

  return (
    <>
      <div className="cohorte-ticket__top">
        {failed && (
          <p className="cohorte-detail__stale" role="status">
            Could not refresh this ticket
          </p>
        )}
        <Head detail={detail} />
        <CohorteSteps detail={detail} now={now} />
        {!waiting && (
          <TabStrip
            idBase="cohorte"
            label="Ticket views"
            selected={tab}
            onSelect={pickTab}
            tabs={tabs.map((id) => ({ id, label: TAB_LABELS[id], ...counted(id) }))}
          />
        )}
      </div>
      {waiting ? (
        <div className="cohorte-ticket__content">
          <LoaderPane label="Reading the ticket" />
        </div>
      ) : (
        // Keyed: a selected tab opens at its top. *Changes* and *Activity* have their own tab stops, so
        // their panel is none.
        <div
          key={tab}
          className={tab === 'changes' || tab === 'activity' ? `cohorte-ticket__content cohorte-ticket__content--${tab}` : 'cohorte-ticket__content'}
          id="cohorte-panel"
          role="tabpanel"
          aria-labelledby={`cohorte-tab-${tab}`}
          tabIndex={tab === 'changes' || tab === 'activity' ? -1 : 0}
          onKeyDown={tab === 'question' ? onKeyDown : undefined}
        >
          {tab === 'decide' && <CohorteDecideTab detail={detail} />}
          {tab === 'question' && <CohorteQuestionTab detail={detail} now={now} />}
          {tab === 'activity' && <CohorteActivityTab detail={detail} />}
          {tab === 'plan' && <CohortePlanTab detail={detail} />}
          {tab === 'changes' && <CohorteChangesTab />}
          {tab === 'ticket' && <CohorteTicketTab detail={detail} now={now} />}
        </div>
      )}
      <CohorteBar detail={detail} tab={waiting ? null : tab} />
    </>
  );
}

export default function CohorteDetail() {
  const detail = useCohorteStore((s) => s.detail);
  const failed = useCohorteStore((s) => s.failed);
  const atList = useCohorteStore((s) => s.atList);
  const reveal = useCohorteStore((s) => s.reveal);
  const refocus = useCohorteStore((s) => s.refocus);
  const held = useCohorteChangesStore((s) => s.held === true);
  const root = useRef<HTMLElement>(null);
  const back = useRef<HTMLDivElement>(null);
  const running = detail?.flow.some((l) => l.state === 'running') ?? false;
  const now = useElapsedClock(true, running ? 1000 : 30_000);

  useEffect(() => watchTicket(), []);

  // On a narrow screen the chosen row is gone: the focus follows to *Back*, which is only drawn
  // there (`offsetParent` is null while it is not).
  useEffect(() => {
    const button = back.current?.querySelector('button');
    if (!atList && button && button.offsetParent !== null) button.focus();
  }, [atList]);

  // Only right after a choice, never on a refresh. A choice made on the epic page also hands the
  // focus to the panel.
  useEffect(() => {
    if (!reveal || !detail || held) return;
    const content = root.current?.querySelector<HTMLElement>('.cohorte-ticket__content');
    if (content) content.scrollTop = 0;
    if (useCohorteStore.getState().focusPanel) content?.focus({ preventScroll: true });
    consumeReveal();
  }, [reveal, detail, held]);

  // After a terminal closes, the focus returns to the bar, else to the tab.
  useEffect(() => {
    if (!refocus) return;
    const button = root.current?.querySelector<HTMLElement>('.cohorte-bar__row button:not(:disabled)');
    (button ?? root.current?.querySelector<HTMLElement>('.cohorte-ticket__content'))?.focus();
    consumeRefocus();
  }, [refocus]);

  return (
    <section ref={root} className="cohorte-ticket" aria-label="Ticket">
      <div ref={back} className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backToTickets}>
          Back to tickets
        </Button>
      </div>
      {detail ? (
        <Ticket detail={detail} now={now} failed={failed} />
      ) : failed ? (
        <div className="cohorte-detail__failed" role="alert">
          <p>Could not read this ticket</p>
          <Button size="sm" onClick={retryTicket}>
            Try again
          </Button>
        </div>
      ) : (
        <LoaderPane label="Reading the ticket" />
      )}
    </section>
  );
}
