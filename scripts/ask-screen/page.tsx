// The page of the screen tests: the REAL ConversationView, which scrolls, and every other surface that
// leads to a yes, laid out as the app lays them out — a pane, and the approval zone under it — over a
// stand-in for the core. `window.t` is what the tests call.
//
// Nothing here names a class of a card: a button is found by its label and a text by its letters, so
// that the same tests run against the code from before the zone.

import type { ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import type { PermissionAsk, SessionMeta } from '../../contract/common';
import '../../src/assets/fonts/fonts.css';
import '../../src/styles.css';
import '../../src/app/app.css';
import '../../src/features/orchestrator/fleet-card-needs-you.css';
import '../../src/features/orchestrator/fleet-card.css';
import '../../src/features/overview/overview.css';
import '../../src/features/sessions/roster.css';
import AskZoneHost from '../../src/app/AskZoneHost';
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

/** What was granted, and which of the watched texts were on screen at that very moment. */
const sent: { what: string; missing: string[] }[] = [];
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
    if (/decide|answer|accept|consent/i.test(command)) {
      sent.push({ what: `${command}:${args.decision ?? args.input?.decision ?? ''}`, missing: watched.filter((text) => !isShown(text)) });
    }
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
useStore.setState({ sessions: [meta], activeSessionId: 's', sessionsHydrated: true, mainTab: 'session' } as Loose);

const brief = (lines: number) => ({ kind: 'user', blockId: 'u', isStreaming: false, text: Array.from({ length: lines }, (_, i) => `Brief line ${i}`).join('\n') });

/** `{ id?, tool?, input, ask? }` is an approval, `{ id?, questions }` a question. */
function request(r: Loose) {
  const blockId = r.id ?? 'a';
  if (r.questions) {
    return {
      event: { type: 'question.asked', sessionId: 's', blockId, questions: r.questions },
      block: { kind: 'question', blockId, isStreaming: true, state: 'pending', questions: r.questions },
    };
  }
  const ask = { toolName: r.tool ?? 'Bash', summary: r.input.command ?? '', inputJson: JSON.stringify(r.input, null, 2), cwd: 'C:/wt', pattern: '', patternLabel: '', allowedDecisions: ['allowOnce', 'denyOnce'], ...r.ask } as PermissionAsk;
  return {
    event: { type: 'permission.asked', sessionId: 's', blockId, ask },
    block: { kind: 'permission', blockId, isStreaming: true, state: 'pending', ask },
  };
}

/** What the roster's one subscription does with the event: it is not on this page. */
const park = (r: Loose) => {
  const { event } = request(r) as Loose;
  observeRequestEvent(event, meta);
  if (r.questions) useStore.getState().parkQuestion('s', { blockId: event.blockId, text: r.questions[0].question, questions: r.questions } as Loose);
  else useStore.getState().parkAsk('s', { blockId: event.blockId, ask: event.ask });
};

/** A request is over, whoever ended it. */
const resolve = (kind: 'permission' | 'question', blockId: string, state: string) => {
  const event = { type: `${kind}.resolved`, sessionId: 's', blockId, state } as Loose;
  observeRequestEvent(event, meta);
  if (kind === 'question') useStore.getState().settleQuestion('s', blockId);
  else useStore.getState().settleAsk('s', blockId);
  emit(event);
};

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
  conversation: () => <ConversationView sessionId="s" />,
  roster: () => <RosterRow session={meta} state={'attention' as Loose} ctx={rosterContext} />,
  overview: () => <OverviewCard session={meta} kind={'approval' as Loose} derived={undefined} projectName={null} now={Date.now()} onOpen={() => {}} />,
  fleet: () => <div className="fleet-ask"><Fleet /></div>,
  plan: () => <Plan />,
  mission: () => <MissionCardHost />,
  consent: () => <ConsentDialog extension={extension} root={null} onClose={() => {}} onApplied={() => {}} />,
};
let extension: Loose = null;

function render(name: string, over?: ReactNode) {
  root.render(
    <div className="app-root" style={{ height: '100vh', overflow: 'hidden' }}>
      <div id="pane" style={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', position: 'relative', overflow: 'auto' }}>{SURFACES[name]!()}</div>
      <AskZoneHost />
      {over}
    </div>,
  );
}

// ---------- what is on screen ----------

/** Every place where `text` is drawn, letters and all. */
function placesOf(text: string): Range[] {
  const out: Range[] = [];
  const walk = document.createTreeWalker(document.getElementById('root')!, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const at = (n.textContent ?? '').indexOf(text);
    if (at < 0) continue;
    const range = document.createRange();
    range.setStart(n, at);
    range.setEnd(n, at + text.length);
    out.push(range);
  }
  return out;
}
/** All of its letters are what is painted at their place. */
function painted(range: Range): boolean {
  const own = range.startContainer.parentElement!;
  const rects = [...range.getClientRects()];
  return rects.length > 0 && rects.every((r) =>
    [r.left + 2, (r.left + r.right) / 2, r.right - 2].every((x) =>
      [r.top + 3, r.bottom - 3].every((y) => {
        const hit = document.elementFromPoint(x, y);
        return hit !== null && (hit === own || own.contains(hit));
      })));
}
/** The button the person pressed last. */
let pressed: Element | null = null;
document.addEventListener('click', (e) => { pressed = (e.target as Element).closest('button'); }, true);
/**
 * `text` is on screen in the card of the pressed button: the smallest part of the page around it that
 * holds the text at all. So a reminder elsewhere does not stand for the card.
 */
function isShown(text: string): boolean {
  const places = placesOf(text);
  let around: Element | null = pressed?.isConnected ? pressed : document.body;
  while (around && !places.some((p) => around!.contains(p.startContainer))) around = around.parentElement;
  return around !== null && places.some((p) => around!.contains(p.startContainer) && painted(p));
}
let watched: string[] = [];

/** The box that scrolls around the first place of `text`; the page's own pane does not count. */
function boxOf(text: string): HTMLElement | null {
  for (const place of placesOf(text)) {
    for (let el = place.startContainer.parentElement; el && el.id !== 'pane' && !el.classList.contains('conv-scroll'); el = el.parentElement) {
      if (el.scrollHeight > el.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(el).overflowY)) return el;
    }
  }
  return null;
}
const buttonNamed = (label: string) =>
  [...document.querySelectorAll('button')].filter((el) => new RegExp(label, 'i').test(el.textContent ?? '') && el.getBoundingClientRect().height > 0).pop() ?? null;

// ---------- what the tests call ----------

host.t = {
  /** The conversation; `waiting` is a request already there when it opens. */
  conversation(o: { lines: number; waiting?: Loose }) {
    blocks = [brief(o.lines)];
    if (o.waiting) {
      park(o.waiting);
      blocks.push(request(o.waiting).block);
    }
    render('conversation');
  },
  /** A request that arrives while the conversation is open. */
  arrive(r: Loose) {
    park(r);
    emit(request(r).event);
  },
  settle(id: string) {
    resolve('permission', id, 'allowed');
  },
  /** The agent takes a request back, then asks for something else, as fast as Claude Code does it. */
  withdraw(id: string, next?: Loose) {
    resolve(id.startsWith('q') ? 'question' : 'permission', id, 'cancelled');
    if (next) setTimeout(() => host.t.arrive(next), 15);
  },
  /** The session's name. */
  rename(name: string) {
    useStore.setState({ sessions: [{ ...meta, name }] } as Loose);
  },
  /** The agent goes on writing. */
  write(blockId: string, text: string) {
    emit({ type: 'assistant.delta', sessionId: 's', blockId, text, offset: 0 });
  },
  surface(name: string, r: Loose) {
    if (name === 'plan') useOrchestratorStore.setState({ fleets: { s: { pending: r, steps: [], meters: { active: 0, maxParallel: 3 } } }, configs: {} } as Loose);
    else if (name === 'mission') mission = r;
    else if (name === 'consent') extension = r;
    else {
      useStore.setState({ mainTab: 'overview' } as Loose);
      park(r);
    }
    render(name);
  },
  /** Something of the app's own over everything, for a while. */
  cover(on: boolean) {
    render('conversation', on ? <div style={{ position: 'fixed', inset: 0, zIndex: 60, background: '#0008' }} /> : undefined);
  },
  /** What the webview says when its window is not the one in front. */
  away(away: 'blurred' | 'hidden' | null) {
    document.hasFocus = () => away === null;
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => (away === 'hidden' ? 'hidden' : 'visible') });
  },
  /** The texts that must be on screen whenever something is granted. */
  watch(texts: string[]) {
    watched = texts;
  },
  isShown,
  /** Where `text` is drawn, a line of it, scrolled to if it must be. */
  bring(text: string) {
    const place = placesOf(text).filter((p) => painted(p) || boxOf(text)?.contains(p.startContainer)).pop() ?? placesOf(text).pop()!;
    place.startContainer.parentElement!.scrollIntoView({ block: 'nearest' });
    const box = boxOf(text);
    if (box) box.scrollTop += place.getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight / 2;
    const r = place.getBoundingClientRect();
    return { x: Math.floor(r.left), y: Math.floor(r.top), width: Math.ceil(r.width), height: Math.ceil(r.height) };
  },
  /** One notch in the box that holds `text`: most of what it shows, so no line is skipped. True at its end. */
  scrollBox(text: string, by?: number) {
    // A text no one place holds would read as "nothing to scroll".
    if (placesOf(text).length === 0) throw new Error(`"${text}" is nowhere on the page`);
    const el = boxOf(text);
    if (!el) return true;
    el.scrollTop += by ?? Math.min(100, el.clientHeight * 0.6);
    return el.scrollTop + el.clientHeight >= el.scrollHeight - 1;
  },
  button(label: string) {
    const b = buttonNamed(label);
    if (!b) return null;
    const r = b.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2, off: b.disabled };
  },
  /** The middle of a painted place of `text`. */
  spot(text: string) {
    const place = placesOf(text).filter(painted).pop();
    if (!place) throw new Error(`"${text}" is not on screen`);
    const r = place.getBoundingClientRect();
    return { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
  },
  /** What the webview would show in a tooltip where the mouse is. */
  tooltip: () => [...document.querySelectorAll('[title]:hover')].map((el) => el.getAttribute('title')).filter((t) => t !== '').pop() ?? null,
  /** The middle of the element whose tooltip is `title`. */
  titled(title: string) {
    const r = document.querySelector(`[title="${title}"]`)!.getBoundingClientRect();
    return { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
  },
  /** The app's own font files that are in use, and those that failed. */
  fonts: () => [...document.fonts].map((f) => `${f.family.replace(/"/g, '')} ${f.status}`),
  focusOn(label: string | null) {
    if (label === null) (document.activeElement as HTMLElement | null)?.blur();
    else if (label === 'composer') document.querySelector('textarea')!.focus();
    else buttonNamed(label)!.focus();
  },
  text: () => document.body.innerText,
  sent: () => sent,
};
// The fonts of the app are what a person reads: nothing is looked at before they are there.
void Promise.all([...document.fonts].map((f) => f.load())).then(() => { host.ready = true; });
