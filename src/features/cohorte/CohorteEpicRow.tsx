// One epic in the list: the ticket row's shape, without a figure. Choosing it shows its page
// beside the list. The title shows its code and bold text.

import type { CohorteEpicRow as Epic } from '../../../contract/cohorte-tickets';
import { chooseEpic } from '../../lib/cohorteEpicStore';
import { cohorteName } from '../../lib/cohorte-rows';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { StateIcon } from '../../ui/StateIcon';
import { epicRowKind, epicRowWords } from './cohorte-epic';
import { CohorteParts } from './CohorteText';
import './cohorte.css';

export default function CohorteEpicRow({ row, projectName, chosen }: { row: Epic; projectName: string | null; chosen: boolean }) {
  const words = epicRowWords(row);
  return (
    <li>
      <button type="button" className="cohorte-row" aria-current={chosen ? 'true' : undefined} onClick={() => chooseEpic(row)}>
        {projectName !== null && (
          <span className="cohorte-row__tile" role="img" aria-label={projectName} title={projectName}>
            <ProjectTile monogram={projectMonogram(projectName)} hue={projectHue(row.projectId)} />
          </span>
        )}
        <StateIcon kind={epicRowKind(row)} size={16} className="cohorte-row__state" />
        <span className="cohorte-row__body">
          <span className="cohorte-row__title truncate" title={row.title}>
            <CohorteParts text={row.title} parts={row.titleParts} />
          </span>
          <span className="cohorte-row__meta">
            <span className="cohorte-row__id truncate" title={row.id}>
              {cohorteName(row)}
            </span>
            <span className="cohorte-row__sep" aria-hidden>
              ·
            </span>
            <span className={`cohorte-row__ask cohorte-row__ask--${row.lane === 'running' ? 'running' : 'neutral'}`}>{words}</span>
          </span>
        </span>
      </button>
    </li>
  );
}
