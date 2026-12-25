// What a failed turn can be restarted with, read off the transcript.

import type { ConversationBlock } from '../../../contract/conversation-view';

/** Sent by *Continue*: the thread already holds the prompt and the work done so far. */
export const CONTINUE_PROMPT = 'Continue from where you left off.';

export interface RetryPlan {
  /** The prompt *Retry* sends again, or null when it is not in the loaded blocks. */
  prompt: string | null;
  /** Whether the turn produced anything before it failed, so *Continue* has something to pick up. */
  progressed: boolean;
}

/**
 * The last prompt and whether it got anywhere. A slash command answered by a card
 * (`/model` before a retry) is not a turn, so the search steps over it.
 */
export function retryPlan(blocks: readonly ConversationBlock[]): RetryPlan {
  let progressed = false;
  for (let i = blocks.length - 1; i >= 0; i--) {
    const b = blocks[i]!;
    if (b.kind === 'user') {
      if (blocks[i + 1]?.kind === 'command') continue;
      return { prompt: b.text.trim() ? b.text : null, progressed };
    }
    if (b.kind === 'assistant' || b.kind === 'tool' || b.kind === 'subagent') progressed = true;
  }
  return { prompt: null, progressed };
}
