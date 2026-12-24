// A turn failed. The session is not over: the banner states the failure and offers
// the ways on, and the composer below it stays live. Cleared by the next turn.

import type { ReactNode } from 'react';
import { Button } from '../../ui/Button';
import './conversation.css';
import type { TurnRetry } from './useTurnRetry';

export function TurnRetryActions({ sending, onRetry, onContinue, disabled }: TurnRetry & { disabled: boolean }) {
  if (!onRetry && !onContinue) return null;
  return (
    <span className="turn-retry">
      {onContinue && (
        <Button size="sm" disabled={disabled || sending} onClick={onContinue} title="Ask the agent to pick up where it stopped">
          Continue
        </Button>
      )}
      {onRetry && (
        <Button size="sm" disabled={disabled || sending} onClick={onRetry} title="Send the last message again">
          Retry
        </Button>
      )}
    </span>
  );
}

export default function TurnFailedBanner({ message, actions }: { message: string | undefined; actions: ReactNode }) {
  return (
    <div className="turn-failed" role="alert">
      <span className="turn-failed__text">{message?.trim() || 'The turn failed.'}</span>
      {actions}
    </div>
  );
}
