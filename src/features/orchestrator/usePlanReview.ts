// orchestrator FR-9/FR-10/FR-13, §8 "61" — the one owner of a pending plan's review state, shared
// by the Conductor's plan card and the PROPOSED PLAN pane (the host calls it once and hands it to
// both). The plan itself is store-driven: the card disappears when `pending` leaves the store —
// the next `fleet.update`, or the core accepting our decision (`markDecided` strips it so a stale
// `fleet.update` can never bring it back) — never merely because a button was clicked. The draft lives only here; only
// `orchestratorEditPlan` writes it, and it is discarded when `pending.requestId` changes or goes
// away. A new `fleet.update` for the SAME request (a meter tick, our own save) leaves it alone.
//
// The card's deny form (`denying`, `reason`) lives here too, not in the card: the host may move
// the card between the transcript row and the pinned slot, and a remount must never lose a
// half-typed reason. While a Save is in flight every draft mutation is a no-op (the pane disables
// its controls too), and the core's answer is rebased onto the draft by position (`rebaseDraft`)
// so an open step editor stays on its step.

import { useCallback, useEffect, useState } from 'react';
import type { AppError, SessionId } from '../../../contract/common';
import type { FleetMeters, OrchestratorConfig, PlanStep, SpawnPlan } from '../../../contract/orchestrator';
import { orchestratorEditPlan } from '../../lib/api';
import { useAskZone } from '../../lib/askZoneStore';
import { useMounted } from '../../lib/hooks/useMounted';
import { useOrchestratorStore } from '../../lib/orchestratorStore';
import { useStore } from '../../lib/store';
import {
  addStep,
  draftFromPlan,
  dropStep,
  editStep,
  isDirty,
  moveStep,
  rebaseDraft,
  saveFailure,
  toEditPlanInput,
  type PlanDraft,
  type PlanError,
  type StepPatch,
} from './plan-draft';
import { usePlanDecision } from './usePlanDecision';

export interface PlanReview {
  orchestratorId: SessionId;
  pending: SpawnPlan | null;
  config: OrchestratorConfig | undefined;
  meters: FleetMeters | undefined;
  /** What the pane shows: the draft while editing, else the pending plan's steps. */
  steps: readonly (PlanStep & { key?: string })[];
  editing: boolean;
  dirty: boolean;
  /** The card's deny form is open. */
  denying: boolean;
  /** The deny reason being typed. */
  reason: string;
  setDenying: (open: boolean) => void;
  setReason: (reason: string) => void;
  /** The deny is on its way. */
  deciding: boolean;
  saving: boolean;
  /** A decide failure, shown on the card. */
  cardError: string | null;
  /** A save failure the core tied to no step. */
  paneError: string | null;
  /** 1-based step (as sent) → the core's refusal. */
  stepErrors: Readonly<Record<number, PlanError>>;
  /** Opens the approval zone on the plan: the one place that approves it (PLIC-31). */
  review: () => void;
  deny: (reason: string) => void;
  startEdit: () => void;
  revert: () => void;
  save: () => void;
  move: (from: number, to: number) => void;
  drop: (index: number) => void;
  add: () => void;
  edit: (index: number, patch: StepPatch) => void;
}

const NO_ERRORS: Readonly<Record<number, PlanError>> = {};

export function usePlanReview(orchestratorId: SessionId): PlanReview {
  const pending = useOrchestratorStore((s) => s.fleets[orchestratorId]?.pending ?? null);
  const meters = useOrchestratorStore((s) => s.fleets[orchestratorId]?.meters);
  const config = useOrchestratorStore((s) => s.configs[orchestratorId]);
  const projects = useStore((s) => s.projects);
  const mounted = useMounted();

  const [draft, setDraft] = useState<PlanDraft | null>(null);
  const answer = usePlanDecision(orchestratorId);
  const [denying, setDenying] = useState(false);
  const [reason, setReason] = useState('');
  const [saving, setSaving] = useState(false);
  const [paneError, setPaneError] = useState<string | null>(null);
  const [stepErrors, setStepErrors] = useState<Readonly<Record<number, PlanError>>>(NO_ERRORS);

  // Keyed on the requestId STRING (adjusting state during render): every fleet.update carries a
  // fresh `pending` object, so keying on the object would wipe the draft on a meter tick.
  const requestId = pending?.requestId ?? null;
  const [reviewing, setReviewing] = useState(requestId);
  if (reviewing !== requestId) {
    setReviewing(requestId);
    setDraft(null);
    answer.reset();
    setDenying(false);
    setReason('');
    setSaving(false);
    setPaneError(null);
    setStepErrors(NO_ERRORS);
  }
  const liveDraft = draft !== null && draft.requestId === requestId ? draft : null;

  const dirty = liveDraft !== null && pending !== null && isDirty(liveDraft, pending);
  // The zone shows the plan the core has: it approves nothing while another one is being written.
  const holdPlan = useAskZone((s) => s.holdPlan);
  const held = dirty || saving;
  useEffect(() => {
    if (requestId === null || !held) return;
    holdPlan(requestId, true);
    return () => holdPlan(requestId, false);
  }, [requestId, held, holdPlan]);

  const reload = useCallback(() => void useOrchestratorStore.getState().hydrate(orchestratorId), [orchestratorId]);

  // While Save is in flight the draft is frozen: an edit made now would be overwritten by the
  // core's answer (and never sent).
  const structural = (fn: (d: PlanDraft) => PlanDraft) => {
    if (saving) return;
    setDraft((d) => (d ? fn(d) : d));
    setStepErrors(NO_ERRORS);
  };

  const save = () => {
    if (!liveDraft || !dirty || saving) return;
    setSaving(true);
    setPaneError(null);
    setStepErrors(NO_ERRORS);
    const requestId = liveDraft.requestId;
    const fail = (error: AppError | null) => {
      const route = saveFailure(error);
      // Already decided: the same signal as a decide answered NOT_PENDING (marked before any mounted check).
      if (route.kind === 'gone') useOrchestratorStore.getState().markDecided(orchestratorId, requestId);
      if (!mounted.current) return;
      setSaving(false);
      if (route.kind === 'gone') {
        setDraft(null);
        reload();
      } else if (route.kind === 'step') setStepErrors({ [route.error.step!]: route.error });
      else setPaneError(route.message);
    };
    void orchestratorEditPlan(toEditPlanInput(liveDraft)).then(
      (r) => {
        if (!r.ok) return fail(r.error);
        if (!mounted.current) return;
        setSaving(false);
        // Rebase onto what the core resolved, keys kept by position; stay in edit mode, now clean.
        setDraft((d) => (d && d.requestId === r.data.requestId ? rebaseDraft(d, r.data) : draftFromPlan(r.data)));
      },
      () => fail(null),
    );
  };

  return {
    orchestratorId,
    pending,
    config,
    meters,
    steps: liveDraft?.steps ?? pending?.steps ?? [],
    editing: liveDraft !== null,
    dirty,
    denying,
    reason,
    setDenying,
    setReason,
    deciding: answer.deciding !== null,
    saving,
    cardError: answer.error,
    paneError,
    stepErrors,
    review: () => {
      if (requestId !== null) useAskZone.getState().openAsk(orchestratorId, requestId);
    },
    deny: (reason) => {
      if (requestId !== null) answer.decide(requestId, 'deny', reason);
    },
    startEdit: () => {
      if (!pending || liveDraft) return;
      setDraft(draftFromPlan(pending));
      // It would take the room of the editor; *Review* brings it back.
      useAskZone.getState().postpone(pending.requestId);
    },
    revert: () => {
      if (saving) return;
      setDraft(null);
      setPaneError(null);
      setStepErrors(NO_ERRORS);
    },
    save,
    move: (from, to) => structural((d) => moveStep(d, from, to)),
    drop: (index) => structural((d) => dropStep(d, index)),
    add: () => structural((d) => addStep(d, { config, projects })),
    edit: (index, patch) => {
      if (!saving) setDraft((d) => (d ? editStep(d, index, patch) : d));
    },
  };
}

