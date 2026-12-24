// The page of ask-screen.test.mjs: the REAL ConversationView, which scrolls, over a stand-in for the
// core — and every other surface that can allow something, in a pane that jumps to its own end.
// `window.t` is what the test calls.

import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import type { PermissionAsk, SessionMeta } from '../../contract/common';
import '../../src/styles.css';
import '../../src/features/orchestrator/fleet-card-needs-you.css';
import '../../src/features/orchestrator/fleet-card.css';
import '../../src/features/overview/overview.css';
import '../../src/features/sessions/roster.css';
import ConsentDialog from '../../src/features/extensions/ConsentDialog';
import MissionCardHost from '../../src/features/missions/MissionCardHost';
import ConversationView from '../../src/features/conversation/ConversationView';
import { ApprovalAsk } from '../../src/features/orchestrator/FleetCardNeedsYou';
import { SpawnPlanCard } from '../../src/features/orchestrator/SpawnPlanCard';
import { usePlanReview } from '../../src/features/orchestrator/usePlanReview';
import { OverviewCard } from '../../src/features/overview/OverviewCard';
import { RosterRow } from '../../src/features/sessions/RosterRow';
import { useOrchestratorStore } from '../../src/lib/orchestratorStore';
import { observeRequestEvent } from '../../src/lib/request-replies';
import { useStore } from '../../src/lib/store';

type Loose = any;

// ---------- the core ----------

const calls: [string, Loose][] = [];
const callbacks = new Map<number, (event: Loose) => void>();
const handlers: Record<string, number[]> = {};
let last = 0;
let blocks: Loose[] = [];
let mission: Loose = null;

const ANSWERS: Record<string, () => unknown> = {
  conversation_get_transcript: () => ({ blocks, hasMore: false }),
  session_list_commands: () => [],
  mission_current: () => mission,
};
const host = window as Loose;
host.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
host.__TAURI_INTERNALS__ = {
  transformCallback(callback: (event: Loose) => void) {
    callbacks.set(++last, callback);
    return last;
  },
  invoke(command: string, args: Loose) {
    if (command === 'plugin:event|listen') {
      (handlers[args.event] ??= []).push(args.handler);
      return Promise.resolve(++last);
    }
    calls.push([command, args]);
    return Promise.resolve({ ok: true, data: ANSWERS[command]?.() ?? null });
  },
};
const emit = (event: Loose) => {
  for (const [name, ids] of Object.entries(handlers)) {
    if (name.includes('session')) for (const id of ids) callbacks.get(id)?.({ event: name, id: 1, payload: event });
  }
};

// ---------- the session ----------

const meta = { id: 's', name: 's', agentRuntime: 'claude-code', status: 'awaiting_approval', cwd: 'C:/wt', model: { id: 'm', label: 'm' }, lastActivityAt: Date.now() } as unknown as SessionMeta;
useStore.setState({ sessions: [meta], activeSessionId: 's' } as Loose);

const brief = (lines: number) => ({ kind: 'user', blockId: 'u', isStreaming: false, text: Array.from({ length: lines }, (_, i) => `Brief line ${i}`).join('\n') });

function permission(toolName: string, input: Loose) {
  const ask = { toolName, summary: input.command ?? '', inputJson: JSON.stringify(input, null, 2), cwd: 'C:/wt', pattern: '', patternLabel: '', allowedDecisions: ['allowOnce', 'denyOnce'] } as PermissionAsk;
  return {
    event: { type: 'permission.asked', sessionId: 's', blockId: 'a', ask },
    block: { kind: 'permission', blockId: 'a', isStreaming: true, state: 'pending', ask },
  };
}
const question = (questions: Loose[]) => ({
  event: { type: 'question.asked', sessionId: 's', blockId: 'a', questions },
  block: { kind: 'question', blockId: 'a', isStreaming: true, state: 'pending', questions },
});
const request = (r: Loose) => (r.questions ? question(r.questions) : permission(r.tool ?? 'Bash', r.input));

// ---------- the surfaces ----------

const root = createRoot(document.getElementById('root')!);
const none = new Map();
const rosterContext = { home: 'C:/', now: Date.now(), derived: none, cursorId: null, activeSessionId: null, tileOf: () => ({ monogram: 'A', hue: 'blue' }), tileOfRoot: () => ({ monogram: 'A', hue: 'blue' }), projectLabelOf: () => null, projectAccountIdOf: () => undefined, paneOf: () => null, pulls: none, onSelect() {}, pickedIds: new Set(), onReviewPlan() {}, onContext() {}, cohorte: { bySession: none }, placement: { via: none }, ticketNested: new Set(), ticketMode: false, motionOf: () => null } as Loose;

function Plan() {
  return <SpawnPlanCard review={usePlanReview('s')} />;
}
function Fleet() {
  const parked = useStore((s) => s.pendingAsks.get('s')?.[0]);
  return parked ? <ApprovalAsk key={parked.blockId} child={meta} task="task" parked={parked} /> : null;
}
const SURFACES: Record<string, () => ReactNode> = {
  roster: () => <RosterRow session={meta} state={'attention' as Loose} ctx={rosterContext} />,
  overview: () => <OverviewCard session={meta} kind={'approval' as Loose} derived={undefined} projectName={null} now={Date.now()} onOpen={() => {}} />,
  fleet: () => <div className="fleet-ask"><Fleet /></div>,
  plan: () => <Plan />,
};

/** A pane that shows all it holds for a moment — several looks, less than the wait — then only its end. */
function Pane({ height, width, children }: { height: number; width: number; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const t = setTimeout(() => {
      ref.current!.style.height = `${height}px`;
      ref.current!.scrollTop = ref.current!.scrollHeight;
    }, 450);
    return () => clearTimeout(t);
  }, [height]);
  return <div ref={ref} id="pane" style={{ height: 700, width, overflowY: 'scroll' }}>{children}</div>;
}

// ---------- what the test calls ----------

/** The first line of the text is what is drawn at its place; counted at every frame. */
let frames = { drawn: 0, shown: 0 };
let watched = '';
const painted = (el: Element | null) => {
  if (!el) return false;
  const r = el.getBoundingClientRect();
  const hit = document.elementFromPoint(r.left + 10, r.top + Math.min(9, r.height / 2));
  return hit !== null && (hit === el || el.contains(hit));
};
/** The smallest element whose text holds `text`. */
const holding = (text: string) => [...document.querySelectorAll('#pane *')].filter((el) => el.textContent?.includes(text)).pop() ?? null;
const frame = () => {
  if (watched) {
    frames.drawn += 1;
    if (painted(holding(watched))) frames.shown += 1;
  }
  requestAnimationFrame(frame);
};
requestAnimationFrame(frame);

const scroller = () => document.querySelector('.conv-scroll') ?? document.getElementById('pane')!;
const park = (r: Loose) => {
  const { event } = request(r);
  observeRequestEvent(event as Loose, meta);
  if (!r.questions) useStore.getState().parkAsk('s', { blockId: 'a', ask: (event as Loose).ask } as Loose);
};

host.t = {
  /** The conversation; `waiting` is a request already there when it opens. */
  conversation(o: { lines: number; height: number; width: number; waiting?: Loose }) {
    blocks = [brief(o.lines)];
    if (o.waiting) {
      park(o.waiting);
      blocks.push(request(o.waiting).block);
    }
    root.render(<div id="pane" style={{ height: o.height, width: o.width, display: 'flex', flexDirection: 'column', position: 'relative' }}><ConversationView sessionId="s" /></div>);
  },
  /** A request that arrives while the conversation is open. */
  arrive(r: Loose) {
    park(r);
    emit(request(r).event);
  },
  surface(name: string, r: Loose, height: number, width: number) {
    if (name === 'plan') useOrchestratorStore.setState({ fleets: { s: { pending: r, steps: [], meters: { active: 0, maxParallel: 3 } } }, configs: {} } as Loose);
    else park(r);
    root.render(<Pane height={height} width={width}>{SURFACES[name]!()}</Pane>);
  },
  mission(current: Loose) {
    mission = current;
    root.render(<div id="pane"><MissionCardHost /></div>);
  },
  consent(extension: Loose) {
    root.render(<div id="pane"><ConsentDialog extension={extension} root={null} onClose={() => {}} onApplied={() => {}} /></div>);
  },
  watch(text: string) {
    watched = text;
    frames = { drawn: 0, shown: 0 };
  },
  frames: () => frames,
  isShown: (text: string) => painted(holding(text)),
  resize(height: number) {
    document.getElementById('pane')!.style.height = `${height}px`;
  },
  scrollTo(top: number) {
    scroller().scrollTop = top;
  },
  scrollBy(by: number) {
    scroller().scrollTop += by;
  },
  /** One notch: most of what the block shows, so no line is skipped. A jump when `by` is given. */
  scrollInside(selector: string, by?: number) {
    const el = document.querySelector(selector)!;
    el.scrollTop += by ?? Math.min(100, el.clientHeight * 0.7);
    return el.scrollTop + el.clientHeight >= el.scrollHeight - 1;
  },
  middleOf(selector: string) {
    const r = document.querySelector(selector)!.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  },
  button(label: string) {
    const b = [...document.querySelectorAll('button')].find((el) => new RegExp(label, 'i').test(el.textContent ?? ''));
    if (!b) return null;
    const r = b.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2, off: b.disabled };
  },
  text: () => (document.querySelector('[role=dialog]') as HTMLElement | null)?.innerText ?? document.getElementById('pane')!.innerText,
  /** The answers sent to the core. */
  sent: () => calls.filter(([c]) => /decide|answer|accept|consent/i.test(c)).map(([c, a]) => `${c}:${a.decision ?? ''}`),
};
host.ready = true;
