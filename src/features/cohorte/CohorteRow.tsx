// One ticket (Figma "Ticket row", frames 85 / 88): state glyph, title, then its name and what it
// asks, and how long it has waited. Choosing it shows the ticket beside the list. Every Cohorte
// string is rendered as plain text.

import type { CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { chooseTicket } from '../../lib/cohorteStore';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { StateIcon } from '../../ui/StateIcon';
import { rowName, rowStateKind, rowTone } from '../../lib/cohorte-rows';
import { askLabel, askTooltip, rowDetail, rowFigure } from './cohorte-list';
import './cohorte.css';

export interface CohorteRowProps {
  row: CohorteTicketRow;
  projectName: string | null;
  now: number;
  chosen: boolean;
}

export default function CohorteRow({ row, projectName, now, chosen }: CohorteRowProps) {
  const figure = rowFigure(row, now);
  const ask = askLabel(row);
  const detail = rowDetail(row);
  return (
    <li>
      <button type="button" className="cohorte-row" aria-current={chosen ? 'true' : undefined} onClick={() => chooseTicket(row)}>
        {projectName !== null && (
          <span className="cohorte-row__tile" role="img" aria-label={projectName} title={projectName}>
            <ProjectTile monogram={projectMonogram(projectName)} hue={projectHue(row.projectId)} />
          </span>
        )}
        <StateIcon kind={rowStateKind(row)} size={16} className="cohorte-row__state" />
        <span className="cohorte-row__body">
          <span className="cohorte-row__title truncate" title={row.title}>
            {row.title}
          </span>
          <span className="cohorte-row__meta">
            <span className="cohorte-row__id truncate" title={row.id}>
              {rowName(row)}
            </span>
            {ask !== null && (
              <>
                <span className="cohorte-row__sep" aria-hidden>
                  ·
                </span>
                <span className={`cohorte-row__ask cohorte-row__ask--${rowTone(row)}`} title={askTooltip(row)}>
                  {ask}
                </span>
              </>
            )}
            {detail !== null && (
              <span className={`cohorte-row__detail cohorte-row__ask--${rowTone(row)} truncate`} title={detail}>
                · {detail}
              </span>
            )}
          </span>
        </span>
        {figure !== null && <span className="cohorte-row__figure">{figure}</span>}
      </button>
    </li>
  );
}
