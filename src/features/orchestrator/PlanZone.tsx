// A pending spawn plan in the approval zone (PLIC-31): approving starts every session of it, so the
// command line and all that each session is told, runs and may do is there to be read. The
// Conductor's card (./SpawnPlanCard) keeps *Edit plan* and the deny with a reason.

import type { ReactNode } from 'react';
import type { SessionId } from '../../../contract/common';
import { revealHidden, revealInline, shortName } from '../../lib/ask-content';
import { useAskZone } from '../../lib/askZoneStore';
import { useOrchestratorStore } from '../../lib/orchestratorStore';
import { useStore } from '../../lib/store';
import { AskFrame } from '../../ui/AskFrame';
import { ClipText } from '../../ui/ClipText';
import { planChips, planStepsText, spawnTitle } from './plan-draft';
import { usePlanDecision } from './usePlanDecision';
import './orchestrator-plan.css';

export default function PlanZone({ orchestratorId, head, replaces }: { orchestratorId: SessionId; head?: ReactNode; replaces?: boolean }): JSX.Element | null {
  const pending = useOrchestratorStore((s) => s.fleets[orchestratorId]?.pending ?? null);
  const meters = useOrchestratorStore((s) => s.fleets[orchestratorId]?.meters);
  const config = useOrchestratorStore((s) => s.configs[orchestratorId]);
  const session = useStore((s) => s.sessions.find((x) => x.id === orchestratorId)?.name);
  const held = useAskZone((s) => pending !== null && s.heldPlans.has(pending.requestId));
  const { deciding, error, decide } = usePlanDecision(orchestratorId);
  if (pending === null) return null;

  const { requestId, steps } = pending;
  const argv = revealHidden(pending.argv);
  const text = planStepsText(steps);
  const limits = planChips(steps, config, meters)
    .map((c) => `${c.label}: ${revealInline(c.value)}`)
    .join(' · ');
  return (
    <AskFrame
      request={requestId}
      kind="approval"
      title={spawnTitle(steps.length)}
      head={head}
      replaces={replaces}
      name={`Spawn ${steps.length} session${steps.length === 1 ? '' : 's'}`}
      from={`asked by ${shortName(session ?? 'the orchestrator')}`}
      // An edited plan is another text: it is read again.
      text={`${argv}\n${text}\n${limits}`}
      lead={argv}
      cut={held ? 'The plan has unsaved edits: save or revert them to approve.' : null}
      actions={[
        { id: 'approve', label: 'Approve & spawn', grants: true, variant: 'attention', chord: true, busy: deciding === 'approve', disabled: deciding !== null, run: () => decide(requestId, 'approve') },
        { id: 'deny', label: 'Deny', grants: false, variant: 'ghost', busy: deciding === 'deny', disabled: deciding !== null, run: () => decide(requestId, 'deny') },
      ]}
      error={error}
      keys
    >
      <div className="plan-zone__argv">
        <ClipText text={argv} />
      </div>
      <div>
        <ClipText text={text} />
      </div>
      <div className="plan-zone__limits">
        <ClipText text={limits} />
      </div>
    </AskFrame>
  );
}
