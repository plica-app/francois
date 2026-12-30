// orchestrator §8 "61 · Pending plan" — the Conductor's **Spawn N sessions?** card (Figma
// "Spawn approval" 334:31265, light twin in L61 335:31928). The visual sibling of the approval
// card (permissions.css `.pcard`): violet tint, because a pending plan is the session blocked on
// you. The argv is the core's FR-11 rendering, shown verbatim — never rebuilt here. The card
// renders in place of the Bash row that submitted the plan, or pinned above the composer (the host
// decides once per request, ./usePlanAnchor). It goes away when `pending` leaves the store — a
// `fleet.update` clearing it, or the core accepting the decision (usePlanReview → markDecided).
//
// PLIC-31: it approves nothing. *Review* (and ⌘⏎ / Ctrl+Enter inside the card) opens the approval zone,
// which shows all that would start (./PlanZone); here are *Edit plan* and the deny with a reason.

import type { KeyboardEvent } from 'react';
import { revealHidden } from '../../lib/ask-content';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { Button } from '../../ui/Button';
import { StateIcon } from '../../ui/StateIcon';
import { DENY_REASON_MAX, isApproveChord, planAge, planChips, planSummary, spawnTitle } from './plan-draft';
import type { PlanReview } from './usePlanReview';
import './orchestrator-plan.css';

export function SpawnPlanCard({ review }: { review: PlanReview }) {
  // The deny form's state is the review's, so moving the card (a remount) never loses it.
  const { pending, config, meters, deciding, editing, dirty, denying, reason, setDenying, setReason } = review;
  const now = useElapsedClock(pending !== null, 30_000);
  if (!pending) return null;

  const steps = pending.steps;
  const title = spawnTitle(steps.length);
  const chips = planChips(steps, config, meters);
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (!isApproveChord(e)) return;
    e.preventDefault();
    e.stopPropagation();
    review.review();
  };

  return (
    <div className="plan-card" tabIndex={-1} onKeyDown={onKeyDown} aria-label={title} role="group">
      <div className="plan-card__head">
        <StateIcon kind="approval" size={13} />
        <span className="plan-card__title">{title}</span>
        <span className="plan-card__gap" />
        <span className="plan-card__age">{planAge(Math.max(0, now - pending.createdAt))}</span>
      </div>

      <p className="plan-card__summary">{revealHidden(planSummary(steps, meters?.maxParallel ?? config?.limits.maxParallel))}</p>

      <div className="plan-chips">
        {chips.map((c) => (
          <span key={c.label} className="plan-chip">
            <span className="plan-chip__label">{c.label}</span>
            <span className="plan-chip__value">{revealHidden(c.value)}</span>
          </span>
        ))}
      </div>

      {denying ? (
        <div className="plan-card__deny">
          <textarea
            className="plan-card__reason"
            value={reason}
            maxLength={DENY_REASON_MAX}
            placeholder="Why not? (optional — the orchestrator reads it)"
            aria-label="Deny reason"
            autoFocus
            onChange={(e) => setReason(e.target.value)}
            onKeyDown={(e) => {
              if (isApproveChord(e)) {
                // Inside the reason field the chord confirms the deny, never approves.
                e.preventDefault();
                e.stopPropagation();
                review.deny(reason);
              } else if (e.key === 'Escape') {
                e.stopPropagation();
                setDenying(false);
              }
            }}
          />
          <div className="plan-card__actions">
            <Button variant="danger" busy={deciding} onClick={() => review.deny(reason)}>
              Confirm
            </Button>
            <Button variant="ghost" disabled={deciding} onClick={() => setDenying(false)}>
              Cancel
            </Button>
            <span className="plan-card__gap" />
            <span className="plan-card__count">
              {reason.length} / {DENY_REASON_MAX}
            </span>
          </div>
        </div>
      ) : (
        <div className="plan-card__actions">
          <Button variant="secondary" shortcut="⌘⏎" onClick={review.review}>
            Review
          </Button>
          <Button disabled={editing || deciding} onClick={review.startEdit}>
            Edit plan
          </Button>
          <span className="plan-card__gap" />
          <Button variant="ghost" disabled={deciding} onClick={() => setDenying(true)}>
            Deny
          </Button>
        </div>
      )}

      {dirty && <div className="plan-card__note">The plan has unsaved edits — save or revert them to approve.</div>}
      {review.cardError !== null && <div className="plan-card__error">{review.cardError}</div>}
    </div>
  );
}
