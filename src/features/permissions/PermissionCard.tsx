// permission-guardrails — an approval in the SESSION transcript, Graphite & Signal. Pending, it is a
// one-line reminder that leads to the approval zone (./PermissionZone — PLIC-31: nothing is granted
// from the conversation, which the agent writes in). Resolved, it is the one-line outcome of Figma
// 06 "Allowed once", 07 "Denied", 08 "Always allowed". Classes live in ./permissions.css (no motion).

import { useState } from 'react';
import type { PermissionConversationBlock } from '../../../contract/permission-guardrails';
import { permissionsRemove } from '../../lib/api';
import { revealHidden } from '../../lib/ask-content';
import { askLine } from '../../lib/ask-line';
import { useAskZone } from '../../lib/askZoneStore';
import { useParkedBlock } from '../../lib/hooks/useParkedBlock';
import { useTimedError } from '../../lib/hooks/useTimedError';
import { useStore } from '../../lib/store';
import { AskReminder } from '../../ui/AskReminder';
import { LoaderCaret } from '../../ui/Loaders';
import { StateIcon } from '../../ui/StateIcon';
import { hasDetail, outcomeLabel, outcomeStateKind, tierLabel } from './permission-card';
import './permissions.css';

export default function PermissionCard({ b: block, sessionId }: { b: PermissionConversationBlock; sessionId: string }) {
  if (block.state !== 'pending') return <PermissionOutcome block={block} sessionId={sessionId} />;
  return <PendingPermission block={block} sessionId={sessionId} />;
}

// ---------- pending: a reminder ----------

/** It says what waits, and grants nothing: the answer is given in the approval zone (PLIC-31). */
function PendingPermission({ block, sessionId }: { block: PermissionConversationBlock; sessionId: string }) {
  const { ask, blockId } = block;
  const parkAsk = useStore((s) => s.parkAsk);
  const waiting = useParkedBlock(sessionId, blockId, () => parkAsk(sessionId, { blockId, ask }));
  const line = askLine(ask);
  return (
    <AskReminder
      kind="approval"
      label={line.lead}
      text={line.code}
      onReview={waiting ? () => useAskZone.getState().openAsk(sessionId, blockId) : undefined}
    />
  );
}

/** Figma 05 "Arguments": the raw tool input (FR-20), plus the cwd. */
function AskDetail({ block }: { block: PermissionConversationBlock }) {
  const input = revealHidden(block.ask.inputJson);
  const cwd = revealHidden(block.ask.cwd);
  return (
    <>
      {input !== '' && <div className="scz pcard__input">{input}</div>}
      {cwd !== '' && <div className="pcard__meta">{block.ask.agentId ? "session's cwd" : 'cwd'} {cwd}</div>}
    </>
  );
}

// ---------- resolved (Figma 06 / 07 / 08) ----------

function PermissionOutcome({ block, sessionId }: { block: PermissionConversationBlock; sessionId: string }) {
  const [open, setOpen] = useState(false);
  const [undo, setUndo] = useState<'idle' | 'busy' | 'done'>('idle');
  const { error, setError, schedule } = useTimedError();
  const setPermissionsOpen = useStore((s) => s.setPermissionsOpen);
  const detail = hasDetail(block.ask, false);
  const rule = block.rule;
  const summary = revealHidden(block.ask.summary || block.ask.toolName || 'tool call');

  // Figma 08 "Undo": remove the rule the `always` decision wrote. The decision
  // itself already happened — undo only stops it applying to the NEXT ask.
  const onUndo = async () => {
    if (rule === undefined || undo !== 'idle') return;
    setUndo('busy');
    try {
      const res = await permissionsRemove(sessionId, rule.id);
      if (res.ok) {
        setUndo('done');
        return;
      }
      setError(res.error.message);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
    setUndo('idle');
    schedule(() => setError(null), 4000);
  };

  return (
    <div className={`pdone pdone--${block.state}`}>
      <div className="pdone__row">
        <StateIcon kind={outcomeStateKind(block.state)} size={14} />
        <span className="pdone__label">{outcomeLabel(block.state, rule)}</span>
        {rule !== undefined ? (
          <span className="pdone__rule">
            {undo === 'done' ? 'Rule removed from ' : 'Rule added to '}
            {tierLabel(rule.tier)}: <code className="pdone__pattern">{revealHidden(rule.pattern)}</code>
          </span>
        ) : detail ? (
          <button type="button" className="pdone__summary" onClick={() => setOpen((v) => !v)} aria-expanded={open} title={summary}>
            {summary}
          </button>
        ) : (
          <span className="pdone__summary" title={summary}>
            {summary}
          </span>
        )}
        {rule !== undefined && undo !== 'done' && (
          <button
            type="button"
            className="pdone__action pdone__action--strong"
            disabled={undo === 'busy'}
            aria-busy={undo === 'busy' || undefined}
            onClick={() => void onUndo()}
          >
            {undo === 'busy' && <LoaderCaret />}
            Undo
          </button>
        )}
        {rule !== undefined && (
          <button type="button" className="pdone__action" onClick={() => setPermissionsOpen(true)}>
            Edit rules
          </button>
        )}
      </div>
      {open && (
        <div className="pdone__detail">
          <AskDetail block={block} />
        </div>
      )}
      {error !== null && <div className="pcard__error">{error}</div>}
    </div>
  );
}
