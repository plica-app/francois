// session-questions in the approval zone (PLIC-31): one question at a time, its options, the
// always-open "Something else" field and the Answer button, in the one card that can say yes
// (ui/AskFrame). The transcript only keeps a reminder (./QuestionCard). All selection and submit logic
// is pure in ./question-card.

import { useEffect, useRef, useState, type ReactNode } from 'react';
import type { QuestionOption, SessionQuestion } from '../../../contract/common';
import { sessionAnswerQuestion } from '../../lib/api';
import { revealHidden, shortName } from '../../lib/ask-content';
import { requestReplyAvailable, requestReplyPending, submitRequestReply } from '../../lib/request-replies';
import { useStore } from '../../lib/store';
import { AskFrame, type AskAction } from '../../ui/AskFrame';
import { ClipText } from '../../ui/ClipText';
import { Kbd } from '../../ui/Kbd';
import { InlineMarkdown } from '../conversation/MarkdownView';
import { advanceStep, buildAnswers, displayLabel, initialSelections, isRecommended, nextStep, pickOption, sectionComplete, setFreeText, submitAnswers, type SectionSelection } from './question-card';
import './questions.css';

export default function QuestionZone({ sessionId, blockId, questions, head, replaces }: { sessionId: string; blockId: string; questions: SessionQuestion[]; head?: ReactNode; replaces?: boolean }): JSX.Element | null {
  const [sel, setSel] = useState<SectionSelection[]>(() => initialSelections(questions));
  const [step, setStep] = useState(0);
  // PLIC-31 V7-1: the questions the person answered from the screen. The others are never sent.
  const [answered, setAnswered] = useState<ReadonlySet<number>>(new Set());
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const other = useRef<HTMLInputElement>(null);
  const meta = useStore((s) => s.sessions.find((x) => x.id === sessionId));
  const session = () => useStore.getState().sessions.find((s) => s.id === sessionId);

  const hasSecrets = questions.some((q) => q.isSecret);
  const writable = requestReplyPending(meta, blockId);
  useEffect(() => {
    // A secret must not linger in card state once the card can no longer send it.
    if (hasSecrets && !writable) setSel(initialSelections(questions));
  }, [hasSecrets, writable, questions]);

  const total = questions.length;
  const shown = Math.min(step, Math.max(0, total - 1));
  const q = questions[shown];
  // One reply at a time, whatever the hand: state would only say so at the next render.
  const inFlight = useRef(false);
  if (q === undefined) return null;
  const cur = sel[shown] ?? { selected: [], freeText: '' };

  // The one way out of a question: the answer to a question that was not shown is never sent.
  const answer = () => {
    if (inFlight.current || !requestReplyAvailable(session(), blockId)) return;
    const to = advanceStep(sel, shown, answered);
    if (to.kind === 'blocked') return;
    setAnswered(new Set([...answered, shown]));
    if (to.kind === 'next') return setStep(to.step);
    setError(null);
    void submitAnswers({
      answers: buildAnswers(questions, sel),
      answer: (answers) => submitRequestReply(session(), blockId, () => sessionAnswerQuestion(sessionId, blockId, answers)),
      setInFlight: (on) => {
        inFlight.current = on;
        setSending(on);
      },
      isResolved: () => !requestReplyPending(session(), blockId),
      log: (m) => {
        console.error(hasSecrets ? 'Could not submit question answer.' : m);
        setError('The answer could not be sent. Try again.');
      },
      onSubmitted: () => {
        if (hasSecrets) setSel(initialSelections(questions));
      },
    });
  };

  const pick = (label: string) => {
    if (!sending) setSel((s) => pickOption(questions, s, shown, label));
  };
  const allowsOther = q.options.length === 0 || q.isOther !== false;
  // Figma 02 keycaps: `1`–`N` pick an option, `N+1` jumps into "Something else".
  const onHotkey = (key: string) => {
    if (!/^[1-9]$/.test(key)) return null;
    const n = Number(key) - 1;
    if (n < q.options.length) return () => pick(q.options[n]!.label);
    return n === q.options.length && allowsOther ? () => other.current?.focus() : null;
  };

  const last = nextStep(sel, shown, answered) === null;
  const actions: AskAction[] = [
    { id: 'answer', label: last ? (total > 1 ? `Answer ${total}` : 'Answer') : 'Next', grants: true, variant: 'attention', hotkey: 'Enter', busy: sending, disabled: !sectionComplete(cur), run: answer },
  ];
  if (shown > 0) actions.push({ id: 'back', label: 'Back', grants: false, variant: 'ghost', disabled: sending, run: () => setStep(shown - 1) });

  // FR-17, V8-3: the preview of a chosen option is a part of the answer, so it is read like the rest.
  const previews = q.options.filter((o) => o.preview && cur.selected.includes(o.label)).map((o) => revealHidden(o.preview!));

  return (
    <AskFrame
      key={shown}
      request={`${blockId}\n${shown}`}
      kind="question"
      title="The agent asks you"
      head={head}
      replaces={replaces}
      name={total > 1 ? `Question ${shown + 1} of ${total}` : 'Question'}
      from={`asked by ${shortName(meta?.name ?? 'a session')}`}
      text={JSON.stringify(q)}
      lead={revealHidden(q.question)}
      actions={actions}
      error={error}
      after={previews.length > 0 ? { label: 'Preview of your choice', text: previews.join('\n\n') } : null}
      keys
      onHotkey={onHotkey}
      field={allowsOther && <OtherField q={q} inputRef={other} value={cur.freeText} disabled={sending} onChange={(text) => setSel((s) => setFreeText(questions, s, shown, text))} />}
    >
      {/* Backticks in the question set as code (inline markdown). */}
      <div className="qzone__title">
        <InlineMarkdown text={revealHidden(q.question)} addresses />
      </div>
      {q.options.length > 0 && (
        <div className="qcard__options" role={q.multiSelect ? 'group' : 'radiogroup'} aria-label={revealHidden(q.header || q.question)}>
          {q.options.map((o, i) => (
            // Keyed by index, not label: FR-7 renders options verbatim, so two
            // identical labels are possible and must not collide.
            <Option key={i} o={o} index={i} multi={q.multiSelect} chosen={cur.selected.includes(o.label)} disabled={sending} onPick={() => pick(o.label)} />
          ))}
        </div>
      )}
    </AskFrame>
  );
}

function Option({ o, index, multi, chosen, disabled, onPick }: { o: QuestionOption; index: number; multi: boolean; chosen: boolean; disabled: boolean; onPick: () => void }) {
  return (
    <button type="button" role={multi ? 'checkbox' : 'radio'} aria-checked={chosen} className={'qcard__option' + (chosen ? ' qcard__option--on' : '')} disabled={disabled} onClick={onPick}>
      <span className={multi ? 'qcard__check' : 'qcard__radio'} aria-hidden />
      <span className="qcard__text">
        <span className="qcard__option-title">
          <span className="qcard__option-label">
            <ClipText text={displayLabel(revealHidden(o.label))} />
          </span>
          {isRecommended(o) && <span className="qcard__rec">Recommended</span>}
        </span>
        {o.description !== '' && (
          <span className="qcard__desc">
            <InlineMarkdown text={revealHidden(o.description)} addresses />
          </span>
        )}
      </span>
      {index < 9 && <Kbd keys={String(index + 1)} />}
    </button>
  );
}

function OtherField({ q, inputRef, value, disabled, onChange }: { q: SessionQuestion; inputRef: React.RefObject<HTMLInputElement>; value: string; disabled: boolean; onChange: (text: string) => void }) {
  const ordinal = q.options.length + 1;
  return (
    <label className={'qcard__other' + (value.trim() !== '' ? ' qcard__other--on' : '')}>
      <input
        ref={inputRef}
        className="qcard__other-input"
        type={q.isSecret ? 'password' : 'text'}
        aria-label={revealHidden(q.header || q.question)}
        autoComplete="off"
        placeholder={q.options.length === 0 ? 'Type your answer' : 'Something else — type your own answer'}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== 'Escape') return; // ⏎ answers: ui/AskFrame has it.
          // §3 flow 4: Escape empties the field and hands focus back.
          e.preventDefault();
          onChange('');
          e.currentTarget.blur();
        }}
      />
      {q.options.length > 0 && ordinal <= 9 && <Kbd keys={String(ordinal)} />}
    </label>
  );
}
