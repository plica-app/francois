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

export interface Spot {
  top: number;
  left: number;
}

/** Since when a thing is on screen without a break, and where it has been lately. */
export interface AskSight {
  since: number;
  trail: readonly (Spot & { at: number })[];
}

/** The samples of the last ASK_STILL_MS, and the one before: where the thing was as they began. */
function recent(trail: AskSight['trail'], now: number): AskSight['trail'] {
  let from = trail.length - 1;
  while (from > 0 && now - trail[from]!.at < ASK_STILL_MS) from -= 1;
  return trail.slice(Math.max(0, from));
}

/** One look: `spot` is where the thing is, null when it is not on screen. */
export function nextSight(prev: AskSight | null, spot: Spot | null, now: number): AskSight | null {
  if (spot === null) return null;
  return { since: prev?.since ?? now, trail: [...recent(prev?.trail ?? [], now), { ...spot, at: now }] };
}

/** On screen long enough, and nothing arrived or was settled meanwhile (`changedAt`). */
export function isArmed(sight: AskSight | null, changedAt: number, now: number): boolean {
  return sight !== null && now - Math.max(sight.since, changedAt) >= ASK_ARM_MS;
}

/** False just after the thing jumped: the click may have been meant for what was there before. */
export function isStill(sight: AskSight | null, now: number): boolean {
  const last = sight?.trail[sight.trail.length - 1];
  if (!sight || !last) return false;
  return recent(sight.trail, now).every((p) => Math.abs(p.top - last.top) <= STILL_PX && Math.abs(p.left - last.left) <= STILL_PX);
}

// ---------- a block of the request, which may scroll ----------

export interface RegionMeasure {
  scrollTop: number;
  clientHeight: number;
  scrollHeight: number;
  clientWidth: number;
  scrollWidth: number;
  lineHeight: number;
  /** The top / the bottom of its box is on screen, with nothing over it. */
  topVisible: boolean;
  endVisible: boolean;
}

export interface Region {
  /** Its first line and its last line have both been on screen, in this layout. */
  seen: boolean;
  /** It is taller than its box. */
  scrolls: boolean;
  /** Lines under the fold right now. */
  below: number;
  /** It is wider than its box. */
  side: boolean;
  top: boolean;
  end: boolean;
  layout: string;
}

export function nextRegion(prev: Region | null, m: RegionMeasure): Region {
  const layout = `${m.clientWidth}x${m.clientHeight}/${m.scrollWidth}x${m.scrollHeight}`;
  const before = prev?.layout === layout ? prev : null;
  const hidden = m.scrollHeight - m.clientHeight - m.scrollTop;
  const side = m.scrollWidth - m.clientWidth > 1;
  const top = before?.top === true || (m.topVisible && m.scrollTop <= 1);
  const end = before?.end === true || (m.endVisible && hidden <= 1);
  return {
    top,
    end,
    side,
    layout,
    seen: top && end && !side,
    scrolls: m.scrollHeight - m.clientHeight > 1,
    below: hidden > 1 ? Math.ceil(hidden / Math.max(1, m.lineHeight)) : 0,
  };
}

/** What the block says of the part it does not show; null when it shows it all. */
export function regionNote(r: Region | null): string | null {
  if (r === null) return null;
  if (r.side) return 'This is cut on the side — widen the window to read it all';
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

export function measureRegion(el: HTMLElement): RegionMeasure {
  const b = document.visibilityState === 'visible' ? insetBox(el) : null;
  return {
    scrollTop: el.scrollTop,
    clientHeight: el.clientHeight,
    scrollHeight: el.scrollHeight,
    clientWidth: el.clientWidth,
    scrollWidth: el.scrollWidth,
    lineHeight: parseFloat(getComputedStyle(el).lineHeight) || 18,
    topVisible: b !== null && paintedAt(el, b.left, b.top),
    endVisible: b !== null && paintedAt(el, b.left, b.bottom),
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
