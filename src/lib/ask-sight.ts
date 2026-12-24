// PLIC-31 V6-1, V6-3, V6-6 — what a person has really had in front of them. An approval counts only
// when its request was on screen, for a moment, whole, and still: this file watches that, for every
// surface that can answer one (hooks/useAskGuard) and for the keyboard (ask-keys).
//
// The rules are pure and take the time as an argument; the DOM half is two probes and one ticker.

/** How long a request must have been on screen before anything allows it. */
export const ASK_ARM_MS = 800;
/** How long its buttons must have stayed where they are before a click counts. */
export const ASK_STILL_MS = 300;
/** Less than the distance between two requests' buttons, more than a transcript grows meanwhile. */
const STILL_PX = 40;
/** How often the screen is looked at while a request waits. */
export const ASK_TICK_MS = 100;
/** Two looks further apart than this say nothing of what was on screen between them. */
const ASK_GAP_MS = 400;

export interface Spot {
  top: number;
  left: number;
}

type Trail<T = unknown> = readonly (Spot & { at: number } & T)[];

/** Since when a thing is on screen without a break, and where it has been lately. */
export interface AskSight {
  since: number;
  trail: Trail;
}

/** The samples of the last `ms`, and the one before: where the thing was as they began. */
function recent<T>(trail: Trail<T>, now: number, ms: number): Trail<T> {
  let from = trail.length - 1;
  while (from > 0 && now - trail[from]!.at < ms) from -= 1;
  return trail.slice(Math.max(0, from));
}

const near = (trail: Trail, to: Spot): boolean =>
  trail.every((p) => Math.abs(p.top - to.top) <= STILL_PX && Math.abs(p.left - to.left) <= STILL_PX);

/** One look: `spot` is where the thing is, null when it is not on screen. */
export function nextSight(prev: AskSight | null, spot: Spot | null, now: number): AskSight | null {
  if (spot === null) return null;
  const last = prev?.trail[prev.trail.length - 1];
  const since = prev && last && now - last.at <= ASK_GAP_MS ? prev.since : now;
  return { since, trail: [...recent(prev?.trail ?? [], now, ASK_STILL_MS), { ...spot, at: now }] };
}

/** On screen long enough, and nothing arrived or was settled meanwhile (`changedAt`). */
export function isArmed(sight: AskSight | null, changedAt: number, now: number): boolean {
  return sight !== null && now - Math.max(sight.since, changedAt) >= ASK_ARM_MS;
}

/** False just after the thing jumped: the click may have been meant for what was there before. */
export function isStill(sight: AskSight | null, now: number): boolean {
  const last = sight?.trail[sight.trail.length - 1];
  if (!sight || !last) return false;
  return near(recent(sight.trail, now, ASK_STILL_MS), last);
}

// ---------- a block of the request, which may scroll ----------

export interface RegionMeasure extends Spot {
  scrollTop: number;
  clientHeight: number;
  scrollHeight: number;
  clientWidth: number;
  scrollWidth: number;
  lineHeight: number;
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
  /** Lines under the fold right now. */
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
  if (!last || now - window[0]!.at < ASK_ARM_MS || !near(window, last)) return [];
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
  const side = m.scrollWidth - m.clientWidth > 1;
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

/** Where `el` is, when the whole of it is on screen and uncovered; else null. */
export function wholeOnScreen(el: Element | null): Spot | null {
  if (el === null || document.visibilityState !== 'visible') return null;
  const b = insetBox(el);
  if (b === null) return null;
  const middle = (b.top + b.bottom) / 2;
  const points: [number, number][] = [
    [b.left, b.top], [b.mid, b.top], [b.right, b.top],
    [b.left, middle], [b.right, middle],
    [b.left, b.bottom], [b.mid, b.bottom], [b.right, b.bottom],
  ];
  if (!points.every(([x, y]) => paintedAt(el, x, y))) return null;
  const { top, left } = el.getBoundingClientRect();
  return { top, left };
}

/** The rows of `el` that are on screen and uncovered, looked at twice per line, on its left, middle and right. */
function shownRows(el: HTMLElement, lineHeight: number): Span[] {
  const b = document.visibilityState === 'visible' ? insetBox(el) : null;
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
