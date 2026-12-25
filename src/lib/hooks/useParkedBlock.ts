// PLIC-31 — a request that was already waiting when the window loaded has no event coming: the card
// in its transcript hands it to the approval zone. True while it can still be answered.

import { useEffect, useRef, useSyncExternalStore } from 'react';
import { requestReplyPending, subscribeRequestReplies } from '../request-replies';
import { useStore } from '../store';

export function useParkedBlock(sessionId: string, blockId: string, park: () => void): boolean {
  const meta = useStore((s) => s.sessions.find((x) => x.id === sessionId));
  const pending = () => requestReplyPending(meta, blockId);
  const waiting = useSyncExternalStore(subscribeRequestReplies, pending, pending);
  // A session at rest waits on nothing: a block left pending on disk is not a request.
  const live = waiting && meta !== undefined && meta.status !== 'idle';
  const send = useRef(park);
  send.current = park;
  useEffect(() => {
    if (live) send.current();
  }, [live, blockId]);
  return live;
}
