// permission-guardrails in the approval zone (PLIC-31): the parked tool call and its answers, in the
// one card that can say yes (ui/AskFrame). The transcript only keeps a reminder (./PermissionCard).
// Decision logic is pure in ./permission-card and ./permission-code.

import { useMemo, useRef, useState, type ReactNode } from 'react';
import type { PermissionDecision, PermissionTier } from '../../../contract/permission-guardrails';
import { permissionsDecide, sessionOpenRequestUrl } from '../../lib/api';
import { revealHidden, revealInline, shortName } from '../../lib/ask-content';
import { useTimedError } from '../../lib/hooks/useTimedError';
import { askReasonLine, permissionActions, writesRule } from '../../lib/permission-actions';
import { requestReplyAvailable, requestReplyPending, submitRequestReply } from '../../lib/request-replies';
import type { RosterAsk } from '../../lib/rosterStore';
import { useStore } from '../../lib/store';
import { AskFrame, type AskAction } from '../../ui/AskFrame';
import { ClipText } from '../../ui/ClipText';
import { tabClassName } from '../../ui/Tab';
import CodeSurfaceView from './CodeSurface';
import { actionButtonKind, actionFace, rulePreviewScope, submitDecision, tierLabel } from './permission-card';
import { askCodeSurface, askTitle, surfaceLead } from './permission-code';
import './permissions.css';

const TIERS: PermissionTier[] = ['local', 'global'];

export default function PermissionZone({ sessionId, parked, head, replaces }: { sessionId: string; parked: RosterAsk; head?: ReactNode; replaces?: boolean }): JSX.Element {
  const { ask, blockId } = parked;
  // FR-6: local by default — a trust decision made in one repo must not leak.
  const [tier, setTier] = useState<PermissionTier>('local');
  const [sending, setSending] = useState<PermissionDecision | null>(null);
  const { error, setError, schedule } = useTimedError();
  const meta = useStore((s) => s.sessions.find((x) => x.id === sessionId));
  const surface = useMemo(() => askCodeSurface(ask), [ask]);
  const offered = permissionActions(ask.allowedDecisions);
  const session = () => useStore.getState().sessions.find((s) => s.id === sessionId);

  // One reply at a time, whatever the hand: state would only say so at the next render.
  const inFlight = useRef(false);
  const decide = (decision: PermissionDecision) => {
    if (inFlight.current || !requestReplyAvailable(session(), blockId)) return;
    void submitDecision({
      decision,
      tier,
      decide: (d, t) => submitRequestReply(session(), blockId, () => permissionsDecide(sessionId, blockId, d, t)),
      setInFlight: (on) => {
        inFlight.current = on;
        setSending(on ? decision : null);
      },
      setError,
      isResolved: () => !requestReplyPending(session(), blockId),
      schedule,
    });
  };
  const openUrl = () => {
    void sessionOpenRequestUrl({ sessionId, blockId })
      .then((res) => {
        if (!res.ok) setError(res.error.message);
      })
      .catch(() => setError('Could not open the MCP request page'));
  };

  const actions: AskAction[] = offered.map((a, i) => ({
    id: a.decision,
    label: actionFace(a.decision),
    grants: a.allow,
    variant: actionButtonKind(a.decision),
    hotkey: String(i + 1),
    title: a.label,
    busy: sending === a.decision,
    disabled: sending !== null,
    run: () => decide(a.decision),
  }));
  if (asksForPage(ask.toolName, ask.inputJson)) actions.unshift({ id: 'page', label: 'Open request', grants: true, variant: 'secondary', disabled: sending !== null, run: openUrl });

  const reason = askReasonLine(ask);
  const rule = offered.some((a) => writesRule(a.decision)) && ask.pattern !== '' ? revealHidden(ask.pattern) : null;
  const subagent = (ask.agentId ?? '') !== '';

  return (
    <AskFrame
      request={blockId}
      kind="approval"
      title={askTitle(surface, ask.toolName)}
      head={head}
      replaces={replaces}
      name={revealInline(ask.toolName.trim() || 'Tool call')}
      from={`${subagent ? 'asked by a subagent of' : 'asked by'} ${shortName(meta?.name ?? 'a session')}`}
      text={ask.inputJson}
      lead={surfaceLead(surface)}
      warning={surface.header.blast}
      cut={surface.whole ? null : 'This request is not shown in full, so it cannot be allowed. Deny it and ask the agent for a smaller step.'}
      actions={actions}
      hint={actions.length === 0 ? 'No reply choices are available.' : undefined}
      error={error}
      // hook-diagnostics: why the CLI asks at all. It may quote the agent, so it stays out of the box.
      after={reason === null ? null : { label: 'Why it asks', text: reason, short: true }}
      said={surface.header.said || null}
      keys
      choices={
        rule !== null && (
          <div role="radiogroup" aria-label="Rule scope" className="tab-group pcard__scope">
            {TIERS.map((t) => (
              <button type="button" role="radio" aria-checked={t === tier} key={t} className={tabClassName(t === tier, 'md', 'pcard__tier')} disabled={sending !== null} onClick={() => setTier(t)}>
                <span className="tab__label">{tierLabel(t)}</span>
              </button>
            ))}
          </div>
        )
      }
    >
      <CodeSurfaceView surface={surface} sessionCwd={meta && revealHidden(meta.cwd ?? '')} subagent={subagent} />
      {rule !== null && (
        <div className="pcard__why">
          Always allow adds this rule {rulePreviewScope(tier)}: <ClipText text={rule} />
        </div>
      )}
    </AskFrame>
  );
}

/** An MCP server that asks for a page to be opened. */
function asksForPage(tool: string, inputJson: string): boolean {
  if (tool !== 'MCP') return false;
  try {
    return typeof (JSON.parse(inputJson) as { url?: unknown }).url === 'string';
  } catch {
    return false;
  }
}
