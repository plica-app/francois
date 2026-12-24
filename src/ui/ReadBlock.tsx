// A block of text someone is asked to approve (PLIC-31 V6-3). It scrolls when it is taller than its
// box, and says so from its real size — how many lines are still under the fold — never from a guess
// on the length of the text. `onSeen` tells its card when the whole of it has been on screen: a jump
// to its end leaves the middle unread (V7-2).

import { useEffect, useRef, type ReactNode } from 'react';
import { useSeenRegion } from '../lib/hooks/useAskGuard';

export interface ReadBlockProps {
  /** The text shown: a new one has to be read again. */
  text: string;
  className: string;
  /** Of the line under it that says what is hidden. */
  noteClassName: string;
  onSeen?: (seen: boolean | null) => void;
  children?: ReactNode;
}

export function ReadBlock({ text, className, noteClassName, onSeen, children }: ReadBlockProps): JSX.Element {
  const ref = useRef<HTMLDivElement>(null);
  const { seen, note, scrolls } = useSeenRegion(ref, text);
  const report = useRef(onSeen);
  report.current = onSeen;
  useEffect(() => {
    report.current?.(seen);
  }, [seen]);
  useEffect(() => () => report.current?.(null), []);
  return (
    <>
      <div ref={ref} className={className} tabIndex={scrolls ? 0 : undefined} role={scrolls ? 'group' : undefined} aria-label={scrolls ? 'Full text' : undefined}>
        {children ?? text}
      </div>
      {note !== null && <div className={noteClassName}>{note}</div>}
    </>
  );
}
