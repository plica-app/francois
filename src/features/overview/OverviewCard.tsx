// One session card of the OVERVIEW grid — redesign "Graphite & Signal", Figma
// "15 · Overview" (138:6405), "Card / *": the state line (glyph + label + age
// or live elapsed), the name, `project · branch`, a recessed mono "last output"
// block, and a footer of `+41 −12 · 3 files` with the card's one action.
//
// The whole card opens the session. The footer action does the specific thing:
// an approval is reviewed in the approval zone or denied in place,
// Review opens the Changes tab, everything else just opens — a `plan` card (an
// orchestrator whose spawn plan waits on you) included: the plan is reviewed in
// the session, never approved from here.

import type { MouseEvent } from 'react';
import type { SessionMeta } from '../../../contract/common';
import { formatElapsed } from '../../../contract/conversation-view';
import { formatRelativeTime, type SessionDerived } from '../../../contract/fleet-board';
import { askLine } from '../../lib/ask-line';
import { useAskZone } from '../../lib/askZoneStore';
import { useOrchestratorStore } from '../../lib/orchestratorStore';
import { useInlineDeny } from '../../lib/hooks/useInlineDeny';
import { othersWaiting, othersWaitingText, type RosterAsk } from '../../lib/rosterStore';
import { useStore } from '../../lib/store';
import { ProviderMark } from '../../ui/ProviderMark';
import { sessionProvider } from '../../ui/provider-mark';
import { StateIcon } from '../../ui/StateIcon';
import {
  askOutput,
  CARD_ACTION,
  CARD_GLYPH,
  CARD_LABEL,
  cardDiffStat,
  cardNote,
  cardOutput,
  cardWhere,
  planCardOutput,
  type CardKind,
} from './overview-cards';

export interface OverviewCardProps {
  session: SessionMeta;
  kind: CardKind;
  derived: SessionDerived | undefined;
  projectName: string | null;
  now: number;
  /** Open the session; `diff` lands on its Changes tab. */
  onOpen: (tab?: 'diff') => void;
}

export function OverviewCard({ session, kind, derived, projectName, now, onOpen }: OverviewCardProps) {
  const attention = kind === 'approval' || kind === 'plan' || kind === 'question';
  const since = useStore((s) => s.runningSince.get(session.id));
  const activity = useStore((s) => s.sessionActivity.get(session.id));
  const parked = useStore((s) => (kind === 'approval' ? s.pendingAsks.get(session.id)?.[0] : undefined));
  const others = useStore((s) => (attention ? othersWaitingText(othersWaiting(s, session.id)) : null));
  const provider = useStore((s) => sessionProvider(session, s.accounts));
  const planSize = useOrchestratorStore((s) => (kind === 'plan' ? s.fleets[session.id]?.pending?.steps.length : undefined));

  const age = kind === 'running' ? formatElapsed(now - (since ?? session.lastActivityAt)) : formatRelativeTime(session.lastActivityAt, now);
  const output = parked ? parkedOutput(parked) : planSize !== undefined ? planCardOutput(planSize) : cardOutput(kind, session, activity);
  const stat = cardDiffStat(derived);

  return (
    <div
      role="button"
      tabIndex={0}
      className={`ov-card ov-card--${kind}${attention ? ' ov-card--attention' : ''}`}
      title={session.cwd}
      onClick={() => onOpen()}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && e.target === e.currentTarget) onOpen();
      }}
    >
      <div className="ov-card__state">
        <StateIcon kind={CARD_GLYPH[kind]} size={14} />
        <span className="ov-card__label truncate">{CARD_LABEL[kind]}</span>
        <span className="ov-card__age">{age}</span>
      </div>

      <div className="ov-card__name-block">
        {/* FRAN-57: the provider mark before the name, on every card. */}
        <span className="ov-card__title">
          <ProviderMark provider={provider} size={16} />
          <span className="ov-card__name truncate">{session.name}</span>
        </span>
        <span className="ov-card__where truncate">{cardWhere(projectName, session)}</span>
      </div>

      {output && (
        <div className="ov-card__output" title={output}>
          <span className="truncate">{output}</span>
        </div>
      )}
      {others && <div className="ov-card__others">{others}</div>}

      <div className="ov-card__footer">
        {stat && (
          <span className="ov-card__stat">
            <span className="ov-card__add">+{stat.added}</span>
            <span className="ov-card__del"> −{stat.deleted}</span>
          </span>
        )}
        <span className="ov-card__note truncate">{cardNote(kind, derived, session.model.label)}</span>
        {kind === 'approval' && parked ? (
          <AskActions key={parked.blockId} session={session} parked={parked} />
        ) : (
          <button
            type="button"
            className="ov-card__action"
            onClick={(e: MouseEvent) => {
              e.stopPropagation();
              onOpen(kind === 'review' ? 'diff' : undefined);
            }}
          >
            {kind === 'approval' ? 'Open' : CARD_ACTION[kind]}
          </button>
        )}
      </div>
    </div>
  );
}

function parkedOutput(parked: RosterAsk): string {
  const line = askLine(parked.ask);
  return askOutput(parked.ask.toolName, line.lead, line.code);
}

/** *Review* opens the approval zone on the request, the one place that allows it (PLIC-31); Deny is here. */
function AskActions({ session, parked }: { session: SessionMeta; parked: RosterAsk }) {
  const { denials, open, failed, deny } = useInlineDeny(session, parked);
  return (
    <span className="ov-card__actions" onClick={(e) => e.stopPropagation()} title={failed ?? undefined}>
      {failed && <span className="ov-card__failed">failed</span>}
      <button type="button" className="ov-card__action" onClick={() => useAskZone.getState().openAsk(session.id, parked.blockId)}>
        Review
      </button>
      {denials.map((action) => (
        <span key={action.decision} className="ov-card__actions-item">
          <span className="ov-card__sep">·</span>
          <button type="button" className="ov-card__action" title={action.label} disabled={!open} onClick={() => deny(action)}>
            {action.short}
          </button>
        </span>
      ))}
    </span>
  );
}
