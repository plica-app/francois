// What the lead asks when it waits (FR-10): its unanswered questions, else its last message.
// To read only: plain text, nothing that looks or behaves like a control.

import type { CohorteLeadAsk as LeadAsk, CohorteLeadQuestion } from '../../../contract/cohorte-tickets';
import './cohorte-answer.css';

function Question({ question, header, multiSelect, options }: CohorteLeadQuestion) {
  return (
    <div className="cohorte-lead__question">
      {!!header && <p className="cohorte-lead__header">{header}</p>}
      <p className="cohorte-lead__text">{question}</p>
      {multiSelect && <p className="cohorte-lead__quiet">Several answers are possible</p>}
      {options.length > 0 && (
        <ul className="cohorte-lead__options">
          {options.map((option, i) => (
            <li key={i}>
              {option.label}
              {!!option.description && <span className="cohorte-lead__description">{option.description}</span>}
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
          <p className="cohorte-lead__text">{message}</p>
        </>
      )}
      {cut && <p className="cohorte-lead__quiet">Shortened. The rest is in Cohorte.</p>}
    </div>
  );
}
