// One ticket (Figma "Ticket row", frames 85 / 88) or conversation with the product owner (94):
// state glyph, title, then its name and what it asks, and how long it has waited. Choosing it shows
// it beside the list. A title and a reason show their code and bold text, never a link.

import { formatRelativeTime } from '../../../contract/fleet-board';
import { isTalk, rowName, rowStateKind, rowTone, type CohorteRowItem } from '../../lib/cohorte-rows';
import { chooseTalk, chooseTicket } from '../../lib/cohorteStore';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { StateIcon } from '../../ui/StateIcon';
import { askLabel, askTooltip, rowDetail, rowFigure } from './cohorte-list';
import { talkTitleWords } from './cohorte-talk';
import { CohorteParts } from './CohorteText';
import './cohorte.css';

export interface CohorteRowProps {
  row: CohorteRowItem;
  projectName: string | null;
  now: number;
  chosen: boolean;
}

function figureOf(row: CohorteRowItem, now: number): string | null {
  if (!isTalk(row)) return rowFigure(row, now);
  return row.since === undefined ? null : formatRelativeTime(row.since, now);
}

export default function CohorteRow({ row, projectName, now, chosen }: CohorteRowProps) {
  const figure = figureOf(row, now);
  const ask = isTalk(row) ? talkTitleWords(row) : askLabel(row);
  const detail = isTalk(row) ? null : rowDetail(row);
  return (
    <li>
      <button
        type="button"
        className="cohorte-row"
        aria-current={chosen ? 'true' : undefined}
        onClick={() => (isTalk(row) ? chooseTalk(row) : chooseTicket(row))}
      >
        {projectName !== null && (
          <span className="cohorte-row__tile" role="img" aria-label={projectName} title={projectName}>
            <ProjectTile monogram={projectMonogram(projectName)} hue={projectHue(row.projectId)} />
          </span>
        )}
        <StateIcon kind={rowStateKind(row)} size={16} className="cohorte-row__state" />
        <span className="cohorte-row__body">
          <span className="cohorte-row__title truncate" title={row.title}>
            <CohorteParts text={row.title} parts={row.titleParts} />
          </span>
          <span className={isTalk(row) ? 'cohorte-row__meta cohorte-row__meta--wrap' : 'cohorte-row__meta'}>
            <span className="cohorte-row__id truncate" title={isTalk(row) ? undefined : row.id}>
              {rowName(row)}
            </span>
            {ask !== null && (
              <>
                <span className="cohorte-row__sep" aria-hidden>
                  ·
                </span>
                <span className={`cohorte-row__ask cohorte-row__ask--${rowTone(row)}`} title={isTalk(row) ? undefined : askTooltip(row)}>
                  {ask}
                </span>
              </>
            )}
            {detail !== null && (
              <span className={`cohorte-row__detail cohorte-row__ask--${rowTone(row)} truncate`} title={detail}>
                · <CohorteParts text={detail} parts={isTalk(row) ? undefined : row.detailParts} />
              </span>
            )}
          </span>
        </span>
        {figure !== null && <span className="cohorte-row__figure">{figure}</span>}
      </button>
    </li>
  );
}
