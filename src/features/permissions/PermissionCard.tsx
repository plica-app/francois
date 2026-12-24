import { requestReplyAvailable, requestReplyPending, submitRequestReply } from '../../lib/request-replies';
// permission-guardrails — approval card renderer for the SESSION transcript,
// drawn to Graphite & Signal: Figma 04 "Permission / Pending", 05 "/ Detail"
// (the raw input disclosed), and the one-line outcomes 06 "Allowed once",
// 07 "Denied", 08 "Always allowed". Classes live in ./permissions.css (no
// motion). All decision logic is pure in ./permission-card and
// ./permission-code (unit-tested); this file is DOM assembly + card-local UI
// state (chosen tier, disclosure, in-flight flag, inline error).

import { useCallback, useMemo, useRef, useState } from 'react';
import type {
    PermissionConversationBlock,
    PermissionDecision,
    PermissionTier,
} from '../../../contract/permission-guardrails';
import { permissionsDecide, permissionsRemove, sessionOpenRequestUrl } from '../../lib/api';
import { revealHidden } from '../../lib/ask-content';
import { useAskGuard, useAskKeys, useUnseen } from '../../lib/hooks/useAskGuard';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useTimedError } from '../../lib/hooks/useTimedError';
import { askReasonLine, permissionActions, writesRule } from '../../lib/permission-actions';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { ReadBlock } from '../../ui/ReadBlock';
import { LoaderCaret } from '../../ui/Loaders';
import { StateIcon } from '../../ui/StateIcon';
import { Tag } from '../../ui/Tag';
import { tabClassName } from '../../ui/Tab';
import CodeSurfaceView from './CodeSurface';
import {
    actionButtonKind,
    actionFace,
    cardClass,
    hasDetail,
    outcomeLabel,
    outcomeStateKind,
    relativeAge,
    rulePreviewScope,
    submitDecision,
    tierControlDimmed,
    tierLabel,
} from './permission-card';
import { askCodeSurface, askTitle } from './permission-code';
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

// ---------- pending (Figma 04 / 05) ----------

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
  // The warnings and the buttons under them: all of it is on screen when an Allow counts (V8-1).
  const decisionRef = useRef<HTMLDivElement>(null);
  // PLIC-31 V6-1, V6-3: an Allow waits until its card has been on screen for a moment, and until
  // every part of the request was (`unseen`).
  const { armed, accepts } = useAskGuard(block.blockId, decisionRef);
  const { unseen, missing, report } = useUnseen();
  const now = useElapsedClock(true, 30_000);

  const meta = useStore((s) => s.sessions.find((session) => session.id === sessionId));
  const writable = requestReplyPending(meta, block.blockId);
  const actions = useMemo(() => permissionActions(block.ask.allowedDecisions), [block.ask.allowedDecisions]);
  const offersRules = actions.some((a) => writesRule(a.decision));
  const interactive = writable && !inFlight && actions.length > 0;
  const detail = hasDetail(block.ask, true);
  // The ask never changes while the card lives, so it is parsed once per block.
  const surface = useMemo(() => askCodeSurface(block.ask), [block.ask]);
  // PLIC-31 V5-1: what the card could not show in full can only be refused.
  const refusedOnly = !surface.whole;

  const decide = useCallback(
    (decision: PermissionDecision) => {
      if (
        !interactive ||
        !actions.some((a) => a.decision === decision && !(refusedOnly && a.allow)) ||
        !requestReplyAvailable(useStore.getState().sessions.find((s) => s.id === sessionId), block.blockId)
      )
        return;
      if (actions.some((a) => a.decision === decision && a.allow) && (unseen || !accepts())) return;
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
    [interactive, actions, refusedOnly, unseen, accepts, sessionId, block.blockId, tier, setError, schedule],
  );

  const offered = (a: (typeof actions)[number]) => interactive && !(a.allow && (refusedOnly || !armed || unseen));

  // The keycaps on each button answer from the keyboard, through the one listener of lib/ask-keys:
  // it alone decides whether this card is the one the press is for.
  const { keys, alone } = useAskKeys({
    sessionId,
    blockId: block.blockId,
    ref: rootRef,
    enabled: interactive,
    act: (key) => {
      const action = actions.find((_, i) => String(i + 1) === key);
      if (!action) return null;
      return () => decide(action.decision);
    },
  });

  const why = surface.header.blast;
  const subagent = (block.ask.agentId ?? '') !== '';
  const reason = askReasonLine(block.ask);
  const urlRequest = block.ask.toolName === 'MCP' && (() => {
    try { return typeof JSON.parse(block.ask.inputJson).url === 'string'; } catch { return false; }
  })();

  return (
    <div ref={rootRef} className={cardClass('pending', inFlight)}>
      <div className="pcard__head">
        <StateIcon kind="approval" size={14} />
        <span className="pcard__label">Permission</span>
        {block.ask.toolName !== '' && <Tag>{revealHidden(block.ask.toolName)}</Tag>}
        <span className="pcard__gap" />
        <span className="pcard__age">{relativeAge(now - askedAt.current)}</span>
      </div>

      <div className="pcard__title">{askTitle(surface, block.ask.toolName)}</div>

      {/* hook-diagnostics: why the CLI asks at all. It may quote the agent, so it scrolls. */}
      {reason !== null && (
        <div className="pcard__why pcard__why--reason">
          <Icon name="info" size={13} />
          <AskText text={reason} onSeen={(seen) => report('reason', seen)} />
        </div>
      )}

      {offersRules && block.ask.pattern !== '' && (
        <div className="pcard__rule">
          Always allow adds this rule {rulePreviewScope(tier)}:
          <ReadBlock text={revealHidden(block.ask.pattern)} className="scz csurf__scroll csurf__scroll--short pcard__pattern" noteClassName="csurf__size" onSeen={(seen) => report('pattern', seen)} />
        </div>
      )}

      {/* PLIC-31 V8-1: what would run stands right over the buttons. Nothing the agent writes comes
          between them, and what it says of its own call comes after. */}
      <CodeSurfaceView surface={surface} open={detail ? open : undefined} onToggle={detail ? () => setOpen((v) => !v) : undefined} onSeen={report} sessionCwd={meta && revealHidden(meta.cwd ?? '')} subagent={subagent} />

      <div ref={decisionRef} className="pcard__decision">
        {subagent && (
          <div className="pcard__why">
            <Icon name="info" size={13} />
            <span>A subagent asks for this, not the main agent. It may work in another folder than the session's.</span>
          </div>
        )}

        {refusedOnly && (
          <div className="pcard__why pcard__why--blocked" role="alert">
            <Icon name="info" size={13} />
            <span>This request is not shown in full, so it cannot be allowed here. Deny it and ask the agent for a smaller step.</span>
          </div>
        )}

        {why !== null && (
          <div className="pcard__why pcard__why--danger">
            <Icon name="info" size={13} />
            <AskText text={why} onSeen={(seen) => report('danger', seen)} />
          </div>
        )}

        {interactive && !alone && (
          <div className="pcard__why">
            <Icon name="info" size={13} />
            <span>Several requests are waiting, so no key answers them: use the buttons of each card.</span>
          </div>
        )}

        <div className="pcard__actions">
          {urlRequest && <Button disabled={!interactive || !armed || unseen} onClick={() => { if (unseen || !accepts()) return; void sessionOpenRequestUrl({ sessionId, blockId: block.blockId }).then((res) => { if (!res.ok) setError(res.error.message); }).catch(() => setError('Could not open the MCP request page')); }}>open request</Button>}
          {actions.map((a, i) => (
            <Button
              key={a.decision}
              variant={actionButtonKind(a.decision)}
              className="pcard__choice"
              shortcut={keys && offered(a) ? String(i + 1) : undefined}
              title={a.allow && missing ? 'Scroll through the whole request first, resting on each part' : a.label}
              disabled={!offered(a)}
              busy={inFlight && pendingDecision === a.decision}
              onClick={() => decide(a.decision)}
              onMouseEnter={interactive ? () => setHovered(a.decision) : undefined}
              onMouseLeave={interactive ? () => setHovered(null) : undefined}
            >
              {actionFace(a.decision)}
            </Button>
          ))}
          {actions.length === 0 && <span className="pcard__hint">No reply choices are available.</span>}
          {/* In the room left on the row, so it moves nothing when it comes or goes (V8-1); on a line of
              its own when there is none. */}
          <span className={'pcard__gap pcard__missing' + (missing && !refusedOnly ? ' pcard__missing--on' : '')} role="status">
            {missing && !refusedOnly && 'Not all on screen long enough yet: scroll through it to allow'}
          </span>
          {/* The tier only scopes the two `always` decisions; hovering a `once`
              one dims it so it is clear the choice does not apply (§8.6). */}
          {offersRules && (
            <div
              role="radiogroup"
              aria-label="Rule scope"
              className={'tab-group pcard__scope' + (tierControlDimmed(hovered) ? ' pcard__scope--inert' : '')}
            >
              {TIERS.map((t) => (
                <button
                  type="button"
                  role="radio"
                  aria-checked={t === tier}
                  key={t}
                  className={tabClassName(t === tier, 'md', 'pcard__tier')}
                  disabled={!interactive}
                  onClick={() => {
                    if (interactive) setTier(t);
                  }}
                >
                  <span className="tab__label">{capitalize(tierLabel(t))}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* FR-21: inline, transient, never an alert. */}
      {error !== null && <div className="pcard__error">{error}</div>}

      {/* The agent's words, said to be its own: they describe the call, they do not vouch for it. */}
      {surface.header.said !== '' && (
        <div className="pcard__why">
          <Icon name="info" size={13} />
          <AskText text={`The agent says: “${surface.header.said}”`} className="pcard__said" onSeen={(seen) => report('said', seen)} />
        </div>
      )}

      {open && <AskDetail block={block} surfaceContext={surface.header.context} />}
    </div>
  );
}

/** A sentence whose length the card does not choose: a few lines of it, the rest scrolls and counts. */
function AskText({ text, className = '', onSeen }: { text: string; className?: string; onSeen: (seen: boolean | null) => void }) {
  return (
    <div className="pcard__text">
      <ReadBlock text={text} className={`scz csurf__scroll csurf__scroll--short ${className}`} noteClassName="csurf__size" onSeen={onSeen} />
    </div>
  );
}

/** Figma 05 "Arguments": the raw tool input (FR-20), plus the cwd when the surface does not already state it. */
function AskDetail({ block, surfaceContext }: { block: PermissionConversationBlock; surfaceContext: string }) {
  const input = revealHidden(block.ask.inputJson);
  const cwd = revealHidden(block.ask.cwd);
  return (
    <>
      {input !== '' && <ReadBlock text={input} className="scz pcard__input" noteClassName="csurf__size" />}
      {cwd !== '' && cwd !== surfaceContext && <div className="pcard__meta">{block.ask.agentId ? "session's cwd" : 'cwd'} {cwd}</div>}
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
          <AskDetail block={block} surfaceContext="" />
        </div>
      )}
      {error !== null && <div className="pcard__error">{error}</div>}
    </div>
  );
}

function capitalize(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}
