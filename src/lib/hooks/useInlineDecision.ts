// The ONE path every inline Allow / Deny takes — the roster's approval card, the Overview's
// approval card and the orchestrator's Fleet card (orchestrator FR-22: "the same inline Allow /
// Deny as any NEEDS YOU row"). It answers the parked ask through permission-guardrails'
// `permissions_decide`, guarded by request-replies so a reply already sent (or a request already
// resolved) is never sent twice. Once-only decisions: "always" writes a rule, which is a trust
// decision that belongs beside the full tool input in the transcript's own card.
//
// PLIC-31: an Allow here needs the surface's line to be the whole request (V5-1), that line to have
// been on screen, all of it (V6-3), and its buttons to have stood there for a moment (V6-6).
//
// The card clears itself on `permission.resolved`; a failure has to say so in place, since the
// card is the only thing on screen that asked — hence `failed`.

import { useState, useSyncExternalStore, type RefObject } from 'react';
import type { PermissionAsk, PermissionDecision, SessionMeta } from '../../../contract/common';
import { permissionsDecide } from '../api';
import { ONE_LINE_MAX, askFitsOneLine } from '../ask-content';
import { askReasonLine, inlineDecisionActions, type PermissionAction } from '../permission-actions';
import { requestReplyAvailable, submitRequestReply, subscribeRequestReplies } from '../request-replies';
import type { RosterAsk } from '../rosterStore';
import { useStore } from '../store';
import { useAskGuard, useSeenRegion } from './useAskGuard';

export interface InlineDecision {
  /** The once-only actions the ask offers, allows first — no Allow when `whole` is false. */
  actions: PermissionAction[];
  /**
   * PLIC-31 V5-1: the surface's one line is the whole request. When it is not, Allow is not offered
   * there: it belongs to the session's own card, which shows every argument.
   */
  whole: boolean;
  /** The action can be taken now. An Allow waits; nothing can once a reply was sent, from anywhere. */
  offered: (action: PermissionAction) => boolean;
  /** What the line does not show yet; null when it shows it all. */
  note: string | null;
  failed: string | null;
  decide: (decision: PermissionDecision) => void;
}

export interface InlineSurface {
  /** The element that shows the request, and its text. */
  shown: RefObject<HTMLElement>;
  text: string;
  /** The row that holds the buttons. */
  row: RefObject<HTMLElement>;
  filter?: (action: PermissionAction) => boolean;
  /** The longest command the surface prints whole. */
  maxLine?: number;
  /** False when the surface has no line for why the ask was raised. */
  showsReason?: boolean;
}

/** The longest reason a one-line surface prints whole. */
const REASON_MAX = 160;

const samePath = (a: string, b: string) => {
  const plain = (p: string) => p.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
  return plain(a) === plain(b);
};

/** True when the surface's line leaves nothing out: the command, why it asks, and where it runs. */
export function saysItAll(ask: PermissionAsk, sessionCwd: string, surface: Pick<InlineSurface, 'maxLine' | 'showsReason'>): boolean {
  const reason = askReasonLine(ask) ?? '';
  if (reason !== '' && (surface.showsReason === false || reason.length > REASON_MAX || reason.includes('\n'))) return false;
  // These surfaces show the session, not a folder: one that is not the session's has to be read.
  if (ask.cwd !== '' && !samePath(ask.cwd, sessionCwd)) return false;
  // Nor do they say that a subagent asks, whose folder is not known (V7-6).
  if (ask.agentId) return false;
  return askFitsOneLine(ask, surface.maxLine ?? ONE_LINE_MAX);
}

export function useInlineDecision(session: SessionMeta, parked: RosterAsk, surface: InlineSurface): InlineDecision {
  const [inFlight, setInFlight] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const available = () => requestReplyAvailable(session, parked.blockId);
  const writable = useSyncExternalStore(subscribeRequestReplies, available, available);
  const { armed, accepts } = useAskGuard(parked.blockId, surface.row);
  const { seen, note } = useSeenRegion(surface.shown, surface.text);
  const whole = saysItAll(parked.ask, session.cwd, surface);
  const actions = inlineDecisionActions(parked.ask.allowedDecisions).filter((a) => (surface.filter?.(a) ?? true) && (whole || !a.allow));
  const offered = (a: PermissionAction) => writable && !inFlight && (!a.allow || (armed && seen));

  const decide = (decision: PermissionDecision) => {
    const action = actions.find((a) => a.decision === decision);
    if (!action || !offered(action) || (action.allow && !accepts())) return;
    setInFlight(true);
    setFailed(null);
    void submitRequestReply(
      useStore.getState().sessions.find((s) => s.id === session.id),
      parked.blockId,
      () => permissionsDecide(session.id, parked.blockId, decision, 'local'),
    ).then((res) => {
      setInFlight(false);
      if (!res.ok) setFailed(res.error.message);
    });
  };

  return { actions, whole, offered, note, failed, decide };
}
