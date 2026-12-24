// orchestrator FR-13 — the answer to a pending plan, for its card (Deny) and for the approval zone
// (Approve & spawn). The plan leaves the store when the core accepts the answer, never because a
// button was clicked.

import { useCallback, useRef, useState } from 'react';
import type { AppError, SessionId } from '../../../contract/common';
import { orchestratorDecide } from '../../lib/api';
import { useMounted } from '../../lib/hooks/useMounted';
import { useOrchestratorStore } from '../../lib/orchestratorStore';
import { noteReply } from '../../lib/request-replies';
import { decideInput } from './plan-draft';

type Decision = 'approve' | 'deny';

export interface PlanDecision {
  deciding: Decision | null;
  error: string | null;
  decide: (requestId: string, decision: Decision, reason?: string) => void;
  reset: () => void;
}

export function usePlanDecision(orchestratorId: SessionId): PlanDecision {
  const mounted = useMounted();
  const [deciding, setDeciding] = useState<Decision | null>(null);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);

  const decide = (requestId: string, decision: Decision, reason?: string) => {
    if (inFlight.current) return;
    inFlight.current = true;
    noteReply(requestId, true);
    setDeciding(decision);
    setError(null);
    const input = decideInput(requestId, decision, reason);
    // Decided (or already decided): a stale fleet.update must never bring it back. Marked before
    // any mounted check — the store outlives this view.
    const decided = () => useOrchestratorStore.getState().markDecided(orchestratorId, input.requestId);
    const fail = (failure: AppError | null) => {
      noteReply(requestId, false);
      inFlight.current = false;
      const gone = failure?.code === 'ORCH_REQUEST_NOT_PENDING';
      if (gone) decided();
      if (!mounted.current) return;
      setDeciding(null);
      if (gone) void useOrchestratorStore.getState().hydrate(orchestratorId);
      else setError(failure?.message ?? 'Could not reach the app core');
    };
    // On success the store drops the request (markDecided), which unmounts the card.
    void orchestratorDecide(input).then(
      (r) => {
        if (r.ok) decided();
        else fail(r.error);
      },
      () => fail(null),
    );
  };

  const reset = useCallback(() => {
    inFlight.current = false;
    setDeciding(null);
    setError(null);
  }, []);
  return { deciding, error, decide, reset };
}
