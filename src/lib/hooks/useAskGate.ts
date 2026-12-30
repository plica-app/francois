// PLIC-31 — the DOM side of the one gate (../ask-gate): it watches the parts of the request that must be
// on screen together, and answers at the moment of an action from a look taken then.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { askBar, type AskAnswer, type AskBar } from '../ask-gate';
import { measureRegion, nextRegion, nextSight, onAskTick, regionNote, wholeOnScreen, type AskSight, type Region, type Spot } from '../ask-sight';

export interface AskGate {
  /** Why nothing can be granted now; null when it can. What a button draws, not what decides. */
  bar: AskBar | null;
  /** The parts were on screen together at the last look: only the wait is missing. */
  placed: boolean;
  /** Asked at the very action. */
  allows: (answer: AskAnswer) => boolean;
  /** The parts are on screen now, together. */
  inSight: () => boolean;
  /** The wait starts again: a key or a click was meant for something else (V10-1). */
  restart: () => void;
}

/** `request` names what is asked: another one starts the wait again. `parts` are seen together. */
export function useAskGate(request: string, parts: readonly RefObject<HTMLElement>[], state: { whole: boolean; unread: boolean; replaces: boolean }): AskGate {
  const sight = useRef<AskSight | null>(null);
  const watched = useRef(parts);
  watched.current = parts;
  const [bar, setBar] = useState<{ request: string; bar: AskBar | null; placed: boolean }>({ request, bar: 'soon', placed: false });
  const { whole, unread, replaces } = state;

  const look = useCallback(() => {
    const spots = watched.current.map((p) => wholeOnScreen(p.current));
    sight.current = nextSight(sight.current, spots.includes(null) ? null : (spots as Spot[]), Date.now());
    return sight.current;
  }, []);

  useLayoutEffect(() => {
    sight.current = null;
  }, [request]);
  const update = useCallback(() => {
    const seen = look();
    const next = askBar('grant', { sight: seen, whole, unread, replaces }, Date.now());
    setBar((b) => (b.request === request && b.bar === next && b.placed === (seen !== null) ? b : { request, bar: next, placed: seen !== null }));
  }, [request, look, whole, unread, replaces]);
  useEffect(() => onAskTick(update), [update]);

  return {
    bar: bar.request === request ? bar.bar : 'soon',
    placed: bar.request === request && bar.placed,
    allows: useCallback((answer) => askBar(answer, { sight: look(), whole, unread, replaces }, Date.now()) === null, [look, whole, unread, replaces]),
    inSight: useCallback(() => look() !== null, [look]),
    restart: useCallback(() => {
      sight.current = null;
      update();
    }, [update]),
  };
}

/** Follows one block of the request: whether all of it has been on screen, and what it says if not. */
export function useSeenRegion(ref: RefObject<HTMLElement>, text: string): { seen: boolean; note: string | null; scrolls: boolean; above: number } {
  const region = useRef<Region | null>(null);
  const [state, setState] = useState<{ text: string; seen: boolean; note: string | null; scrolls: boolean; above: number } | null>(null);
  useLayoutEffect(() => {
    region.current = null;
    return onAskTick(() => {
      if (!ref.current) return;
      const r = nextRegion(region.current, measureRegion(ref.current, region.current?.seen !== true), Date.now());
      region.current = r;
      const next = { text, seen: r.seen, note: regionNote(r), scrolls: r.scrolls, above: r.above };
      setState((s) => (s && s.text === text && s.seen === next.seen && s.note === next.note && s.scrolls === next.scrolls && s.above === next.above ? s : next));
    });
  }, [ref, text]);
  return state?.text === text ? state : { seen: false, note: null, scrolls: false, above: 0 };
}
