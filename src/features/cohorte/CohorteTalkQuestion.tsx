// One question of the product owner (frame 94): numbered options, then *Your own words…*. Choosing
// sends nothing; the numbers are not shortcuts. Texts are formatted; drafts keep their source (FR-4).

import type { RefObject } from 'react';
import type { CohorteTalk } from '../../../contract/cohorte-tickets';
import { questionKey, togglePick, toggleOwn, writeOwn, type TalkDraft } from '../../lib/cohorte-talks';
import { pickFromLink } from './cohorte-question';
import { TALK_WORDS } from './cohorte-talk';
import { CohorteInline, CohorteText } from './CohorteText';
import { useGrowingField } from './useGrowingField';
import './cohorte-answer.css';
import './cohorte-talk.css';

export interface CohorteTalkQuestionProps {
  talk: CohorteTalk;
  step: number;
  draft: TalkDraft | undefined;
  locked: boolean;
  /** Takes the focus when the user moves to this question. */
  root: RefObject<HTMLDivElement>;
}

export default function CohorteTalkQuestion({ talk, step, draft, locked, root }: CohorteTalkQuestionProps) {
  const question = talk.questions[step];
  const { header, multiSelect, options } = question;
  const pick = draft?.picks[step];
  const own = draft?.own[questionKey(question)] ?? '';
  const ownChosen = !!pick?.own;
  const field = useGrowingField(own, String(step));
  const name = `cohorte-talk-${talk.runId}-${step}`;
  const type = multiSelect ? 'checkbox' : 'radio';

  const choice = (index: number, checked: boolean, onChange: () => void, label: string, description?: string) => (
    <label key={index} className="cohorte-choice" onClick={pickFromLink}>
      <input type={type} name={name} className="cohorte-hidden-input" checked={checked} disabled={locked} onChange={onChange} />
      <span className="cohorte-choice__number" aria-hidden>
        {index + 1}
      </span>
      <div className="cohorte-choice__body">
        <span className="cohorte-choice__label">
          <CohorteInline text={label} />
        </span>
        {!!description && <CohorteText className="cohorte-choice__description" text={description} />}
      </div>
    </label>
  );

  return (
    <div ref={root} className="cohorte-question" role="group" aria-labelledby={`${name}-text`} tabIndex={-1}>
      {!!header && (
        <p className="cohorte-question__header">
          <CohorteInline text={header} />
        </p>
      )}
      <CohorteText className="cohorte-question__text" id={`${name}-text`} text={question.question} />
      {multiSelect && <p className="cohorte-answer__note">{TALK_WORDS.multi}</p>}
      {options.length > 0 && (
        <div className="cohorte-question__choices">
          {options.map((o, i) => choice(i, !!pick?.chosen.includes(i), () => togglePick(talk, step, i), o.label, o.description))}
          {choice(options.length, ownChosen, () => toggleOwn(talk, step), TALK_WORDS.own)}
        </div>
      )}
      {(options.length === 0 || ownChosen) && (
        <textarea
          ref={field}
          className="cohorte-answer__field"
          aria-label="Your own words"
          readOnly={locked}
          value={own}
          onChange={(e) => writeOwn(talk, step, e.target.value)}
        />
      )}
    </div>
  );
}
