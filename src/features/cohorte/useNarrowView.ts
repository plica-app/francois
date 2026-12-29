// Whether the Cohorte view is too narrow for the age of its last sync: measured on the view, since
// the roster beside it takes part of the window.

import { useLayoutEffect, useState, type RefObject } from 'react';
import { isNarrowView } from '../../lib/cohorte-sync';

export function useNarrowView(ref: RefObject<HTMLElement>): boolean {
  const [narrow, setNarrow] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const read = () => setNarrow(isNarrowView(el.offsetWidth));
    read();
    const observer = new ResizeObserver(read);
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return narrow;
}
