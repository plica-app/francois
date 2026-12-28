// A Cohorte ticket or conversation that waits for you, in NEEDS YOU (Figma 96, 516:47688): the
// project's tile with the ask's glyph, the title and how long it has waited, then what it asks.
// Choosing it opens the Cohorte view; nothing is answered from the list. Every Cohorte string is
// rendered as plain text.

import { formatRelativeTime } from '../../../contract/fleet-board';
import { isTalk, itemCursorId, rowStateKind, type CohorteRowItem } from '../../lib/cohorte-rows';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { AttentionNote } from './AttentionNote';
import type { RosterRowContext } from './roster-context';
import { ticketLine, ticketTooltip } from './roster-tickets';
import './roster.css';

export function TicketRosterRow({ ticket, ctx }: { ticket: CohorteRowItem; ctx: RosterRowContext }): JSX.Element {
  const id = itemCursorId(ticket);
  const projectName = ctx.projectNameOf(ticket.projectId);
  const line = ticketLine(ticket);
  const since = isTalk(ticket) ? ticket.since : ticket.waitingSince;
  const names = ['roster-row', `roster-row--${line.tone}`];
  if (id === ctx.openTicketId) names.push('roster-row--selected');
  if (id === ctx.cursorId) names.push('roster-row--cursor');

  return (
    <div className="roster-row-wrap">
      <div
        className={names.join(' ')}
        title={ticketTooltip(ticket, projectName)}
        onClick={() => ctx.onOpenTicket(ticket)}
        onContextMenu={(e) => e.preventDefault()}
      >
        <ProjectTile monogram={projectMonogram(projectName ?? '')} hue={projectHue(ticket.projectId)} state={rowStateKind(ticket)} />
        <div className="roster-row__body">
          <div className="roster-row__head">
            <div className="roster-row__title">
              <span className="roster-row__name roster-row__name--strong truncate">{ticket.title}</span>
            </div>
            {since !== undefined && <span className="roster-row__age">{formatRelativeTime(since, ctx.now)}</span>}
          </div>
          <AttentionNote text={line.text} kind={line.tone === 'danger' ? 'danger' : 'question'} />
        </div>
      </div>
    </div>
  );
}
