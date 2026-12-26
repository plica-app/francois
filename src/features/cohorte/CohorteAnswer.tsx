// The field and buttons that answer a ticket in the user's words (Figma 85, 90), and what became
// of the last send. Choosing a ticket never moves the focus here.

import { useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { answerTicket, ticketKey, useCohorteStore, writeAnswer } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { ANSWER_WORDS, answerView, chordToSend, isSendChord, relayLine } from './cohorte-answer';
import './cohorte-answer.css';

/** The field grows with its text, up to the CSS `max-height`. */
const BORDERS = 2;

/** `decisions` (the ask block) sit between the field and the answers, so Tab follows the screen;
    the box is then the ask's foot, kept even when empty so a mounted terminal never moves. */
export default function CohorteAnswer({ detail, decisions }: { detail: CohorteTicketDetail; decisions?: ReactNode }) {
  const key = ticketKey(detail);
  const draft = useCohorteStore((s) => s.answers[key]);
  const acting = useCohorteStore((s) => !!s.acting[key]);
  const view = answerView(detail.ask, draft, acting);
  const answers = detail.ask?.answers ?? [];
  const relay = relayLine(detail.id, answers);
  const words = draft?.words ?? '';
  const field = useRef<HTMLTextAreaElement>(null);

  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight + BORDERS}px`;
  }, [words, key]);

  if (!decisions && !view.terminalOnly && !view.field && !view.failure) return null;

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    const { key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat } = e;
    const { isComposing } = e.nativeEvent;
    if (!isSendChord({ key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat, isComposing })) return;
    e.preventDefault();
    // The store holds the button's conditions: blank, too long, busy or sent, nothing goes.
    const answer = chordToSend(detail.ask, draft);
    if (answer) void answerTicket(detail, answer);
  };

  return (
    <div className={decisions ? 'cohorte-answer cohorte-ask__foot' : 'cohorte-answer'}>
      {view.terminalOnly && <p className="cohorte-answer__note">{ANSWER_WORDS.terminalOnly}</p>}
      {view.field && (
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
      )}
      {!!view.problem && <p className="cohorte-answer__note">{view.problem}</p>}
      {!!relay && <p className="cohorte-answer__relay">{relay}</p>}
      {decisions}
      {view.buttons.length > 0 && (
        <div className="cohorte-answer__row">
          {view.buttons.map((b) => (
            <Button
              key={b.answer}
              size="sm"
              variant={b.variant}
              shortcut={b.shortcut}
              busy={b.busy}
              disabled={b.disabled}
              onClick={() => void answerTicket(detail, b.answer)}
            >
              {b.label}
            </Button>
          ))}
        </div>
      )}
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
    </div>
  );
}
