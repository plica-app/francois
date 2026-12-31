// What the lead asks when it waits (FR-10): its unanswered questions, else its last message.
// To read only: formatted text, nothing that looks or behaves like a control.

import type { CohorteLeadAsk as LeadAsk, CohorteLeadQuestion } from '../../../contract/cohorte-tickets';
import { CohorteInline, CohorteText } from './CohorteText';
import './cohorte-answer.css';

function Question({ question, header, multiSelect, options }: CohorteLeadQuestion) {
  return (
    <div className="cohorte-lead__question">
      {!!header && (
        <p className="cohorte-lead__header">
          <CohorteInline text={header} />
        </p>
      )}
      <CohorteText className="cohorte-lead__text" text={question} />
      {multiSelect && <p className="cohorte-lead__quiet">Several answers are possible</p>}
      {options.length > 0 && (
        <ul className="cohorte-lead__options">
          {options.map((option, i) => (
            <li key={i}>
              <CohorteInline text={option.label} />
              {!!option.description && <CohorteText className="cohorte-lead__description" text={option.description} />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export default function CohorteLeadAsk({ lead }: { lead: LeadAsk }) {
  const { questions, message, cut } = lead;
  return (
    <div className="cohorte-lead">
      {questions ? (
        <>
          <p className="cohorte-lead__label">The lead asks · {questions.length}</p>
          {questions.map((q, i) => (
            <Question key={i} {...q} />
          ))}
        </>
      ) : (
        <>
          <p className="cohorte-lead__label">The lead's last message</p>
          <CohorteText className="cohorte-lead__text" text={message ?? ''} />
        </>
      )}
      {cut && <p className="cohorte-lead__quiet">Shortened. The rest is in Cohorte.</p>}
    </div>
  );
}
