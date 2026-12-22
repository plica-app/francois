// FRAN-59 (UN-7) — the compact transcript of a narrow pane. One boolean, measured on the split /
// grid pane (SplitPane.tsx) and read by whatever draws inside it: a step names its file instead of
// its whole path, and `.split-pane--compact` tightens the CSS. The full-width SESSION tab provides
// nothing, so it is never compact.

import { createContext, useContext, useLayoutEffect, useState, type RefObject } from 'react';

/** The 680px reading column plus its 24px gutters: below this the calm transcript is squeezed. */
export const COMPACT_PANE_BELOW_PX = 728;

/** null for a pane with no box yet (hidden, not laid out): keep whatever it was. */
export function isCompactWidth(width: number): boolean | null {
  return width > 0 ? width < COMPACT_PANE_BELOW_PX : null;
}

export const PaneCompactContext = createContext(false);

export function usePaneCompact(): boolean {
  return useContext(PaneCompactContext);
}

/** Measured before paint, then on every resize; re-renders only when the pane crosses the line. */
export function useMeasuredCompact(ref: RefObject<HTMLElement>): boolean {
  const [compact, setCompact] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const read = () => {
      const next = isCompactWidth(el.offsetWidth);
      if (next !== null) setCompact(next);
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return compact;
}
