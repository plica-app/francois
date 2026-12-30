// The state of the answer to a ticket, and its two shares of the bar: what became of the last send,
// and the buttons. The field is CohorteAnswer.tsx.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab, type CohorteTab } from '../../lib/cohorte-tabs';
import { useCohorteChangesStore } from '../../lib/cohorteChangesStore';
import { answerTicket, goToField, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { ANSWER_WORDS, answerView } from './cohorte-answer';
import { answerClick } from './cohorte-bar';
import './cohorte-answer.css';

export function useAnswer(detail: CohorteTicketDetail) {
  const key = ticketKey(detail);
  const draft = useCohorteStore((s) => s.answers[key]);
  const acting = useCohorteStore((s) => !!s.acting[key]);
  return { key, draft, view: answerView(detail.ask, draft, acting) };
}

/** Above the bar's buttons; `null` when there is nothing to say. */
export function useAnswerMessages(detail: CohorteTicketDetail) {
  const { view } = useAnswer(detail);
  if (!view.sent && !view.failure) return null;
  return (
    <>
      {view.sent && (
        <p className="cohorte-answer__note" role="status">
          {ANSWER_WORDS.sent}
        </p>
      )}
      {!!view.failure && (
        <p className="cohorte-answer__failure" role="alert">
          {view.failure}
        </p>
      )}
    </>
  );
}

/** *Approve*, *Reply*, *Correct*, *Continue*: each sends only words that are on screen (FR-11). */
export function useAnswerButtons(detail: CohorteTicketDetail, tab: CohorteTab | null) {
  const { draft, view } = useAnswer(detail);
  const more = useCohorteChangesStore((s) => s.more);
  if (view.buttons.length === 0) return null;
  const wanted = askTab(detail.ask, more) ?? 'ticket';
  return view.buttons.map((b) => (
    <Button
      key={b.answer}
      size="sm"
      variant={b.variant}
      shortcut={b.shortcut}
      busy={b.busy}
      disabled={b.disabled}
      onClick={() => {
        const click = answerClick(tab === wanted, draft?.words ?? '');
        if (click.send) void answerTicket(detail, b.answer);
        else goToField(detail, tab === null ? null : wanted, click.blank);
      }}
    >
      {b.label}
    </Button>
  ));
}
