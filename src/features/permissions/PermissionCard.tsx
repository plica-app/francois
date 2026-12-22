import { requestReplyAvailable, requestReplyPending, submitRequestReply } from '../../lib/request-replies';
// permission-guardrails — approval renderer for the SESSION transcript, drawn to
// the calm transcript (FRAN-51, Figma T1 · 373:36999; the disclosed input is 05
// · 133:1634): a `Wants to run` step with its action block under it, and once
// answered one settled step — `Allowed once`, `Denied`, `Always allowed` (06–08).
// The row and the block are src/ui/StepRow.tsx; ./permissions.css owns what is
// inside (no motion). All decision logic is pure in ./permission-card and
// ./permission-code (unit-tested); this file is DOM assembly + card-local UI
// state (chosen tier, disclosure, in-flight flag, inline error).

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
    PermissionConversationBlock,
    PermissionDecision,
    PermissionTier,
} from '../../../contract/permission-guardrails';
import { permissionsDecide, permissionsRemove, sessionOpenRequestUrl } from '../../lib/api';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useTimedError } from '../../lib/hooks/useTimedError';
import { focusedSessionId } from '../../lib/layoutStore';
import { askReasonLine, cardDecisionActions, writesRule } from '../../lib/permission-actions';
import { usePaneCompact } from '../../lib/pane-compact';
import { useStore } from '../../lib/store';
import { compactTarget, fileName } from '../../lib/tool-step';
import { Button } from '../../ui/Button';
import { LoaderCaret } from '../../ui/Loaders';
import { AttentionBlock, StepIndent, StepRow, StepThread, type StepRowTone } from '../../ui/StepRow';
import CodeSurfaceView from './CodeSurface';
import {
    actionButtonKind,
    actionFace,
    cardClass,
    hasDetail,
    outcomeLabel,
    relativeAge,
    rulePreviewScope,
    submitDecision,
    tierControlDimmed,
    tierLabel,
} from './permission-card';
import { askCodeSurface, askTitle } from './permission-code';
import { askStep } from './permission-step';
import './permissions.css';

const TIERS: PermissionTier[] = ['local', 'global'];

export default function PermissionCard({
  b: block,
  sessionId,
}: {
  b: PermissionConversationBlock;
  sessionId: string;
}) {
  if (block.state !== 'pending') return <PermissionOutcome block={block} sessionId={sessionId} />;
  return <PendingPermission block={block} sessionId={sessionId} />;
}

// ---------- pending ----------

function PendingPermission({ block, sessionId }: { block: PermissionConversationBlock; sessionId: string }) {
  // FR-6: local by default — a trust decision made in one repo must not leak.
  const [tier, setTier] = useState<PermissionTier>('local');
  const [inFlight, setInFlight] = useState(false);
  // loaders: WHICH choice is in flight, not just whether one is — so the busy
  // caret (Figma "33 · Loaders") lands on the clicked button alone; the other
  // choices are still disabled via `interactive` below.
  const [pendingDecision, setPendingDecision] = useState<PermissionDecision | null>(null);
  const [open, setOpen] = useState(false);
  const [hovered, setHovered] = useState<PermissionDecision | null>(null);

  // FR-21: ONE live error timer, cleared on unmount and re-armed rather than
  // stacked on repeat failures.
  const { error, setError, schedule } = useTimedError();

  // FR-21 race check: the failure path must not re-enable a card an event
  // already resolved. Ref, so the async submit sees the CURRENT block state.
  const resolvedRef = useRef(false);
  resolvedRef.current = !requestReplyPending(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId);

  // §8.2: the transcript carries no timestamp, so the age is measured from the
  // card's first render.
  const askedAt = useRef(Date.now());
  const rootRef = useRef<HTMLDivElement>(null);
  const now = useElapsedClock(true, 30_000);

  const meta = useStore((s) => s.sessions.find((session) => session.id === sessionId));
  const writable = requestReplyPending(meta, block.blockId);
  const epic = meta?.orchestrator?.epic !== undefined;
  const actions = useMemo(() => cardDecisionActions(block.ask.allowedDecisions, epic), [block.ask.allowedDecisions, epic]);
  const offersRules = actions.some((a) => writesRule(a.decision));
  const interactive = writable && !inFlight && actions.length > 0;
  const detail = hasDetail(block.ask, true);
  // The ask never changes while the card lives, so it is parsed once per block.
  const surface = useMemo(() => askCodeSurface(block.ask), [block.ask]);

  const decide = useCallback(
    (decision: PermissionDecision) => {
      if (
        !interactive ||
        !actions.some((a) => a.decision === decision) ||
        !requestReplyAvailable(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId)
      )
        return;
      setPendingDecision(decision);
      void submitDecision({
        decision,
        tier,
        decide: (d, t) =>
          submitRequestReply(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId, () =>
            permissionsDecide(sessionId, block.blockId, d, t),
          ),
        setInFlight: (v) => {
          setInFlight(v);
          if (!v) setPendingDecision(null); // FR-21 failure path — the card stays interactive
        },
        setError,
        isResolved: () => resolvedRef.current,
        schedule,
      });
    },
    [interactive, actions, sessionId, block.blockId, tier, setError, schedule],
  );

  // The keycaps on each button answer from the keyboard. Capture phase +
  // stopPropagation so `1`–`4` never also reach app-shell's pane shortcuts, and
  // only while THIS card's session is focused and the card is on screen (the
  // transcript stays mounted behind DIFF/SHELL). A digit typed into a text
  // field or the terminal is a digit, not an answer.
  useEffect(() => {
    if (!interactive) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const idx = actions.findIndex((_, i) => String(i + 1) === e.key);
      if (idx === -1) return;
      const el = document.activeElement as HTMLElement | null;
      if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT')) return;
      if (el && el.closest('.xterm') !== null) return;
      if (focusedSessionId(useStore.getState()) !== sessionId) return;
      if (!rootRef.current || rootRef.current.offsetParent === null) return;
      e.preventDefault();
      e.stopPropagation();
      decide(actions[idx]!.decision);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [interactive, sessionId, actions, decide]);

  const compact = usePaneCompact();
  const step = askStep(surface, block.ask.toolName);
  const why = surface.header.blast;
  // hook-diagnostics: why the CLI is asking at all (e.g. a project hook's `ask`).
  const reason = askReasonLine(block.ask);
  const urlRequest = block.ask.toolName === 'MCP' && (() => {
    try { return typeof JSON.parse(block.ask.inputJson).url === 'string'; } catch { return false; }
  })();

  return (
    <div ref={rootRef}>
      <StepThread open>
        <StepRow tone="attention" verb={step.verb} title={step.target} figure={relativeAge(now - askedAt.current)}>
          {compact && surface.kind === 'diff' ? fileName(step.target) : step.target}
        </StepRow>
        <AttentionBlock label="Permission" inFlight={inFlight} className={cardClass('pending', inFlight)}>
          <div className="attention-block__title">{askTitle(surface, block.ask.toolName)}</div>

          <CodeSurfaceView
            surface={surface}
            worktree={meta?.worktree?.branch}
            open={detail ? open : undefined}
            onToggle={detail ? () => setOpen((v) => !v) : undefined}
          />

          {open && <AskDetail block={block} surfaceContext={surface.header.context} />}

          {reason !== null && <div className="pcard__why">{reason}</div>}
          {why !== null && <div className="pcard__why">{why}</div>}

          <div className="pcard__actions">
            {urlRequest && <Button variant="ghost" size="sm" disabled={!interactive} onClick={() => { void sessionOpenRequestUrl({ sessionId, blockId: block.blockId }).then((res) => { if (!res.ok) setError(res.error.message); }).catch(() => setError('Could not open the MCP request page')); }}>open request</Button>}
            {actions.map((a, i) => (
              <Button
                key={a.decision}
                variant={actionButtonKind(a.decision)}
                size="sm"
                className="pcard__choice"
                shortcut={String(i + 1)}
                title={compact ? `${a.label} · ${i + 1}` : a.label}
                disabled={!interactive}
                busy={inFlight && pendingDecision === a.decision}
                onClick={() => decide(a.decision)}
                onMouseEnter={interactive ? () => setHovered(a.decision) : undefined}
                onMouseLeave={interactive ? () => setHovered(null) : undefined}
              >
                {actionFace(a.decision)}
              </Button>
            ))}
            {actions.length === 0 && <span className="attention-block__note">No reply choices are available.</span>}
            <span className="pcard__gap" />
            {/* The tier only scopes the two `always` decisions; hovering a `once`
                one dims it so it is clear the choice does not apply (§8.6). */}
            {offersRules && (
              <div
                role="radiogroup"
                aria-label="Rule scope"
                className={'pcard__scope' + (tierControlDimmed(hovered) ? ' pcard__scope--inert' : '')}
              >
                {TIERS.map((t) => (
                  <button
                    type="button"
                    role="radio"
                    aria-checked={t === tier}
                    key={t}
                    className={'pcard__tier' + (t === tier ? ' pcard__tier--on' : '')}
                    disabled={!interactive}
                    onClick={() => {
                      if (interactive) setTier(t);
                    }}
                  >
                    {capitalize(tierLabel(t))}
                  </button>
                ))}
              </div>
            )}
          </div>

          {offersRules && block.ask.pattern !== '' && (
            <div className="attention-block__note">
              Always allow adds <code className="pcard__pattern">{block.ask.pattern}</code> {rulePreviewScope(tier)}.
            </div>
          )}

          {/* FR-21: inline, transient, never an alert. */}
          {error !== null && <div className="pcard__error">{error}</div>}
        </AttentionBlock>
      </StepThread>
    </div>
  );
}

/** Figma 05 "Arguments": the raw tool input (FR-20), plus the cwd when the surface does not already state it. */
function AskDetail({ block, surfaceContext }: { block: PermissionConversationBlock; surfaceContext: string }) {
  return (
    <>
      {block.ask.inputJson !== '' && <div className="scz pcard__input">{block.ask.inputJson}</div>}
      {block.ask.cwd !== '' && block.ask.cwd !== surfaceContext && <div className="pcard__meta">cwd {block.ask.cwd}</div>}
    </>
  );
}

// ---------- resolved (Figma 06 / 07 / 08) ----------

const OUTCOME_TONE: Record<PermissionConversationBlock['state'], StepRowTone> = {
  pending: 'attention',
  allowed: 'allowed',
  denied: 'denied',
  cancelled: 'cancelled',
};

function PermissionOutcome({ block, sessionId }: { block: PermissionConversationBlock; sessionId: string }) {
  const [open, setOpen] = useState(false);
  const [undo, setUndo] = useState<'idle' | 'busy' | 'done'>('idle');
  const { error, setError, schedule } = useTimedError();
  const setPermissionsOpen = useStore((s) => s.setPermissionsOpen);
  const detail = hasDetail(block.ask, false);
  const rule = block.rule;
  const summary = block.ask.summary || block.ask.toolName || 'tool call';
  const shown = usePaneCompact() ? compactTarget(block.ask.toolName, summary) : summary;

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
    <StepThread>
      <StepRow
        tone={OUTCOME_TONE[block.state]}
        verb={outcomeLabel(block.state, rule)}
        title={rule !== undefined ? rule.pattern : summary}
        figure={rule !== undefined ? <RuleActions undo={undo} onUndo={() => void onUndo()} onEdit={() => setPermissionsOpen(true)} /> : undefined}
      >
        {rule !== undefined ? (
          `${rule.pattern} ${undo === 'done' ? 'removed from' : 'added to'} ${tierLabel(rule.tier)}`
        ) : detail ? (
          <button type="button" className="pdone__summary" onClick={() => setOpen((v) => !v)} aria-expanded={open}>
            {shown}
          </button>
        ) : (
          shown
        )}
      </StepRow>
      {(open || error !== null) && (
        <StepIndent>
          {open && <AskDetail block={block} surfaceContext="" />}
          {error !== null && <div className="pcard__error">{error}</div>}
        </StepIndent>
      )}
    </StepThread>
  );
}

/** Figma 08: `Undo · Edit rules` at the row's right edge. */
function RuleActions({ undo, onUndo, onEdit }: { undo: 'idle' | 'busy' | 'done'; onUndo: () => void; onEdit: () => void }) {
  const busy = undo === 'busy';
  return (
    <>
      {undo !== 'done' && (
        <>
          <button type="button" className="pdone__action" disabled={busy} aria-busy={busy || undefined} onClick={onUndo}>
            {busy && <LoaderCaret />}
            Undo
          </button>
          <span aria-hidden="true">·</span>
        </>
      )}
      <button type="button" className="pdone__action" onClick={onEdit}>
        Edit rules
      </button>
    </>
  );
}

function capitalize(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}
