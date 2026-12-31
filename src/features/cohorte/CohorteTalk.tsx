// A conversation with the product owner beside the list (frames 94 / L94): the need, what the
// product owner asks or says, and what comes next. The written texts are formatted. Only a click,
// or the chord where there is one button, sends anything (SEC-1, FR-14).

import { useCallback, useEffect, useRef, type KeyboardEvent } from 'react';
import type { CohorteTalk as Talk } from '../../../contract/cohorte-tickets';
import { canSend, wordsProblem } from '../../lib/cohorte-answers';
import { dropTalk, goStep, questionKey, sendReply, setFree, talkKey, writeReply } from '../../lib/cohorte-talks';
import { askStop, backToTickets, cancelStop, useCohorteStore } from '../../lib/cohorteStore';
import { useDismiss } from '../../lib/hooks/useDismiss';
import { Button } from '../../ui/Button';
import { StateIcon } from '../../ui/StateIcon';
import { AttentionBlock } from '../../ui/StepRow';
import { Tag } from '../../ui/Tag';
import { rowStateKind } from '../../lib/cohorte-rows';
import { isSendChord } from './cohorte-answer';
import { durationText } from './cohorte-flow';
import { composeReply, failureText, hasAnswer, ownerLabel, replyMode, talkClock, TALK_WORDS } from './cohorte-talk';
import CohorteTalkQuestion from './CohorteTalkQuestion';
import { CohorteParts, CohorteText } from './CohorteText';
import { useGrowingField } from './useGrowingField';
import './cohorte-detail.css';
import './cohorte-answer.css';
import './cohorte-talk.css';

const LINE_STATE = { writing: 'running', failed: 'failed', lost: 'failed' } as const;

export default function CohorteTalk({ talk, projectName, now }: { talk: Talk; projectName: string; now: number }) {
  const key = talkKey(talk);
  const draft = useCohorteStore((s) => s.talkDrafts[key]);
  const confirming = useCohorteStore((s) => s.confirming);
  const atList = useCohorteStore((s) => s.atList);
  const back = useRef<HTMLDivElement>(null);
  const foot = useRef<HTMLDivElement>(null);
  const question = useRef<HTMLDivElement>(null);
  /** Set by a click that changes what is asked: it then takes the focus. Choosing a row never does. */
  const moved = useRef(false);

  const mode = replyMode(talk, draft);
  const count = talk.questions.length;
  const step = Math.min(draft?.step ?? 0, Math.max(0, count - 1));
  const words = draft?.words ?? '';
  const field = useGrowingField(words, key);
  const busy = draft?.status === 'busy';
  const locked = draft !== undefined && draft.status !== 'editing';
  const replying = busy && draft?.action === 'reply';
  const dropping = busy && draft?.action === 'drop';
  const open = (confirming && !locked) || dropping;

  const picks = talk.questions.map((_, i) => draft?.picks[i]);
  const own = talk.questions.map((q) => draft?.own[questionKey(q)] ?? '');
  const last = step === count - 1;
  const composed = mode === 'questions' ? composeReply(talk.questions, picks, own) : '';
  let problem: string | null = null;
  if (mode === 'field') problem = wordsProblem(words);
  else if (mode === 'questions') problem = wordsProblem(last ? composed : own[step]);
  const answered = mode === 'questions' && hasAnswer(talk.questions[step], picks[step], own[step]);
  const ready = mode === 'field' ? canSend(words) : answered && !problem && (!last || canSend(composed));

  const move = (to: () => void) => {
    moved.current = true;
    to();
  };

  const send = () => {
    if (mode === 'field') void sendReply(talk, words);
    else if (ready && last) void sendReply(talk, composed);
    else if (ready) move(() => goStep(talk, step + 1));
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // The drop confirmation has no *Reply* button, so the chord sends nothing either.
    if (open) return;
    const { key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat } = e;
    const { isComposing } = e.nativeEvent;
    if (!isSendChord({ key: pressed, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat, isComposing })) return;
    e.preventDefault();
    send();
  };

  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    (mode === 'field' ? field.current : question.current)?.focus();
  }, [mode, step, field]);

  // On a narrow screen the chosen row is gone: the focus follows to *Back*, only drawn there.
  useEffect(() => {
    const button = back.current?.querySelector('button');
    if (!atList && button && button.offsetParent !== null) button.focus();
  }, [atList]);

  // *Keep it* takes the focus when the confirmation opens, *Drop this ticket* gets it back.
  const wasOpen = useRef(false);
  useEffect(() => {
    if (open === wasOpen.current) return;
    wasOpen.current = open;
    const selector = open ? '.cohorte-talk__confirm button:not(:disabled)' : '.cohorte-talk__drop button';
    foot.current?.querySelector<HTMLButtonElement>(selector)?.focus();
  }, [open]);

  const close = useCallback(() => cancelStop(), []);
  useDismiss(foot, { onEscape: close, enabled: open && !dropping });

  const state = LINE_STATE[talk.state as keyof typeof LINE_STATE] ?? 'waiting';
  const figure =
    talk.since === undefined ? '' : mode === 'writing' ? durationText(now - talk.since) : talkClock(talk.since);
  const canDrop = talk.state !== 'filed';

  const actions = canDrop && (
    <div ref={foot} className="cohorte-talk__foot">
      {open ? (
        <div className="cohorte-talk__row cohorte-talk__confirm" role="group" aria-label="Confirm drop">
          <span className="cohorte-talk__ask">{TALK_WORDS.confirm}</span>
          <span className="cohorte-talk__choices">
            <Button size="sm" variant="ghost" disabled={dropping} onClick={close}>
              Keep it
            </Button>
            <Button size="sm" variant="danger" busy={dropping} onClick={() => void dropTalk(talk)}>
              Drop it
            </Button>
          </span>
        </div>
      ) : (
        <div className="cohorte-talk__row">
          <span className="cohorte-talk__drop">
            <Button size="sm" variant="ghost" disabled={locked} onClick={askStop}>
              Drop this ticket
            </Button>
          </span>
          {mode === 'questions' && step > 0 && (
            <Button size="sm" variant="ghost" disabled={locked} onClick={() => move(() => goStep(talk, step - 1))}>
              Previous question
            </Button>
          )}
          {mode === 'field' && talk.state === 'asks' && count > 0 && (
            <Button size="sm" variant="ghost" disabled={locked} onClick={() => move(() => setFree(talk, false))}>
              Back to the questions
            </Button>
          )}
          <span className="cohorte-talk__spacer" />
          {mode === 'questions' && (
            <>
              <Button size="sm" disabled={locked} onClick={() => move(() => setFree(talk, true))}>
                Reply freely
              </Button>
              <Button size="sm" variant="attention" busy={replying} disabled={!replying && (locked || !ready)} onClick={send}>
                Answer
              </Button>
            </>
          )}
          {mode === 'field' && (
            <Button size="sm" variant="attention" shortcut="⌘⏎" busy={replying} disabled={!replying && (locked || !ready)} onClick={send}>
              Reply
            </Button>
          )}
        </div>
      )}
      {draft?.status === 'sent' && (
        <p className="cohorte-answer__note" role="status">
          {TALK_WORDS.sent}
        </p>
      )}
      {!!draft?.failure && (
        <p className="cohorte-answer__failure" role="alert">
          {failureText(draft.failure)}
        </p>
      )}
    </div>
  );

  let body = null;
  if (mode === 'writing') {
    body = (
      <>
        <p className="cohorte-talk__quiet">{TALK_WORDS.writing}</p>
        {actions}
      </>
    );
  } else if (mode === 'none') {
    body = (
      <>
        {!!talk.message && <CohorteText className="cohorte-talk__text" text={talk.message} />}
        {actions}
      </>
    );
  } else {
    body = (
      <AttentionBlock label="Product owner" inFlight={busy} className="cohorte-ask">
        {mode === 'questions' ? (
          <CohorteTalkQuestion talk={talk} step={step} draft={draft} locked={locked} root={question} />
        ) : (
          <>
            {talk.state === 'waits' && !!talk.message && <CohorteText className="cohorte-talk__text" text={talk.message} />}
            {talk.state === 'failed' && !!talk.error && <p className="cohorte-talk__error">{talk.error}</p>}
            {talk.state === 'lost' && <p className="cohorte-talk__error">{TALK_WORDS.lost}</p>}
            <textarea
              ref={field}
              className="cohorte-answer__field"
              aria-label={TALK_WORDS.field}
              placeholder={TALK_WORDS.field}
              readOnly={locked}
              value={words}
              onChange={(e) => writeReply(talk, e.target.value)}
              onKeyDown={onKeyDown}
            />
          </>
        )}
        {!!problem && <p className="cohorte-answer__note">{problem}</p>}
        {actions}
      </AttentionBlock>
    );
  }

  return (
    <section className="cohorte-detail" aria-label="Conversation">
      <div ref={back} className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backToTickets}>
          Back to tickets
        </Button>
      </div>
      <div className="cohorte-detail__main" tabIndex={0} role="region" aria-label="Conversation with the product owner">
        <header className="cohorte-detail__head">
          <div className="cohorte-detail__ids">
            <span className="cohorte-detail__id">new ticket</span>
            <Tag>draft</Tag>
            <span className="cohorte-detail__branch">{projectName}</span>
          </div>
          <h2 className="cohorte-detail__title">
            <CohorteParts text={talk.title} parts={talk.titleParts} />
          </h2>
        </header>
        <ol className="cohorte-flow">
          <li className="cohorte-line cohorte-line--done">
            <StateIcon kind="done" size={16} className="cohorte-line__glyph" />
            <div className="cohorte-line__head">
              <span className="cohorte-line__name">You</span>
              <span className="cohorte-line__words" />
              <span className="cohorte-line__figure">{talk.at === undefined ? '' : talkClock(talk.at)}</span>
            </div>
            <CohorteText className="cohorte-talk__need" text={talk.need} />
          </li>
          <li className={`cohorte-line cohorte-line--${state} cohorte-line--current`} aria-current="step">
            <StateIcon kind={rowStateKind(talk)} size={16} className="cohorte-line__glyph" />
            <div className="cohorte-line__head">
              <span className="cohorte-line__name">{ownerLabel(talk, step, mode)}</span>
              <span className="cohorte-line__words" />
              <span className="cohorte-line__figure">{figure}</span>
            </div>
            {body}
            {talk.cut && <p className="cohorte-answer__note">{TALK_WORDS.cut}</p>}
          </li>
          <li className="cohorte-line cohorte-line--todo">
            <StateIcon kind="pending" size={16} className="cohorte-line__glyph" />
            <div className="cohorte-line__head">
              <span className="cohorte-line__name">Then</span>
            </div>
            <p className="cohorte-talk__quiet">{TALK_WORDS.then}</p>
          </li>
        </ol>
      </div>
      <aside className="cohorte-facts" aria-label="Facts">
        <h3 className="cohorte-facts__label">Need</h3>
        <CohorteText className="cohorte-facts__text" text={talk.need} />
        <dl className="cohorte-facts__list">
          <div className="cohorte-facts__row">
            <dt>Project</dt>
            <dd>{projectName}</dd>
          </div>
        </dl>
      </aside>
    </section>
  );
}
