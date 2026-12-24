import { questionAnswerKey } from '../../lib/question-answers';
import { requestReplyAvailable, requestReplyPending, submitRequestReply } from '../../lib/request-replies';
import { useStore } from '../../lib/store';
// session-questions — question card renderer for the SESSION transcript, drawn
// to Graphite & Signal (Figma 02 "Question / Pending", 03 "Question / Answered").
// A pending card shows ONE question at a time — head (`Question · 1 of 2` +
// Accept recommended), the question as a title, the options as full-width rows
// with a radio/checkbox and a keycap, the always-open "Something else" field,
// and a footer with the Answer button. An answered card collapses to one
// record per question. All selection/submit logic is pure in ./question-card
// (unit-tested); this file is DOM assembly + card-local UI state.

import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';
import type { QuestionOption, SessionQuestion } from '../../../contract/common';
import type { QuestionConversationBlock } from '../../../contract/session-questions';
import { sessionAnswerQuestion } from '../../lib/api';
import { revealHidden } from '../../lib/ask-content';
import { useAskGuard, useAskKeys, useUnseen } from '../../lib/hooks/useAskGuard';
import { Button } from '../../ui/Button';
import { Kbd } from '../../ui/Kbd';
import { ReadBlock } from '../../ui/ReadBlock';
import { StateIcon } from '../../ui/StateIcon';
import { InlineMarkdown } from '../conversation/MarkdownView';
import {
    acceptRecommended,
    advanceStep,
    answerSummary,
    buildAnswers,
    displayLabel,
    initialSelections,
    isRecommended,
    isRecommendedSelection,
    nextStep,
    pickOption,
    questionHeading,
    recommendedCount,
    sectionComplete,
    setFreeText,
    submitAnswers,
    type SectionSelection,
} from './question-card';
import './questions.css';

export default function QuestionCard({
  b: block,
  sessionId,
}: {
  b: QuestionConversationBlock;
  sessionId: string;
}) {
  if (block.state !== 'pending') return <ResolvedQuestion block={block} />;
  return <PendingQuestion block={block} sessionId={sessionId} />;
}

// ---------- answered / cancelled (Figma 03) ----------

function ResolvedQuestion({ block }: { block: QuestionConversationBlock }) {
  const cancelled = block.state === 'cancelled';
  return (
    <div className={'qdone' + (cancelled ? ' qdone--cancelled' : '')}>
      {block.questions.map((q, i) => {
        // FR-19: the record is rebuilt from the persisted answer string, so it
        // survives hydration with no card-local state.
        const summary = cancelled ? null : answerSummary(q, block.answers?.[questionAnswerKey(q)]);
        return (
          <div key={q.id ?? i} className="qdone__item">
            <div className="qdone__head">
              <StateIcon kind={cancelled ? 'idle' : 'done'} size={14} className="qdone__glyph" />
              <span className="qdone__q">
                <InlineMarkdown text={revealHidden(q.question)} />
              </span>
              {i === 0 && <span className="qdone__meta">{cancelled ? 'cancelled' : 'answered'}</span>}
            </div>
            {summary !== null && summary.text !== '' && (
              <div className="qdone__answer">
                <span className="qdone__value">{revealHidden(summary.text)}</span>
                {summary.recommended && <span className="qdone__note">· recommended</span>}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

// ---------- pending (Figma 02) ----------

function PendingQuestion({ block, sessionId }: { block: QuestionConversationBlock; sessionId: string }) {
  const [sel, setSel] = useState<SectionSelection[]>(() => initialSelections(block.questions));
  const [step, setStep] = useState(0);
  // PLIC-31 V7-1: the questions the person answered from the screen. The others are never sent.
  const [answered, setAnswered] = useState<ReadonlySet<number>>(new Set());
  const [inFlight, setInFlight] = useState(false);
  const [hovered, setHovered] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const headRef = useRef<HTMLDivElement>(null);
  const otherRef = useRef<HTMLInputElement>(null);
  const footRef = useRef<HTMLDivElement>(null);

  // FR-21 race check: the failure path must not re-enable a card an event
  // already resolved. Ref, so the async submit sees the CURRENT block state.
  const resolvedRef = useRef(false);
  resolvedRef.current = !requestReplyPending(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId);

  const meta = useStore((s) => s.sessions.find((session) => session.id === sessionId));
  const writable = requestReplyPending(meta, block.blockId);
  const hasSecrets = block.questions.some((q) => q.isSecret);
  useEffect(() => {
    // A secret must not linger in card state once the card can no longer send it.
    if (hasSecrets && !writable) setSel(initialSelections(block.questions));
  }, [hasSecrets, writable, block.questions]);
  const interactive = writable && !inFlight;

  const total = block.questions.length;
  const shown = Math.min(step, Math.max(0, total - 1));
  const q = block.questions[shown];
  const cur = sel[shown] ?? { selected: [], freeText: '' };
  const recCount = q === undefined ? 0 : recommendedCount([q]);
  // PLIC-31 V6-1, V7-1, V7-5: *Accept recommended* and *Answer* both answer, so they wait like an
  // Allow does — from the start again at each question, and until all of its text was on screen.
  const asked = `${block.blockId}\n${shown}`;
  const head = useAskGuard(asked, headRef);
  const foot = useAskGuard(asked, footRef);
  const { unseen, missing, report } = useUnseen();

  const submit = useCallback(
    (answers: Record<string, string>) =>
      interactive &&
      requestReplyAvailable(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId) &&
      submitAnswers({
        answers,
        answer: (ans) =>
          submitRequestReply(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId, () =>
            sessionAnswerQuestion(sessionId, block.blockId, ans),
          ),
        setInFlight,
        isResolved: () => resolvedRef.current,
        log: (m) => console.error(hasSecrets ? 'Could not submit question answer.' : m),
        onSubmitted: () => {
          if (hasSecrets) setSel(initialSelections(block.questions));
        },
      }),
    [interactive, sessionId, block.blockId, block.questions, hasSecrets],
  );

  // The one way out of a question: the answer to a question that was not shown is never sent.
  const settle = (picks: SectionSelection[]) => {
    const to = advanceStep(picks, shown, answered);
    if (to.kind === 'blocked') return;
    setAnswered(new Set([...answered, shown]));
    if (to.kind === 'next') setStep(to.step);
    else void submit(buildAnswers(block.questions, picks));
  };

  const all = acceptRecommended(block.questions, sel);
  // Its preview is on the card only once the option is chosen (PLIC-31 V8-3).
  const hiddenPick = q !== undefined && q.options.some((o) => o.preview && all[shown]?.selected.includes(o.label) && !cur.selected.includes(o.label));

  const answer = () => {
    if (interactive && !unseen && foot.accepts()) settle(sel);
  };

  const acceptShown = () => {
    if (!interactive || unseen || hiddenPick || !head.accepts()) return;
    const next = sel.map((s, i) => (i === shown ? (all[i] ?? s) : s));
    setSel(next);
    settle(next);
  };

  const pick = useCallback(
    (label: string) => {
      if (!interactive) return;
      setSel((s) => pickOption(block.questions, s, shown, label));
    },
    [interactive, block.questions, shown],
  );

  const allowsOther = q !== undefined && (q.options.length === 0 || q.isOther !== false);

  // Figma 02 keycaps: `1`–`N` pick an option, `N+1` jumps into "Something else", ⏎ answers. They go
  // through the one listener of lib/ask-keys, which also keeps them off while another request waits.
  const { keys } = useAskKeys({
    sessionId,
    blockId: block.blockId,
    ref: rootRef,
    enabled: interactive && q !== undefined,
    act: (key) => {
      if (q === undefined) return null;
      // ⏎ on the roster opens the highlighted row — leave it to pane [1].
      if (key === 'Enter') return useStore.getState().focusedPane === 'main' ? answer : null;
      if (!/^[1-9]$/.test(key)) return null;
      const n = Number(key) - 1;
      if (n < q.options.length) return () => pick(q.options[n]!.label);
      return n === q.options.length && allowsOther ? () => otherRef.current?.focus() : null;
    },
  });

  if (q === undefined) return null;

  const lastStep = nextStep(sel, shown, answered) === null;
  const canAnswer = interactive && foot.armed && !unseen && sectionComplete(cur);
  const multiStep = total > 1;
  // FR-17: beneath the options, the preview of each chosen one — a part of the answer, so it is read
  // like the rest (PLIC-31 V8-3) — then that of the one under the pointer, which is only a look.
  const previews = q.options.flatMap((o, i) => {
    const chosen = cur.selected.includes(o.label);
    return o.preview && (chosen || (interactive && hovered === o.label)) ? [{ i, chosen, text: revealHidden(o.preview) }] : [];
  }).sort((a, b) => Number(b.chosen) - Number(a.chosen));

  return (
    <div
      ref={rootRef}
      className={'qcard' + (inFlight ? ' qcard--inflight' : '')}
      // A held ⏎ answers one question, not the next ones too.
      onKeyDownCapture={(e) => {
        if (e.key !== 'Enter' || !e.repeat) return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <div ref={headRef} className="qcard__head">
        <StateIcon kind="question" size={14} />
        <span className="qcard__label">{questionHeading(shown, total)}</span>
        {recCount > 0 && (
          <button type="button" className="qcard__accept" disabled={!interactive || !head.armed || unseen || hiddenPick} title={hiddenPick ? 'Choose the recommended option first, to see its preview' : undefined} onClick={acceptShown}>
            Accept recommended
            {keys && canAnswer && isRecommendedSelection(block.questions, sel) && lastStep && <Kbd keys="⏎" />}
          </button>
        )}
      </div>

      {/* Backticks in the question set as code (inline markdown). */}
      <ReadBlock key={`q${shown}`} text={revealHidden(q.question)} className="scz qcard__title" noteClassName="qcard__hint" onSeen={(seen) => report('question', seen)}>
        <InlineMarkdown text={revealHidden(q.question)} addresses />
      </ReadBlock>

      {q.options.length > 0 && (
        <ReadBlock key={`o${shown}`} text={q.options.map((o) => `${o.label}\n${o.description}`).join('\n')} className="scz qcard__choices" noteClassName="qcard__hint" onSeen={(seen) => report('options', seen)}>
          <div className="qcard__options" role={q.multiSelect ? 'group' : 'radiogroup'} aria-label={revealHidden(q.header || q.question)}>
            {q.options.map((o, oi) => (
              <Option
                // Keyed by index, not label: FR-7 renders options verbatim, so two
                // identical labels are possible and must not collide.
                key={oi}
                o={o}
                index={oi}
                multi={q.multiSelect}
                chosen={cur.selected.includes(o.label)}
                interactive={interactive}
                keycap={keys}
                onPick={() => pick(o.label)}
                onHover={setHovered}
              />
            ))}
          </div>
        </ReadBlock>
      )}

      {allowsOther && (
        <OtherField
          q={q}
          inputRef={otherRef}
          value={cur.freeText}
          ordinal={q.options.length + 1}
          interactive={interactive}
          keycap={keys}
          onChange={(text) => setSel((s) => setFreeText(block.questions, s, shown, text))}
          onSubmit={answer}
        />
      )}

      {previews.map((p) => (
        <ReadBlock key={`p${shown}-${p.i}-${p.chosen}`} text={p.text} className="scz qcard__preview" noteClassName="qcard__hint" onSeen={p.chosen ? (seen) => report(`preview ${p.i}`, seen) : undefined} />
      ))}

      <div ref={footRef} className="qcard__foot">
        <span className="qcard__hint">
          {missing ? 'Part of this question was not on screen long enough: scroll through it, resting on each part, to answer' : block.blocking === false ? 'The session keeps going while this waits' : 'Session is paused until you answer'}
        </span>
        {multiStep && shown > 0 && (
          <Button variant="ghost" className="qcard__back" disabled={!interactive} onClick={() => setStep(shown - 1)}>
            Back
          </Button>
        )}
        <Button
          variant="attention"
          className="qcard__answer"
          shortcut={keys && canAnswer ? '⏎' : undefined}
          disabled={!canAnswer}
          onClick={answer}
        >
          {lastStep ? (multiStep ? `Answer ${total}` : 'Answer') : 'Next'}
        </Button>
      </div>
    </div>
  );
}

function Option({
  o,
  index,
  multi,
  chosen,
  interactive,
  keycap,
  onPick,
  onHover,
}: {
  o: QuestionOption;
  index: number;
  multi: boolean;
  chosen: boolean;
  interactive: boolean;
  /** Its digit works now. */
  keycap: boolean;
  onPick: () => void;
  onHover: (label: string | null) => void;
}) {
  return (
    <button
      type="button"
      role={multi ? 'checkbox' : 'radio'}
      aria-checked={chosen}
      className={'qcard__option' + (chosen ? ' qcard__option--on' : '')}
      disabled={!interactive}
      onClick={onPick}
      onMouseEnter={interactive ? () => onHover(o.label) : undefined}
      onMouseLeave={interactive ? () => onHover(null) : undefined}
    >
      <span className={multi ? 'qcard__check' : 'qcard__radio'} aria-hidden />
      <span className="qcard__text">
        <span className="qcard__option-title">
          <span className="qcard__option-label">{displayLabel(revealHidden(o.label))}</span>
          {isRecommended(o) && <span className="qcard__rec">Recommended</span>}
        </span>
        {o.description !== '' && (
          <span className="qcard__desc">
            <InlineMarkdown text={revealHidden(o.description)} addresses />
          </span>
        )}
      </span>
      {keycap && index < 9 && <Kbd keys={String(index + 1)} />}
    </button>
  );
}

function OtherField({
  q,
  inputRef,
  value,
  ordinal,
  interactive,
  keycap,
  onChange,
  onSubmit,
}: {
  q: SessionQuestion;
  inputRef: RefObject<HTMLInputElement>;
  value: string;
  ordinal: number;
  interactive: boolean;
  keycap: boolean;
  onChange: (text: string) => void;
  onSubmit: () => void;
}) {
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
        disabled={!interactive}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            onSubmit();
          } else if (e.key === 'Escape') {
            // §3 flow 4: Escape empties the field and hands focus back.
            e.preventDefault();
            onChange('');
            e.currentTarget.blur();
          }
        }}
      />
      {keycap && q.options.length > 0 && ordinal <= 9 && <Kbd keys={String(ordinal)} />}
    </label>
  );
}
