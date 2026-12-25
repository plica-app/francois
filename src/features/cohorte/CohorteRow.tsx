// One ticket (Figma "Ticket row", frames 85 / 88): state glyph, title, then its name and what it
// asks, and how long it has waited. Read-only, so not clickable and without a hover fill. Every
// Cohorte string is rendered as plain text.

import type { CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { StateIcon } from '../../ui/StateIcon';
import { askLabel, askTooltip, rowDetail, rowFigure, rowName, rowStateKind, rowTone } from './cohorte-list';
import './cohorte.css';

export default function CohorteRow({ row, projectName, now }: { row: CohorteTicketRow; projectName: string | null; now: number }) {
  const figure = rowFigure(row, now);
  const ask = askLabel(row);
  const detail = rowDetail(row);
  return (
    <li className="cohorte-row">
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
    </li>
  );
}
