// PLIC-31 — the approval zone: the one place of the app where something is granted to a session. It
// is docked at the foot of the window, outside of every pane, so that nothing written in a
// conversation scrolls it, resizes it or gets over it. It shows one request at a time (askZoneStore)
// in the one card that can say yes (ui/AskFrame); every other surface only leads here.
//
// Lives in src/app because it composes three features — app is the composition layer.

import { useEffect, useRef, useSyncExternalStore, type ReactNode } from 'react';
import PermissionZone from '../features/permissions/PermissionZone';
import PlanZone from '../features/orchestrator/PlanZone';
import QuestionZone from '../features/questions/QuestionZone';
import { nextShown, pickItem, useAskZone, zoneItems, type ZoneItem, type ZoneShown } from '../lib/askZoneStore';
import { focusedSessionId, focusedTab } from '../lib/layoutStore';
import { useOrchestratorStore } from '../lib/orchestratorStore';
import { requestRepliesVersion, subscribeRequestReplies, wasReplied } from '../lib/request-replies';
import { useStore } from '../lib/store';
import { Button } from '../ui/Button';
import { ErrorBoundary } from '../ui/ErrorBoundary';
import { isAppScopedTab } from './appShell';
import './ask-zone.css';

export default function AskZoneHost(): JSX.Element | null {
  // The session in front; none on the views of the whole app, where only *Review* opens the zone.
  const front = useStore((s) => (isAppScopedTab(s.mainTab) || isAppScopedTab(focusedTab(s)) ? null : focusedSessionId(s)));
  const { target, later, leave, postpone } = useAskZone();
  const sessions = useStore((s) => s.sessions);
  const pendingAsks = useStore((s) => s.pendingAsks);
  const pendingQuestions = useStore((s) => s.pendingQuestions);
  const planOf = useOrchestratorStore((s) => (target ? s.fleets[target.sessionId]?.pending?.requestId : undefined));
  const planInFront = useOrchestratorStore((s) => (front ? s.fleets[front]?.pending?.requestId : undefined));
  useSyncExternalStore(subscribeRequestReplies, requestRepliesVersion, requestRepliesVersion);

  // Going to another session leaves the one *Review* had opened.
  const wasInFront = useRef(front);
  useEffect(() => {
    if (wasInFront.current !== front) leave();
    wasInFront.current = front;
  }, [front, leave]);

  const parked = { sessions, pendingAsks, pendingQuestions };
  const asked = target ? zoneItems(parked, target.sessionId, planOf) : [];
  const items = asked.some((i) => !later.has(i.id)) ? asked : zoneItems(parked, front, planInFront);

  const shown = useRef<{ now: ZoneShown; item: ZoneItem | null }>({ now: { id: null, replaces: false, lostAt: null }, item: null });
  const answeredAt = useRef(0);
  const askedNow = target !== null && target.at !== answeredAt.current;
  const item = pickItem(items, { target, later }, shown.current.now.id, askedNow);
  const last = shown.current.item;
  const waits = (id: string) => last !== null && zoneItems(parked, last.sessionId, useOrchestratorStore.getState().fleets[last.sessionId]?.pending?.requestId).some((i) => i.id === id);
  const next = nextShown(shown.current.now, item?.id ?? null, Date.now(), (id) => !wasReplied(id) && !waits(id));
  const zone = useRef<HTMLElement>(null);
  const at = target?.at ?? 0;
  useEffect(() => {
    shown.current = { now: next, item };
  });
  // The person asked for it: the keys are for it now. A request that comes by itself takes no focus.
  useEffect(() => {
    if (at === 0 || at === answeredAt.current) return;
    answeredAt.current = at;
    zone.current?.focus();
  }, [at]);

  if (item === null) return null;
  const others = items.length - 1;
  const head: ReactNode = (
    <>
      {others > 0 && <span className="ask-zone__more">{others} more waiting</span>}
      <Button size="sm" variant="ghost" title="Put it off: Review brings it back" onClick={() => postpone(item.id)}>
        Later
      </Button>
    </>
  );
  return (
    <section ref={zone} className="ask-zone" aria-label="Waiting for your answer" tabIndex={-1}>
      <ErrorBoundary label="Approval" resetKey={item.id}>
        {item.kind === 'permission' && <PermissionZone key={item.id} replaces={next.replaces} sessionId={item.sessionId} parked={item.parked} head={head} />}
        {item.kind === 'question' && <QuestionZone key={item.id} replaces={next.replaces} sessionId={item.sessionId} blockId={item.id} questions={item.question.questions!} head={head} />}
        {item.kind === 'plan' && <PlanZone key={item.id} replaces={next.replaces} orchestratorId={item.sessionId} head={head} />}
      </ErrorBoundary>
    </section>
  );
}
