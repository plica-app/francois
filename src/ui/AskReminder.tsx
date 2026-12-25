// PLIC-31 — in a conversation, a request that waits is only a reminder: one line that says so, and
// the button that opens the approval zone on it. It can be scrolled away, stretched or drawn over
// without harm, since nothing is granted from here.

import { Button } from './Button';
import { StateIcon } from './StateIcon';
import './ask-frame.css';

export function AskReminder({ kind, label, text, onReview }: { kind: 'approval' | 'question'; label: string; text: string; onReview?: () => void }): JSX.Element {
  return (
    <div className="ask-reminder">
      <StateIcon kind={kind} size={14} />
      <span className="ask-reminder__label">{label}</span>
      <span className="ask-reminder__text truncate" title={text}>
        {text}
      </span>
      {onReview && (
        <Button size="sm" onClick={onReview}>
          Review
        </Button>
      )}
    </div>
  );
}
