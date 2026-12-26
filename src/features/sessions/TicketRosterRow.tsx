// A Cohorte ticket that waits for you, in NEEDS YOU (Figma 96, 516:47688): the project's tile with
// the ask's glyph, the title and how long it has waited, then what it asks. Choosing it opens the
// Cohorte view; nothing is answered from the list. Every Cohorte string is rendered as plain text.

import type { CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { formatRelativeTime } from '../../../contract/fleet-board';
import { rowStateKind, ticketCursorId } from '../../lib/cohorte-rows';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { AttentionNote } from './AttentionNote';
import type { RosterRowContext } from './roster-context';
import { ticketLine, ticketTooltip } from './roster-tickets';
import './roster.css';

export function TicketRosterRow({ ticket, ctx }: { ticket: CohorteTicketRow; ctx: RosterRowContext }): JSX.Element {
  const id = ticketCursorId(ticket);
  const projectName = ctx.projectNameOf(ticket.projectId);
  const line = ticketLine(ticket);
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
            {ticket.waitingSince !== undefined && (
              <span className="roster-row__age">{formatRelativeTime(ticket.waitingSince, ctx.now)}</span>
            )}
          </div>
          <AttentionNote text={line.text} kind={line.tone === 'danger' ? 'danger' : 'question'} />
        </div>
      </div>
    </div>
  );
}
