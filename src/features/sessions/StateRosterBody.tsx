// The roster's body — state bands in a fixed order (NEEDS YOU · RUNNING · IDLE · ARCHIVED), group
// tiers inside a band, then the rows. FRAN-63, Figma S2/S3 (417:42893, 417:44026): what waits on you
// is a tinted card, what runs moves, what is settled is one line and folds past five.
//
// This file only walks the model — bands from state-groups.ts, trees from orchestrator-placement.ts,
// folds from idle-fold.ts. `RowList` paints a list in the order `listCursorRows` walks it, and the
// cursor is matched by row ID, so the painter keeps no index of its own to drift.

import type { SessionMeta } from '../../../contract/common';
import { ticketCursorId } from '../../lib/cohorte-rows';
import { ProjectTile } from '../../ui/ProjectTile';
import type { RosterGroupTier } from './group-tier';
import { foldRange, type RosterFold } from './idle-fold';
import type { RosterRowContext } from './roster-context';
import { RosterRow } from './RosterRow';
import { type RosterList, type RosterStateNode, type SessionState } from './state-groups';
import { TicketRosterRow } from './TicketRosterRow';
import './roster.css';

export interface StateRosterBodyProps {
  nodes: readonly RosterStateNode[];
  collapsed: ReadonlySet<string>;
  onToggle: (key: string) => void;
  /** roster-group-tier FR-9/FR-10: independent of `collapsed`, its own slot space. */
  collapsedTiers: ReadonlySet<string>;
  onToggleTier: (key: string) => void;
  onToggleFold: (id: string) => void;
  ctx: RosterRowContext;
}

export function StateRosterBody({ nodes, collapsed, onToggle, collapsedTiers, onToggleTier, onToggleFold, ctx }: StateRosterBodyProps): JSX.Element {
  return (
    <>
      {nodes.map((node) => {
        const isCollapsed = collapsed.has(node.key);
        return (
          <div key={node.key} className="roster-state" data-band={node.state}>
            <StateHeading node={node} count={node.count} collapsed={isCollapsed} onToggle={() => onToggle(node.key)} />
            {!isCollapsed &&
              (node.tiers ? (
                node.tiers.map((tier) => {
                  const tierCollapsed = collapsedTiers.has(tier.key);
                  return (
                    <div key={tier.key} className="roster-group">
                      <GroupHeading tier={tier} count={tier.sessions.length + (tier.tickets?.length ?? 0) + (tier.fold?.hidden.length ?? 0)} collapsed={tierCollapsed} onToggle={() => onToggleTier(tier.key)} />
                      {!tierCollapsed && <RowList list={tier} state={node.state} onToggleFold={onToggleFold} ctx={ctx} />}
                    </div>
                  );
                })
              ) : (
                <RowList list={node} state={node.state} onToggleFold={onToggleFold} ctx={ctx} />
              ))}
          </div>
        );
      })}
    </>
  );
}

/** Rows, then the fold, then what it opened — `listCursorRows`'s order. */
function RowList({ list, state, onToggleFold, ctx }: { list: RosterList; state: SessionState; onToggleFold: (id: string) => void; ctx: RosterRowContext }) {
  const row = (session: SessionMeta) => <RosterRow key={session.id} session={session} state={state} ctx={ctx} />;
  return (
    <>
      {list.sessions.map(row)}
      {list.tickets?.map((t) => <TicketRosterRow key={ticketCursorId(t)} ticket={t} ctx={ctx} />)}
      {list.fold && <FoldRow fold={list.fold} ctx={ctx} onToggle={onToggleFold} />}
      {list.fold?.open && list.fold.hidden.map(row)}
    </>
  );
}

/** FRAN-69: `9 older · 3d – 3w` behind a small stack of the tiles it hides. Opens in place. */
function FoldRow({ fold, ctx, onToggle }: { fold: RosterFold; ctx: RosterRowContext; onToggle: (id: string) => void }) {
  return (
    <div className="roster-row-wrap">
      <div
        className={ctx.cursorId === fold.id ? 'roster-fold roster-fold--cursor' : 'roster-fold'}
        role="button"
        aria-expanded={fold.open}
        title={fold.open ? 'Fold the older sessions' : 'Show the older sessions'}
        onClick={() => onToggle(fold.id)}
      >
        <span className="roster-fold__stack" aria-hidden>
          {fold.hidden.slice(0, 3).map((s) => (
            <ProjectTile key={s.id} {...ctx.tileOf(s)} monogram="" />
          ))}
        </span>
        <span className="roster-fold__label truncate">{fold.hidden.length} older</span>
        <span className="roster-fold__range">{foldRange(fold.hidden, ctx.now)}</span>
      </div>
    </div>
  );
}

/** roster-group-tier FR-15/FR-16/FR-19: a thin, neutral row — caret, group
 *  name, count. The state heading above it already owns the colour. */
function GroupHeading({ tier, count, collapsed, onToggle }: { tier: RosterGroupTier; count: number; collapsed: boolean; onToggle: () => void }) {
  return (
    <div className="roster-group__head" role="button" aria-expanded={!collapsed} onClick={onToggle}>
      <span className="roster-state__caret">{collapsed ? '▸' : '▾'}</span>
      <span className="roster-group__label">{tier.label}</span>
      <span className="roster-state__count">{count}</span>
    </div>
  );
}

/** The group label (Graphite/Label). NEEDS YOU is violet and RUNNING cyan; the settled bands stay
 *  faint. Collapsed, it grows a caret so the fold is visible. */
function StateHeading({ node, count, collapsed, onToggle }: { node: RosterStateNode; count: number; collapsed: boolean; onToggle: () => void }) {
  return (
    <div
      className={`roster-state__head roster-state__head--${node.state}`}
      role="button"
      aria-expanded={!collapsed}
      title={collapsed ? 'expand' : 'collapse'}
      onClick={onToggle}
    >
      {collapsed && <span className="roster-state__caret">▸</span>}
      <span className="roster-state__label">{node.label}</span>
      <span className="roster-state__count">{count}</span>
    </div>
  );
}
