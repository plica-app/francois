// What takes the bar's row while a decision is in hand (FR-11 to FR-14): Cohorte's confirmation, the
// words of a reframe or a defer, or what Francois does not answer. Only these buttons say yes.

import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { wordsProblem, type CohorteAnswerFailure } from '../../lib/cohorte-answers';
import { decisionOffered, mayStartWords, shownAsks, type DecisionHand, type WordsDecision } from '../../lib/cohorte-confirm';
import {
  cancelDecision,
  confirmDecision,
  openTerminalFor,
  startDecision,
  useCohorteStore,
  writeDecisionWords,
} from '../../lib/cohorteStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button } from '../../ui/Button';
import { CONFIRM_SENTENCES, DECISION_VERBS, failureText, UNEXPECTED } from './cohorte-decisions';
import { useGrowingField } from './useGrowingField';
import './cohorte-answer.css';
import './cohorte-detail.css';
import './cohorte-terminal.css';
import './cohorte-ticket.css';

/** Words that fit beside the sentence; longer ones, or several lines, sit above the row. */
const INLINE_MAX = 80;

const cancel = () => void cancelDecision();

/** A held key repeats its click: it must not confirm. */
const ignoreRepeat = (e: KeyboardEvent<HTMLDivElement>) => {
  if (e.repeat && (e.key === 'Enter' || e.key === ' ')) e.preventDefault();
};

export function ConfirmView({ hand }: { hand: Extract<DecisionHand, { phase: 'confirm' | 'sending' }> }) {
  const { decision, phase } = hand;
  const asks = shownAsks(hand.asks);
  const sending = phase === 'sending';
  const root = useRef<HTMLDivElement>(null);
  const sentenceId = useId();
  const asksId = useId();
  const block = asks.includes('\n') || asks.length > INLINE_MAX;
  useDismiss(root, { onEscape: cancel, enabled: !sending });

  // *Cancel* first; while sending both buttons are disabled, the dialog holds the focus.
  useEffect(() => {
    const target = sending ? root.current : root.current?.querySelector<HTMLElement>('button');
    target?.focus();
  }, [sending]);

  return (
    <div
      ref={root}
      className="cohorte-confirm"
      role="alertdialog"
      aria-labelledby={sentenceId}
      aria-describedby={asksId}
      tabIndex={-1}
    >
      <p id={sentenceId} className="cohorte-confirm__sentence">
        {CONFIRM_SENTENCES[decision] ?? `${DECISION_VERBS[decision]}?`}
      </p>
      {/* Scrolls past 8 lines, so the keyboard can reach it. */}
      <p id={asksId} className={block ? 'cohorte-confirm__asks cohorte-confirm__asks--block' : 'cohorte-confirm__asks'} tabIndex={block ? 0 : undefined}>
        {asks}
      </p>
      <div className="cohorte-confirm__buttons" onKeyDown={ignoreRepeat}>
        <Button size="sm" disabled={sending} onClick={cancel}>
          Cancel
        </Button>
        {/* Not drawn disabled during its first 0.8 s: the store ignores the click. */}
        <Button size="sm" variant="attention" busy={sending} onClick={() => void confirmDecision()}>
          {DECISION_VERBS[decision]}
        </Button>
      </div>
    </div>
  );
}

interface WordsProps {
  detail: CohorteTicketDetail;
  decision: WordsDecision;
  words: string;
  busy: boolean;
  failure: CohorteAnswerFailure | undefined;
}

export function WordsView({ detail, decision, words, busy, failure }: WordsProps) {
  const root = useRef<HTMLDivElement>(null);
  const field = useGrowingField(words, decision);
  const problem = wordsProblem(words);
  useDismiss(root, { onEscape: cancel, enabled: !busy });

  // Again after a refusal: the click on the verb left the focus on the body.
  useEffect(() => {
    field.current?.focus();
  }, [field, failure]);

  return (
    <div ref={root} className="cohorte-decide-words">
      <div className="cohorte-section__head">
        <label className="cohorte-plan__label" htmlFor="cohorte-decision-words">
          Your words
        </label>
        <span className="cohorte-words__hint">{decision === 'reframe' ? 'required' : 'optional'}</span>
      </div>
      <textarea
        id="cohorte-decision-words"
        ref={field}
        className="cohorte-answer__field"
        readOnly={busy}
        value={words}
        onChange={(e) => writeDecisionWords(decision, e.target.value)}
      />
      {!!problem && (
        <p className="cohorte-answer__note" role="status">
          {problem}
        </p>
      )}
      {failure && (
        <p className="cohorte-answer__failure" role="alert">
          {failureText(failure)}
        </p>
      )}
      <div className="cohorte-confirm__buttons" onKeyDown={ignoreRepeat}>
        <Button size="sm" disabled={busy} onClick={cancel}>
          Cancel
        </Button>
        <Button
          size="sm"
          variant="attention"
          busy={busy}
          disabled={!decisionOffered(detail, decision) || !mayStartWords(decision, words)}
          onClick={() => void startDecision(detail, decision)}
        >
          {DECISION_VERBS[decision]}
        </Button>
      </div>
    </div>
  );
}

export function UnexpectedView({ hand }: { hand: Extract<DecisionHand, { phase: 'unexpected' }> }) {
  const root = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const opening = useCohorteStore((s) => s.deciding !== null);
  const error = useCohorteStore((s) => s.decideError);

  // The verb that held the focus is gone.
  useEffect(() => {
    root.current?.querySelector<HTMLElement>('button')?.focus();
  }, []);

  return (
    <div ref={root} className="cohorte-unexpected" role="group" aria-labelledby={titleId}>
      <p id={titleId} className="cohorte-confirm__sentence" role="alert">
        {UNEXPECTED.title}
      </p>
      <pre className="cohorte-unexpected__says" tabIndex={0}>{hand.says}</pre>
      <p className="cohorte-unexpected__note">{hand.confirmed ? UNEXPECTED.confirmed : UNEXPECTED.untouched}</p>
      {error !== null && (
        <p className="cohorte-decisions__error" role="alert">
          {error}
        </p>
      )}
      <div className="cohorte-confirm__buttons">
        <Button size="sm" variant="ghost" onClick={cancel}>
          Dismiss
        </Button>
        <Button size="sm" variant="attention" busy={opening} onClick={() => void openTerminalFor()}>
          Open the terminal
        </Button>
      </div>
    </div>
  );
}
