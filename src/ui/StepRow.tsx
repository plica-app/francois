// FRAN-51 (Figma T1 · 373:36999 approval, 373:37496 question) — a step of the
// calm transcript that is not a tool call: what waits on you (`Wants to run`,
// `Asks`) and what you decided (`Allowed once`, `Answered`). Same row as a tool
// step — dot · verb · target … figure — drawn from the same tokens.
//
//   <StepThread open>            the 1px spine
//     <StepRow … />              one line
//     <AttentionBlock … />       the ask itself: no frame, a violet wash and a 2px rule
//   </StepThread>
//
// Layout only: who may answer, and how, belongs to the feature that renders it.

import type { ReactNode } from 'react';
import './step-row.css';

/** What the row says about its state: the dot or the verb takes the colour, nothing else does. */
export type StepRowTone = 'settled' | 'attention' | 'allowed' | 'denied' | 'cancelled';

/** `open`: something hangs under the last row, so the spine runs down beside it. */
export function StepThread({ open = false, children }: { open?: boolean; children: ReactNode }): JSX.Element {
  return <div className={open ? 'step-thread step-thread--open' : 'step-thread'}>{children}</div>;
}

export interface StepRowProps {
  verb: string;
  tone?: StepRowTone;
  /** The target is a sentence, not code: UI type instead of mono. */
  prose?: boolean;
  /** Hover text — the target truncates on one line. */
  title?: string;
  /** The right edge: an age, a count, or the row's own quiet actions. */
  figure?: ReactNode;
  children?: ReactNode;
}

export function StepRow({ verb, tone = 'settled', prose = false, title, figure, children }: StepRowProps): JSX.Element {
  return (
    <div className={`step-row step-row--${tone}`}>
      <span className="step-row__dot" aria-hidden="true" />
      <span className="step-row__verb">{verb}</span>
      <span className={prose ? 'step-row__target step-row__target--prose' : 'step-row__target'} title={title}>
        {children}
      </span>
      {figure !== undefined && <span className="step-row__figure">{figure}</span>}
    </div>
  );
}

/** What hangs under a row, clear of the spine. */
export function StepIndent({ children }: { children: ReactNode }): JSX.Element {
  return <div className="step-indent">{children}</div>;
}

export interface AttentionBlockProps {
  /** Names the group for a screen reader. */
  label: string;
  /** The answer is on the wire: the block dims. */
  inFlight?: boolean;
  className?: string;
  children: ReactNode;
}

export function AttentionBlock({ label, inFlight = false, className, children }: AttentionBlockProps): JSX.Element {
  const parts = ['attention-block'];
  if (inFlight) parts.push('attention-block--inflight');
  if (className) parts.push(className);
  return (
    <StepIndent>
      <div role="group" aria-label={label} className={parts.join(' ')}>
        {children}
      </div>
    </StepIndent>
  );
}
