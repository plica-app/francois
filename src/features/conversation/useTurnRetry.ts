// Restarting a failed turn. Separate from the composer's own send on purpose: a
// retry must leave the draft, the staged attachments and the chips untouched.

import { useMemo, useRef, useState } from 'react';
import type { ConversationBlock } from '../../../contract/conversation-view';
import { sessionSend } from '../../lib/api';
import { parkPrompt } from '../../lib/pending-queue';
import { showToast } from '../../lib/toast';
import type { TranscriptDispatch } from './conversation-blocks';
import { CONTINUE_PROMPT, retryPlan } from './turn-retry';

export interface TurnRetry {
  sending: boolean;
  /** Absent when the failed prompt is not loaded. */
  onRetry?: () => void;
  /** Absent when the failed turn produced nothing to continue from. */
  onContinue?: () => void;
}

export function useTurnRetry({
  sessionId,
  blocks,
  dispatch,
  setPinned,
}: {
  sessionId: string;
  blocks: readonly ConversationBlock[];
  dispatch: TranscriptDispatch;
  setPinned: (value: boolean) => void;
}): TurnRetry {
  const { prompt, progressed } = useMemo(() => retryPlan(blocks), [blocks]);
  const [sending, setSending] = useState(false);
  // The state alone would let a double click through before the re-render.
  const inFlight = useRef(false);

  const resend = async (text: string) => {
    if (inFlight.current) return;
    inFlight.current = true;
    setSending(true);
    const blockId = crypto.randomUUID();
    dispatch({ t: 'optimisticUser', blockId, text, at: Date.now() });
    setPinned(true);
    try {
      const res = await sessionSend(sessionId, blockId, text);
      if (!res.ok) {
        dispatch({ t: 'remove', blockId });
        showToast(res.error.message, 'error');
      } else if (res.data.queued) {
        // Another turn got there first: the prompt waits in the strip instead.
        dispatch({ t: 'remove', blockId });
        parkPrompt(sessionId, blockId, text);
      }
    } finally {
      inFlight.current = false;
      setSending(false);
    }
  };

  return {
    sending,
    onRetry: prompt === null ? undefined : () => void resend(prompt),
    onContinue: progressed ? () => void resend(CONTINUE_PROMPT) : undefined,
  };
}
