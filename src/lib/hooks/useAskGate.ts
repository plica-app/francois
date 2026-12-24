// PLIC-31 — the DOM side of the one gate (../ask-gate): it watches the parts of the request that must be
// on screen together, and answers at the moment of an action from a look taken then.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { askBar, type AskAnswer, type AskBar } from '../ask-gate';
import { measureRegion, nextRegion, nextSight, onAskTick, regionNote, wholeOnScreen, type AskSight, type Region, type Spot } from '../ask-sight';

export interface AskGate {
  /** Why nothing can be granted now; null when it can. What a button draws, not what decides. */
  bar: AskBar | null;
  /** Asked at the very action. */
  allows: (answer: AskAnswer) => boolean;
  /** The parts are on screen now, together. */
  inSight: () => boolean;
}

/** `request` names what is asked: another one starts the wait again. `parts` are seen together. */
export function useAskGate(request: string, parts: readonly RefObject<HTMLElement>[], state: { whole: boolean; unread: boolean }): AskGate {
  const sight = useRef<AskSight | null>(null);
  const watched = useRef(parts);
  watched.current = parts;
  const [bar, setBar] = useState<{ request: string; bar: AskBar | null }>({ request, bar: 'soon' });
  const { whole, unread } = state;

  const look = useCallback(() => {
    const spots = watched.current.map((p) => wholeOnScreen(p.current));
    sight.current = nextSight(sight.current, spots.includes(null) ? null : (spots as Spot[]), Date.now());
    return sight.current;
  }, []);

  useLayoutEffect(() => {
    sight.current = null;
  }, [request]);
  useEffect(
    () =>
      onAskTick(() => {
        const next = askBar('grant', { sight: look(), whole, unread }, Date.now());
        setBar((b) => (b.request === request && b.bar === next ? b : { request, bar: next }));
      }),
    [request, look, whole, unread],
  );

  return {
    bar: bar.request === request ? bar.bar : 'soon',
    allows: useCallback((answer) => askBar(answer, { sight: look(), whole, unread }, Date.now()) === null, [look, whole, unread]),
    inSight: useCallback(() => look() !== null, [look]),
  };
}

/** Follows one block of the request: whether all of it has been on screen, and what it says if not. */
export function useSeenRegion(ref: RefObject<HTMLElement>, text: string): { seen: boolean; note: string | null; scrolls: boolean } {
  const region = useRef<Region | null>(null);
  const [state, setState] = useState<{ text: string; seen: boolean; note: string | null; scrolls: boolean } | null>(null);
  useLayoutEffect(() => {
    region.current = null;
    return onAskTick(() => {
      if (!ref.current) return;
      const r = nextRegion(region.current, measureRegion(ref.current, region.current?.seen !== true), Date.now());
      region.current = r;
      const next = { text, seen: r.seen, note: regionNote(r), scrolls: r.scrolls };
      setState((s) => (s && s.text === text && s.seen === next.seen && s.note === next.note && s.scrolls === next.scrolls ? s : next));
    });
  }, [ref, text]);
  return state?.text === text ? state : { seen: false, note: null, scrolls: false };
}
