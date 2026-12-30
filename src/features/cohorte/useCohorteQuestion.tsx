// The share of the bar for a stage's request: what became of the last send, the number left and
// the *Answer* button. The questions are in CohorteQuestionTab.tsx.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { inFlight } from '../../lib/cohorte-confirm';
import type { CohorteTab } from '../../lib/cohorte-tabs';
import { answerQuestion, pickTab, ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { ANSWER_WORDS } from './cohorte-answer';
import { questionButton, questionMessages } from './cohorte-bar';
import './cohorte-answer.css';

/** Above the bar's buttons; `null` when there is nothing to say. */
export function useQuestionMessages(detail: CohorteTicketDetail) {
  const view = questionMessages(useCohorteStore((s) => s.requests[ticketKey(detail)]));
  if (!view) return null;
  return (
    <>
      {view.sent && (
        <p className="cohorte-answer__note" role="status">
          {ANSWER_WORDS.sent}
        </p>
      )}
      {view.failure !== null && (
        <p className="cohorte-answer__failure" role="alert">
          {view.failure}
        </p>
      )}
    </>
  );
}

/** `tab` is `null` while the tabs wait for the detailed read. */
export function useQuestionButtons(detail: CohorteTicketDetail, tab: CohorteTab | null) {
  const key = ticketKey(detail);
  const draft = useCohorteStore((s) => s.requests[key]);
  const acting = useCohorteStore((s) => !!s.acting[key] || inFlight(s.hand));
  const view = questionButton(detail, draft, tab === 'question', acting);
  if (!view) return null;
  return (
    <>
      {view.count !== null && <span className="cohorte-answer__note">{view.count}</span>}
      <Button
        size="sm"
        variant="attention"
        shortcut="⌘⏎"
        busy={view.busy}
        disabled={view.disabled}
        onClick={() => (tab === 'question' ? void answerQuestion(detail) : pickTab('question'))}
      >
        Answer
      </Button>
    </>
  );
}
