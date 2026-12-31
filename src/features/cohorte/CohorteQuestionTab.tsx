// The Question tab (frame L110): what a stage asks, or its read-only form when only a terminal
// takes the answer, or what an agent asks to run. No Allow or Refuse: nothing is granted by a click.

import type { CohorteStageRequest, CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import { newDraft, questionProblem, type GoneNotice } from '../../lib/cohorte-requests';
import { chooseOption, dismissNotice, ticketKey, useCohorteStore, writeQuestionWords } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { ANSWER_WORDS } from './cohorte-answer';
import { ANSWER_ELSEWHERE, answeredElsewhere } from './cohorte-decisions';
import { askTitle, noReasonText } from './cohorte-flow';
import { askedBy, QUESTION_WORDS } from './cohorte-question';
import { AskQuestions, AskReason } from './CohorteAskBlock';
import CohorteStageQuestion from './CohorteStageQuestion';
import { Section } from './CohortePlanView';
import { CohorteInline, CohorteText } from './CohorteText';
import './cohorte-detail.css';
import './cohorte-ticket.css';
import './cohorte-question.css';

/** What the user had typed for a question that is gone, to select and copy (FR-15). */
export function GoneNoticeBlock({ notice, onDismiss }: { notice: GoneNotice; onDismiss: () => void }) {
  return (
    <div className="cohorte-gone">
      <p className="cohorte-gone__message" role="status">
        {notice.message}
      </p>
      {notice.entries.map((entry, i) => (
        <div key={i} className="cohorte-gone__entry">
          <p className="cohorte-stage__quiet">{entry.question}</p>
          {entry.chosen.map((label, j) => (
            <p key={j} className="cohorte-gone__text">
              {label}
            </p>
          ))}
          {entry.words !== '' && <p className="cohorte-gone__text">{entry.words}</p>}
        </div>
      ))}
      <Button size="sm" variant="ghost" onClick={onDismiss}>
        {QUESTION_WORDS.dismiss}
      </Button>
    </div>
  );
}

function Answerable({ detail, request }: { detail: CohorteTicketDetail; request: CohorteStageRequest }) {
  const key = ticketKey(detail);
  const held = useCohorteStore((s) => s.requests[key]);
  const acting = useCohorteStore((s) => !!s.acting[key]);
  const draft = held?.request.id === request.id ? held : newDraft(request);
  // A send in flight locks a newer request too: there is one draft per ticket.
  const locked = draft.status !== 'editing' || held?.status === 'busy' || acting;
  const total = request.questions.length;

  return (
    <div className="cohorte-stages">
      {request.questions.map((question, i) => (
        <CohorteStageQuestion
          key={`${request.id}-${i}`}
          id={`cohorte-question-${detail.id}-${request.id}-${i}`}
          question={question}
          index={i}
          total={total}
          answer={draft.answers[i] ?? newDraft(request).answers[i]}
          problem={draft.answers[i] ? questionProblem(draft, i) : null}
          locked={locked}
          onChoose={(option) => chooseOption(detail, i, option)}
          onWords={(words) => writeQuestionWords(detail, i, words)}
        />
      ))}
    </div>
  );
}

/** Formatted text, nothing to pick (FR-16). */
function ReadOnly({ request }: { request: CohorteStageRequest }) {
  return (
    <div className="cohorte-stages">
      {request.questions.map((q, i) => (
        <div key={i} className="cohorte-stage">
          <div className="cohorte-stage__head">
            {!!q.header && (
              <p className="cohorte-stage__quiet">
                <CohorteInline text={q.header} />
              </p>
            )}
            <CohorteText className="cohorte-stage__text" text={q.question} />
            {q.multiSelect && <p className="cohorte-stage__quiet">{QUESTION_WORDS.multi}</p>}
          </div>
          {q.options.length > 0 && (
            <ul className="cohorte-ask__options">
              {q.options.map((o, j) => (
                <li key={j}>
                  <CohorteInline text={o.label} />
                  {o.recommended && <span className="cohorte-option__recommended">{QUESTION_WORDS.recommended}</span>}
                  {!!o.description && <CohorteText className="cohorte-option__description" text={o.description} />}
                </li>
              ))}
            </ul>
          )}
        </div>
      ))}
    </div>
  );
}

/** What the terminal takes: the question, read, and where it is answered. */
function InTerminal({ detail, ask }: { detail: CohorteTicketDetail; ask: CohorteTicketAsk }) {
  const { request } = ask;
  return (
    <>
      {request ? (
        <ReadOnly request={request} />
      ) : (
        <div className="cohorte-why">
          <h3 className="cohorte-why__title">{askTitle(ask)}</h3>
          {!!ask.reason && <AskReason kind={ask.kind} text={ask.reason} />}
          {noReasonText(ask).map((text) => (
            <p key={text} className="cohorte-ask__missing">
              {text}
            </p>
          ))}
          <AskQuestions ask={ask} />
        </div>
      )}
      {request?.cut && <p className="cohorte-ask__missing">{QUESTION_WORDS.shortened}</p>}
      <p className="cohorte-ask__missing">{ANSWER_WORDS.terminalOnly}</p>
      {answeredElsewhere(detail) && <p className="cohorte-ask__missing">{ANSWER_ELSEWHERE}</p>}
    </>
  );
}

function Permission({ ask }: { ask: CohorteTicketAsk }) {
  return (
    <div className="cohorte-why">
      <h3 className="cohorte-why__title">{askTitle(ask)}</h3>
      {!!ask.reason && <p className="cohorte-ask__code">{ask.reason}</p>}
      {noReasonText(ask).map((text) => (
        <p key={text} className="cohorte-ask__missing">
          {text}
        </p>
      ))}
      <p className="cohorte-ask__missing">{QUESTION_WORDS.permission}</p>
    </div>
  );
}

export default function CohorteQuestionTab({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  const key = ticketKey(detail);
  const notice = useCohorteStore((s) => s.gone[key]);
  const sending = useCohorteStore((s) => (s.requests[key]?.status === 'busy' ? s.requests[key].request : undefined));
  const ask = askTab(detail.ask) === 'question' ? detail.ask : undefined;
  // While a send is in flight its questions stay, even if a read no longer shows them.
  const shown = ask?.kind === 'question' ? (ask.request ?? sending) : ask ? undefined : sending;
  const request = shown?.answerable ? shown : undefined;
  const who = ask ? askedBy(ask, now) : null;

  return (
    <div className="cohorte-cols">
      <div className="cohorte-cols__main">
        {notice && <GoneNoticeBlock notice={notice} onDismiss={() => dismissNotice(detail)} />}
        {request ? <Answerable detail={detail} request={request} /> : ask?.kind === 'question' && <InTerminal detail={detail} ask={ask} />}
        {ask?.kind === 'permission' && <Permission ask={ask} />}
      </div>
      <div className="cohorte-cols__side">
        {who && (
          <Section label={QUESTION_WORDS.askedBy}>
            <p className="cohorte-plan__text">{who.stage}</p>
            {!!who.ago && <p className="cohorte-stage__quiet">{who.ago}</p>}
          </Section>
        )}
        {ask && (
          <Section label={QUESTION_WORDS.meanwhile}>
            <p className="cohorte-plan__text">{request ? `${QUESTION_WORDS.waits} ${QUESTION_WORDS.confirm}` : QUESTION_WORDS.waits}</p>
          </Section>
        )}
      </div>
    </div>
  );
}
