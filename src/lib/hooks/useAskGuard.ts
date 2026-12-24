// PLIC-31 V6-1, V6-3, V6-6 — the guard of every button and key that can allow something. A surface
// gives it the row of its buttons; it says when an Allow is `armed` (drawn enabled), and `accepts`
// is asked again at the very click, whatever is drawn. The rules are in ../ask-sight.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type RefObject } from 'react';
import { askKeysWork, registerAskCard, subscribeAskKeys } from '../ask-keys';
import { ASK_ARM_MS, isArmed, isStill, measureRegion, nextRegion, nextSight, onAskTick, regionNote, wholeOnScreen, type AskSight, type Region } from '../ask-sight';
import { requestsChangedAt } from '../request-replies';

export interface AskGuard {
  /** The request has been on screen long enough. */
  armed: boolean;
  /** Asked at the click: armed, and the buttons did not just move under the pointer. */
  accepts: () => boolean;
}

/** `ref` is the row that holds the buttons of the request `blockId`. */
export function useAskGuard(blockId: string, ref: RefObject<HTMLElement>): AskGuard {
  const sight = useRef<AskSight | null>(null);
  // Which request is armed, not whether one is: a surface that shows the next one starts again.
  const [armedFor, setArmedFor] = useState<string | null>(null);

  const look = useCallback(() => {
    const now = Date.now();
    sight.current = nextSight(sight.current, wholeOnScreen(ref.current), now);
    return isArmed(sight.current, requestsChangedAt(), now) && isStill(sight.current, now);
  }, [ref]);

  useEffect(() => {
    sight.current = null;
    return onAskTick(() => {
      look();
      setArmedFor(isArmed(sight.current, requestsChangedAt(), Date.now()) ? blockId : null);
    });
  }, [blockId, look]);

  const armed = armedFor === blockId;
  return { armed, accepts: useCallback(() => armed && look(), [armed, look]) };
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

/**
 * The keys of a card that waits. `act` says what a key does (ask-keys decides whether it does it);
 * the answer is true while the keys work, so a card shows a keycap only then.
 */
export function useAskKeys(card: { sessionId: string; blockId: string; ref: RefObject<HTMLElement>; enabled: boolean; act: (key: string) => (() => void) | null }): { keys: boolean; alone: boolean } {
  const { sessionId, blockId, ref, enabled } = card;
  const act = useRef(card.act);
  act.current = card.act;
  const [whole, setWhole] = useState(false);
  const alone = useSyncExternalStore(subscribeAskKeys, () => askKeysWork(sessionId), () => true);

  useEffect(() => {
    if (!enabled) return;
    let sight: AskSight | null = null;
    const look = () => {
      sight = nextSight(sight, wholeOnScreen(ref.current), Date.now());
    };
    const offTick = onAskTick(() => {
      look();
      setWhole(sight !== null);
    });
    const offCard = registerAskCard({
      sessionId,
      blockId,
      sight: () => {
        look();
        return sight;
      },
      act: (key) => act.current(key),
    });
    return () => {
      offTick();
      offCard();
      setWhole(false);
    };
  }, [enabled, sessionId, blockId, ref]);

  return { keys: enabled && alone && whole, alone };
}

/** Past the wait every request has: then something of it is really out of sight. */
const MISSING_MS = ASK_ARM_MS * 2;

/**
 * The blocks of one card: `unseen` while any of them has a part that does not count as shown.
 * `missing` is when the card says so. It does not depend on what is on screen at that moment, or the
 * sentence would push the buttons away, vanish, and come back.
 */
export function useUnseen(): { unseen: boolean; missing: boolean; report: (id: string, seen: boolean | null) => void } {
  const [parts, setParts] = useState<Readonly<Record<string, boolean>>>({});
  const report = useCallback((id: string, seen: boolean | null) => {
    setParts((p) => {
      if (seen === null) {
        const { [id]: gone, ...rest } = p;
        return gone === undefined ? p : rest;
      }
      return p[id] === seen ? p : { ...p, [id]: seen };
    });
  }, []);
  const unseen = Object.values(parts).some((seen) => !seen);
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!unseen) return;
    const t = setTimeout(() => setLate(true), MISSING_MS);
    return () => {
      clearTimeout(t);
      setLate(false);
    };
  }, [unseen]);
  return { unseen, missing: unseen && late, report };
}
