// One question of a stage (frame L110): its choices, none chosen beforehand, then the user's own
// words. Choosing sends nothing. Texts are formatted; what is sent is their source (FR-4).

import type { CohorteStageQuestion as StageQuestion } from '../../../contract/cohorte-tickets';
import { unusedPart, type QuestionDraft } from '../../lib/cohorte-requests';
import { pickFromLink, QUESTION_WORDS } from './cohorte-question';
import { CohorteInline, CohorteText } from './CohorteText';
import { useGrowingField } from './useGrowingField';
import './cohorte-detail.css';
import './cohorte-question.css';
import './cohorte-answer.css';

export interface CohorteStageQuestionProps {
  /** Unique on the page: names the radios and labels the group. */
  id: string;
  question: StageQuestion;
  index: number;
  total: number;
  answer: QuestionDraft;
  /** Why the words cannot be sent. */
  problem: string | null;
  locked: boolean;
  onChoose: (option: number) => void;
  onWords: (words: string) => void;
}

export default function CohorteStageQuestion(props: CohorteStageQuestionProps) {
  const { id, question, index, total, answer, problem, locked, onChoose, onWords } = props;
  const { header, multiSelect, options } = question;
  const field = useGrowingField(answer.words, id);
  const unused = unusedPart(question, answer);
  const textId = `${id}-text`;

  return (
    <div className="cohorte-stage" role="group" aria-labelledby={textId}>
      <div className="cohorte-stage__head">
        {total > 1 && (
          <p className="cohorte-stage__quiet">
            {index + 1} of {total}
          </p>
        )}
        {!!header && (
          <p className="cohorte-stage__quiet">
            <CohorteInline text={header} />
          </p>
        )}
        <CohorteText className="cohorte-stage__text" id={textId} text={question.question} />
        {multiSelect && <p className="cohorte-stage__quiet">{QUESTION_WORDS.multi}</p>}
      </div>
      {options.length > 0 && (
        <div className={unused === 'choice' ? 'cohorte-stage__choices cohorte-stage__unused' : 'cohorte-stage__choices'}>
          {options.map((o, i) => {
            const checked = answer.chosen.includes(i);
            return (
              <label key={i} className={checked ? 'cohorte-option cohorte-option--chosen' : 'cohorte-option'} onClick={pickFromLink}>
                <input
                  type={multiSelect ? 'checkbox' : 'radio'}
                  name={id}
                  checked={checked}
                  disabled={locked}
                  onChange={() => onChoose(i)}
                  // A radio already checked fires no change: a click on it makes it the answer again.
                  onClick={multiSelect || !checked ? undefined : () => onChoose(i)}
                />
                <div className="cohorte-option__body">
                  <span className="cohorte-option__label">
                    <CohorteInline text={o.label} />
                    {o.recommended && <span className="cohorte-option__recommended">{QUESTION_WORDS.recommended}</span>}
                  </span>
                  {!!o.description && <CohorteText className="cohorte-option__description" text={o.description} />}
                </div>
              </label>
            );
          })}
        </div>
      )}
      {unused === 'choice' && <p className="cohorte-stage__quiet">{QUESTION_WORDS.wordsWin}</p>}
      <label className="cohorte-stage__own">
        <span className="cohorte-plan__label">{options.length > 0 ? QUESTION_WORDS.orOwn : QUESTION_WORDS.own}</span>
        <textarea
          ref={field}
          className={
            unused === 'words'
              ? 'cohorte-answer__field cohorte-stage__field cohorte-stage__unused'
              : 'cohorte-answer__field cohorte-stage__field'
          }
          placeholder={QUESTION_WORDS.placeholder}
          readOnly={locked}
          value={answer.words}
          onChange={(e) => onWords(e.target.value)}
        />
      </label>
      {unused === 'words' && <p className="cohorte-stage__quiet">{QUESTION_WORDS.choiceWins}</p>}
      {!!problem && (
        <p className="cohorte-stage__quiet" role="status">
          {problem}
        </p>
      )}
    </div>
  );
}
