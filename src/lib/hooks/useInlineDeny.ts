// The Deny of every surface that names a request without showing it whole: the roster's row, the
// Overview's card, the Fleet's card. PLIC-31: none of them allows anything — *Review* opens the
// approval zone, the one place that does. A refusal lets nothing happen, so it stays at hand; once
// only, since "always" writes a rule.
//
// The surface clears itself on `permission.resolved`; a failure has to say so in place — `failed`.

import { useState, useSyncExternalStore } from 'react';
import type { SessionMeta } from '../../../contract/common';
import { permissionsDecide } from '../api';
import { inlineDenials, type PermissionAction } from '../permission-actions';
import { requestReplyAvailable, submitRequestReply, subscribeRequestReplies } from '../request-replies';
import type { RosterAsk } from '../rosterStore';
import { useStore } from '../store';

export interface InlineDeny {
  /** What the ask offers that refuses it. */
  denials: PermissionAction[];
  /** False once a reply was sent, from anywhere. */
  open: boolean;
  failed: string | null;
  deny: (action: PermissionAction) => void;
}

export function useInlineDeny(session: SessionMeta, parked: RosterAsk): InlineDeny {
  const [inFlight, setInFlight] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const available = () => requestReplyAvailable(session, parked.blockId);
  const open = useSyncExternalStore(subscribeRequestReplies, available, available) && !inFlight;
  const denials = inlineDenials(parked.ask.allowedDecisions);

  const deny = (action: PermissionAction) => {
    if (!open || !denials.includes(action)) return;
    setInFlight(true);
    setFailed(null);
    const fail = (message: string) => setFailed(message);
    void submitRequestReply(
      useStore.getState().sessions.find((s) => s.id === session.id),
      parked.blockId,
      () => permissionsDecide(session.id, parked.blockId, action.decision, 'local'),
    )
      .then((res) => {
        if (!res.ok) fail(res.error.message);
      })
      .catch(() => fail('Could not reach the app core'))
      .finally(() => setInFlight(false));
  };

  return { denials, open, failed, deny };
}
