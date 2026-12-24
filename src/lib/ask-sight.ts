// PLIC-31 — what a person really has in front of them. An approval counts only when its request, its
// name and its buttons are on screen together, still, for a moment, in a window that has the focus: this
// file looks at that, for the one gate every approval goes through (ask-gate, hooks/useAskGate).
//
// The rules are pure and take the time as an argument; the DOM half is a few probes and one ticker.

/** How long a request must have been on screen, whole and still, before anything allows it. */
export const ASK_ARM_MS = 800;
/** The same, when it took the place of a request that went away without the person's answer (V10-1). */
export const ASK_REPLACED_MS = 2000;
/** More than this is a move (V9-6). Nothing moves the zone by itself, so only a rounding is excused. */
const MOVE_PX = 2;
/** How often the screen is looked at while a request waits. */
export const ASK_TICK_MS = 100;
/** Two looks further apart than this say nothing of what was on screen between them. */
const ASK_GAP_MS = 400;

export interface Spot {
  top: number;
  left: number;
}

type Trail<T = unknown> = readonly (Spot & { at: number } & T)[];

/** The parts that must be seen together: since when they all are, where they were then, the last look. */
export interface AskSight {
  since: number;
  spots: readonly Spot[];
  at: number;
}

/** The samples of the last `ms`, and the one before: where the thing was as they began. */
function recent<T>(trail: Trail<T>, now: number, ms: number): Trail<T> {
  let from = trail.length - 1;
  while (from > 0 && now - trail[from]!.at < ms) from -= 1;
  return trail.slice(Math.max(0, from));
}

const stayed = (a: Spot, b: Spot): boolean => Math.abs(a.top - b.top) <= MOVE_PX && Math.abs(a.left - b.left) <= MOVE_PX;

/**
 * One look: where each part is, null when any of them is not whole on screen. Places are compared with
 * those of the first look, so a slow slide is a move too.
 */
export function nextSight(prev: AskSight | null, spots: readonly Spot[] | null, now: number): AskSight | null {
  if (spots === null || spots.length === 0) return null;
  const same = prev !== null && now - prev.at <= ASK_GAP_MS && prev.spots.length === spots.length && prev.spots.every((p, i) => stayed(p, spots[i]!));
  return same ? { ...prev, at: now } : { since: now, spots, at: now };
}

/** All of it on screen, together and still, for long enough. */
export function isSettled(sight: AskSight | null, now: number, wait = ASK_ARM_MS): boolean {
  return sight !== null && now - sight.at <= ASK_GAP_MS && now - sight.since >= wait;
}

// ---------- a block of the request, which may scroll ----------

export interface RegionMeasure extends Spot {
  scrollTop: number;
  clientHeight: number;
  scrollHeight: number;
  clientWidth: number;
  scrollWidth: number;
  lineHeight: number;
  /** A letter wider than the box is cut inside it, which no scroll width says (V10-9). */
  cut?: boolean;
  /** The parts of the text on screen now, with nothing over them, in px from its first line. */
  shown: readonly Span[];
}

export interface Span {
  from: number;
  to: number;
}

export interface Region {
  /** Every line of it has been on screen, in this layout, while its box stood still (V7-2, V8-1). */
  seen: boolean;
  /** It is taller than its box. */
  scrolls: boolean;
  /** Lines over the top edge, and under the fold, right now. */
  above: number;
  below: number;
  /** It is wider than its box. */
  side: boolean;
  /** Lines above / below what is shown right now that do not count as shown yet. */
  missedAbove: number;
  missedBelow: number;
  /** What has been on screen so far, sorted and apart; and what was at the last look. */
  read: readonly Span[];
  shown: readonly Span[];
  /** Where its box was at the last looks, and which part of the BOX was on screen then. */
  trail: Trail<{ box: readonly Span[] }>;
  layout: string;
}

/** Rounding of a scroll position: less than any line. */
const SLACK_PX = 2;

/** `spans` sorted, those that touch joined. */
function joined(spans: readonly Span[]): Span[] {
  const out: Span[] = [];
  for (const s of [...spans].sort((a, b) => a.from - b.from)) {
    const last = out[out.length - 1];
    if (last && s.from <= last.to + SLACK_PX) last.to = Math.max(last.to, s.to);
    else out.push({ ...s });
  }
  return out;
}

function common(a: readonly Span[], b: readonly Span[]): Span[] {
  return a.flatMap((x) => b.map((y) => ({ from: Math.max(x.from, y.from), to: Math.min(x.to, y.to) }))).filter((s) => s.to > s.from);
}

/** How many px of `from`–`to` no span of `read` covers. */
function missing(read: readonly Span[], from: number, to: number): number {
  const covered = common(read, [{ from, to }]).reduce((n, s) => n + s.to - s.from, 0);
  const left = Math.max(0, to - from) - covered;
  return left > SLACK_PX ? left : 0;
}

const moved = (spans: readonly Span[], by: number): Span[] => spans.map((s) => ({ from: s.from + by, to: s.to + by }));

/**
 * The part of the box that has been on screen for ASK_ARM_MS without a break and without moving:
 * nothing in there was scrolled past, by a person or by the conversation following its end (V8-1).
 */
function settled(trail: Region['trail'], now: number): readonly Span[] {
  const last = trail[trail.length - 1];
  const window = recent(trail, now, ASK_ARM_MS);
  if (!last || now - window[0]!.at < ASK_ARM_MS || !window.every((p) => stayed(p, last))) return [];
  return window.reduce<readonly Span[]>((held, look) => common(held, look.box), last.box);
}

/**
 * One look at the block. Only what shows through the settled part of its box counts, and only what
 * was there at two looks running: inside a box that stands still the person scrolls at their pace,
 * but a jump to its end leaves the middle unread. The first look never counts, not even as the
 * start of the wait: it is taken as the block is laid out, before anything is drawn.
 */
export function nextRegion(prev: Region | null, m: RegionMeasure, now: number): Region {
  const layout = `${m.clientWidth}x${m.clientHeight}/${m.scrollWidth}x${m.scrollHeight}`;
  const before = prev?.layout === layout ? prev : null;
  const hidden = m.scrollHeight - m.clientHeight - m.scrollTop;
  const side = m.scrollWidth - m.clientWidth > 1 || m.cut === true;
  const known = before?.trail[before.trail.length - 1];
  const unbroken = before && (!known || now - known.at <= ASK_GAP_MS) ? recent(before.trail, now, ASK_ARM_MS) : [];
  const trail = before ? [...unbroken, { top: m.top, left: m.left, at: now, box: moved(m.shown, -m.scrollTop) }] : [];
  const steady = moved(settled(trail, now), m.scrollTop);
  const read = joined([...(before?.read ?? []), ...common(steady, common(before?.shown ?? [], m.shown))]);
  const lines = (px: number) => Math.ceil(px / Math.max(1, m.lineHeight));
  const bottom = m.scrollTop + m.clientHeight;
  return {
    read,
    shown: m.shown,
    trail,
    side,
    layout,
    // A block with no height was not laid out, or cannot be measured: nothing says it is on screen.
    seen: before?.seen === true || (!side && m.scrollHeight > 0 && missing(read, 0, m.scrollHeight) === 0),
    missedAbove: lines(missing(read, 0, m.scrollTop)),
    missedBelow: lines(missing(read, bottom, m.scrollHeight)),
    scrolls: m.scrollHeight - m.clientHeight > 1,
    above: m.scrollTop > 1 ? lines(m.scrollTop) : 0,
    below: hidden > 1 ? lines(hidden) : 0,
  };
}

/** What the block says of the part it does not show; null when it shows it all. */
export function regionNote(r: Region | null): string | null {
  if (r === null) return null;
  if (r.side) return 'This is cut on the side — widen the window to read it all';
  if (!r.seen && r.missedAbove > 0 && r.missedBelow === 0) {
    return `${r.missedAbove.toLocaleString('en-US')} line${r.missedAbove === 1 ? ' was' : 's were'} not on screen long enough — scroll back up to read ${r.missedAbove === 1 ? 'it' : 'them'}`;
  }
  if (r.below > 0) return `${r.below.toLocaleString('en-US')} more line${r.below === 1 ? '' : 's'} hidden below — scroll to read ${r.below === 1 ? 'it' : 'them all'}`;
  return r.scrolls ? 'This is the end — scroll up to read it again' : null;
}

// ---------- the DOM half ----------

/** The window is the one in front. A webview may call itself visible behind another window: focus is asked for too. */
export function inFront(): boolean {
  return document.visibilityState === 'visible' && document.hasFocus();
}

/** What is painted at a point belongs to `el`: it is on screen, and nothing covers it. */
function paintedAt(el: Element, x: number, y: number): boolean {
  if (x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight) return false;
  const hit = document.elementFromPoint(x, y);
  return hit !== null && (hit === el || el.contains(hit));
}

/** Past the rounding of a corner, where another surface shows through. */
const INSET = 6;

function insetBox(el: Element): { left: number; right: number; top: number; bottom: number; mid: number } | null {
  const r = el.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return null;
  const dx = Math.min(INSET, r.width / 2);
  const dy = Math.min(INSET, r.height / 2 - 0.5);
  return { left: r.left + dx, right: r.right - dx, top: r.top + dy, bottom: r.bottom - dy, mid: (r.left + r.right) / 2 };
}

/** Rows this far apart are looked at: less than a line of text. */
const ROW_PX = 14;

/** Where `el` is, when the whole of it is on screen and uncovered; else null. */
export function wholeOnScreen(el: Element | null): Spot | null {
  const b = el !== null && inFront() ? insetBox(el) : null;
  if (el === null || b === null) return null;
  const rows = Math.max(1, Math.ceil((b.bottom - b.top) / ROW_PX));
  for (let i = 0; i <= rows; i += 1) {
    const y = b.top + ((b.bottom - b.top) * i) / rows;
    if (![b.left, (b.left + b.mid) / 2, b.mid, (b.mid + b.right) / 2, b.right].every((x) => paintedAt(el, x, y))) return null;
  }
  const { top, left } = el.getBoundingClientRect();
  return { top, left };
}

/** The rows of `el` that are on screen and uncovered, looked at twice per line, on its left, middle and right. */
function shownRows(el: HTMLElement, lineHeight: number): Span[] {
  const b = inFront() ? insetBox(el) : null;
  if (b === null) return [];
  const box = el.getBoundingClientRect();
  const scale = el.offsetHeight / box.height;
  const steps = Math.max(1, Math.ceil((b.bottom - b.top) / Math.max(4, lineHeight / scale / 2)));
  const out: Span[] = [];
  let run: Span | null = null;
  for (let i = 0; i <= steps; i += 1) {
    const y = b.top + ((b.bottom - b.top) * i) / steps;
    if (![b.left, b.mid, b.right].every((x) => paintedAt(el, x, y))) {
      run = null;
      continue;
    }
    // The first and the last row stand for the edges of the box, which are a corner's rounding away.
    const from = i === 0 ? 0 : (y - box.top) * scale;
    const to = i === steps ? el.offsetHeight : (y - box.top) * scale;
    if (run) run.to = el.scrollTop + to;
    else out.push((run = { from: el.scrollTop + from, to: el.scrollTop + to }));
  }
  return out;
}

/** `rows: false` once the block was read: only its size and its place are needed then. */
export function measureRegion(el: HTMLElement, rows = true): RegionMeasure {
  const lineHeight = parseFloat(getComputedStyle(el).lineHeight) || 18;
  const { top, left } = el.getBoundingClientRect();
  return {
    top,
    left,
    scrollTop: el.scrollTop,
    clientHeight: el.clientHeight,
    scrollHeight: el.scrollHeight,
    clientWidth: el.clientWidth,
    scrollWidth: el.scrollWidth,
    lineHeight,
    cut: rows && [...el.querySelectorAll('.clip-text')].some((c) => c.scrollWidth - c.clientWidth > 1),
    shown: rows ? shownRows(el, lineHeight) : [],
  };
}

const watchers = new Set<() => void>();
let timer: ReturnType<typeof setInterval> | null = null;

/** Look at once, then on every tick, until the returned function is called. One timer for all. */
export function onAskTick(look: () => void): () => void {
  watchers.add(look);
  timer ??= setInterval(() => {
    for (const w of [...watchers]) w();
  }, ASK_TICK_MS);
  look();
  return () => {
    watchers.delete(look);
    if (watchers.size > 0 || timer === null) return;
    clearInterval(timer);
    timer = null;
  };
}
