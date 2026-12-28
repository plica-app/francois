// FRAN-51 (Figma T1, outcomes 377:40639) — a step of the calm transcript that is not a tool
// call: what you decided (`Allowed once`, `Answered`). Same row as a tool step — dot · verb ·
// target … figure — drawn from the same tokens. What still waits on you is ui/AskReminder, and
// it is answered in the approval zone (PLIC-31): nothing here grants. <AttentionBlock> frames what a
// Cohorte ticket or conversation asks: the person's own words, never a grant.
//
//   <StepThread>                 the 1px spine
//     <StepRow … />              one line
//     <StepIndent … />           what hangs under it
//   </StepThread>

import type { ReactNode } from 'react';
import './step-row.css';

/** What the row says about its state: the dot or the verb takes the colour, nothing else does. */
export type StepRowTone = 'settled' | 'attention' | 'allowed' | 'denied' | 'cancelled';

export function StepThread({ children }: { children: ReactNode }): JSX.Element {
  return <div className="step-thread">{children}</div>;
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
