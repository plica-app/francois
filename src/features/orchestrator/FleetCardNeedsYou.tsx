// A step whose child waits on you (Figma 435:46348, question 439:46993): the full width of the pane,
// on the violet tint. An approval is answered here through useInlineDecision — the same path, and
// the same once-only decisions, as the roster's NEEDS YOU row (FR-22). A question is answered in
// its session.

import { memo, useRef, useState } from 'react';
import type { SessionId, SessionMeta } from '../../../contract/common';
import { useInlineDecision } from '../../lib/hooks/useInlineDecision';
import { askFitsOneLine } from '../../lib/ask-content';
import { askReasonLine } from '../../lib/permission-actions';
import { othersWaiting, othersWaitingText, type RosterAsk } from '../../lib/rosterStore';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { SubagentDots } from '../../ui/SubagentDots';
import { askCommand, askTitle, cardTitle, sameCardProps, type FleetCardProps } from './fleet-card-view';
import { FleetCardFrame } from './FleetCardFrame';
import { CardClock, CardProvider, CardTile } from './FleetCardHead';
import { CardDiff } from './FleetCardWork';
import { openChild } from './open-child';
import './fleet-card-needs-you.css';

export const FleetCardNeedsYou = memo(function FleetCardNeedsYou({ card, motion }: FleetCardProps): JSX.Element {
  const { child, ask } = card;
  const { name, task } = card.step.step;
  const parked = useStore((s) => (child && ask === 'approval' ? s.pendingAsks.get(child.id)?.[0] : undefined));
  const question = useStore((s) => (child && ask === 'question' ? (s.pendingQuestions.get(child.id)?.[0]?.text ?? null) : null));
  const others = useStore((s) => (child ? othersWaitingText(othersWaiting(s, child.id)) : null));
  const agents = useStore((s) => (child ? (s.derived.get(child.id)?.runningAgentCount ?? 0) : 0));
  const wants = ask === 'question' ? 'asks you a question' : parked ? askTitle(parked.ask) : 'waits on an approval';
  return (
    <FleetCardFrame card={card} motion={motion}>
      <CardTile card={card} />
      <div className="fleet-ask">
        <header className="fleet-ask__head" title={cardTitle(card)}>
          <CardProvider card={card} />
          <span className="fleet-ask__name truncate">{name}</span>
          <span className="fleet-ask__wants truncate">{wants}</span>
          <span className="fleet__gap" />
          <SubagentDots count={agents} />
          <CardClock card={card} />
        </header>
        {child && ask === 'question' && <QuestionAsk childId={child.id} text={question} />}
        {child && ask === 'approval' && parked && <ApprovalAsk key={parked.blockId} child={child} task={task} parked={parked} />}
        {child && ask === 'approval' && !parked && <UnreadAsk child={child} task={task} />}
        {others && <div className="fleet-ask__task">{others}</div>}
      </div>
    </FleetCardFrame>
  );
}, sameCardProps);

/** Keyed by its request: the next one starts folded, without the last one's failure. */
export function ApprovalAsk({ child, task, parked }: { child: SessionMeta; task: string; parked: RosterAsk }): JSX.Element {
  // This card can unfold its command, so any one-line command is whole here — unfolded at once when
  // the folded line would cut it (PLIC-31 V5-1) — and Allow then waits until it was read to its end
  // (V6-3). Anything else is answered in the session (Open).
  const { prefix, text } = askCommand(parked.ask);
  const shown = useRef<HTMLButtonElement>(null);
  const row = useRef<HTMLElement>(null);
  const { actions, whole, offered, note, failed, decide } = useInlineDecision(child, parked, { shown, row, text, maxLine: Infinity });
  const short = askFitsOneLine(parked.ask);
  const [unfolded, setUnfolded] = useState(whole && !short);
  const reason = askReasonLine(parked.ask);
  return (
    <>
      <TaskLine task={task} />
      <button
        ref={shown}
        type="button"
        className={unfolded ? 'fleet-ask__cmd fleet-ask__cmd--unfolded scz' : `fleet-ask__cmd ${short ? 'fleet-ask__cmd--short' : 'truncate'}`}
        aria-expanded={unfolded}
        title={text}
        onClick={() => setUnfolded((open) => !open)}
      >
        {prefix} {text}
      </button>
      {whole && note !== null && <div className="fleet-ask__note">{unfolded ? note : 'Unfold the command to read it all before you allow it'}</div>}
      {reason && (
        <div className={whole ? 'fleet-ask__task fleet-ask__reason' : 'fleet-ask__task truncate'} title={reason}>
          {reason}
        </div>
      )}
      {failed && (
        <div className="fleet__error" role="alert">
          {failed}
        </div>
      )}
      <footer ref={row} className="fleet-card__foot">
        <CardDiff child={child} />
        <span className="fleet__gap" />
        <OpenButton childId={child.id} />
        {/* Offered allows first; the card ends on the answer that lets the session go on. */}
        {[...actions].reverse().map((action) => (
          <Button
            key={action.decision}
            size="sm"
            variant={action.allow ? 'attention' : 'secondary'}
            title={action.label}
            disabled={!offered(action)}
            onClick={() => decide(action.decision)}
          >
            {action.short}
          </Button>
        ))}
      </footer>
    </>
  );
}

export function QuestionAsk({ childId, text }: { childId: SessionId; text: string | null }): JSX.Element {
  const words = text ?? 'Asked you a question.';
  return (
    <div className="fleet-ask__question">
      <span className="fleet-ask__words" title={words}>
        {words}
      </span>
      <Button size="sm" onClick={() => openChild(childId)}>
        Answer in session
      </Button>
    </div>
  );
}

/** An approval parked before this window loaded: what it asks is only in the session. */
function UnreadAsk({ child, task }: { child: SessionMeta; task: string }) {
  return (
    <>
      <TaskLine task={task} />
      <footer className="fleet-card__foot">
        <CardDiff child={child} />
        <span className="fleet__gap" />
        <OpenButton childId={child.id} />
      </footer>
    </>
  );
}

function TaskLine({ task }: { task: string }) {
  return (
    <div className="fleet-ask__task truncate" title={task}>
      {task}
    </div>
  );
}

function OpenButton({ childId }: { childId: SessionId }) {
  return (
    <Button size="sm" variant="ghost" title="open the session" onClick={() => openChild(childId)}>
      Open
    </Button>
  );
}
