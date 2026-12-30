// A step whose child waits on you (Figma 435:46348, question 439:46993): the full width of the pane,
// on the violet tint. An approval can be denied here, as from the roster's NEEDS YOU row (FR-22);
// *Review* opens the approval zone on it (PLIC-31). A question is answered in its session.

import { memo } from 'react';
import type { SessionId, SessionMeta } from '../../../contract/common';
import { useAskZone } from '../../lib/askZoneStore';
import { useInlineDeny } from '../../lib/hooks/useInlineDeny';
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

/** Keyed by its request: the next one starts without the last one's failure. */
export function ApprovalAsk({ child, task, parked }: { child: SessionMeta; task: string; parked: RosterAsk }): JSX.Element {
  const { prefix, text } = askCommand(parked.ask);
  const { denials, open, failed, deny } = useInlineDeny(child, parked);
  const reason = askReasonLine(parked.ask);
  return (
    <>
      <TaskLine task={task} />
      <div className="fleet-ask__cmd truncate" title={text}>
        {prefix} {text}
      </div>
      {reason && (
        <div className="fleet-ask__task truncate" title={reason}>
          {reason}
        </div>
      )}
      {failed && (
        <div className="fleet__error" role="alert">
          {failed}
        </div>
      )}
      <footer className="fleet-card__foot">
        <CardDiff child={child} />
        <span className="fleet__gap" />
        <OpenButton childId={child.id} />
        {denials.map((action) => (
          <Button key={action.decision} size="sm" title={action.label} disabled={!open} onClick={() => deny(action)}>
            {action.short}
          </Button>
        ))}
        <Button size="sm" variant="attention" onClick={() => useAskZone.getState().openAsk(child.id, parked.blockId)}>
          Review
        </Button>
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
