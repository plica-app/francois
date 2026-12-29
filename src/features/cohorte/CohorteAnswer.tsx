// The field for the user's words (Figma 108, 109), in the tab that holds the ask; its buttons are
// in the bar (useCohorteAnswer.tsx). Choosing a ticket never moves the focus here.

import { useEffect, type KeyboardEvent } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { answerTicket, consumeFocusField, useCohorteStore, writeAnswer } from '../../lib/cohorteStore';
import { ANSWER_WORDS, chordToSend, isSendChord, relayLine } from './cohorte-answer';
import { useAnswer } from './useCohorteAnswer';
import { useGrowingField } from './useGrowingField';
import './cohorte-answer.css';

/** The textarea, what is wrong with its words and, at checkpoint 1, the command they are relayed to. */
export default function CohorteAnswerField({ detail }: { detail: CohorteTicketDetail }) {
  const { key, draft, view } = useAnswer(detail);
  const asked = useCohorteStore((s) => s.wordsAsked === key);
  const focusField = useCohorteStore((s) => s.focusField);
  const words = draft?.words ?? '';
  const field = useGrowingField(words, key);
  const relay = relayLine(detail.id, detail.ask?.answers ?? []);

  useEffect(() => {
    if (!focusField) return;
    field.current?.scrollIntoView({ block: 'nearest' });
    field.current?.focus({ preventScroll: true });
    consumeFocusField();
  }, [focusField, field]);

  if (!view.field) return null;

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    const { key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat } = e;
    const { isComposing } = e.nativeEvent;
    if (!isSendChord({ key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat, isComposing })) return;
    e.preventDefault();
    // The store holds the button's conditions: blank, too long, busy or sent, nothing goes.
    const answer = chordToSend(detail.ask, draft);
    if (answer) void answerTicket(detail, answer);
  };

  const problem = view.problem ?? (asked && words.trim() === '' ? ANSWER_WORDS.writeFirst : null);
  return (
    <div className="cohorte-answer">
      <textarea
        ref={field}
        className="cohorte-answer__field"
        aria-label={ANSWER_WORDS.field}
        placeholder={view.field.placeholder}
        readOnly={view.field.readOnly}
        value={words}
        onChange={(e) => writeAnswer(detail, e.target.value)}
        onKeyDown={onKeyDown}
      />
      {!!problem && (
        <p className="cohorte-answer__note" role="status">
          {problem}
        </p>
      )}
      {!!relay && <p className="cohorte-answer__relay">{relay}</p>}
    </div>
  );
}

