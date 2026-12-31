// The grouped lines of the Backlog (frames 112, 113): an epic with its tickets under it, one line
// each, then *Without an epic*. An epic's line holds two buttons: the caret folds, the rest opens its
// page. Titles show their code and bold text.

import type { CohorteEpicRequest, CohorteTicketRequest } from '../../../contract/cohorte-tickets';
import { chooseEpic, toggleFold } from '../../lib/cohorteEpicStore';
import { chooseTicket } from '../../lib/cohorteStore';
import { cohorteName, isTicket, rowStateKind } from '../../lib/cohorte-rows';
import { projectHue, projectMonogram } from '../../lib/project-tile';
import { ProjectTile } from '../../ui/ProjectTile';
import { StateIcon } from '../../ui/StateIcon';
import { epicFoldKey, restFoldKey, type BacklogEpic, type BacklogTicket, type BacklogTree } from './cohorte-backlog';
import { epicLineTooltip } from './cohorte-epic';
import { CohorteParts } from './CohorteText';
import './cohorte-backlog.css';

export interface CohorteBacklogProps {
  tree: BacklogTree;
  folded: Record<string, true>;
  /** The project in view; `null`: all of them. */
  scope: string | null;
  chosenEpic: CohorteEpicRequest | null;
  chosenTicket: CohorteTicketRequest | null;
  /** `null`: one project in view, no tile. */
  projectName: ((id: string) => string) | null;
}

function Tile({ projectId, name }: { projectId: string; name: string }) {
  return (
    <span className="cohorte-tree__tile" role="img" aria-label={name} title={name}>
      <ProjectTile monogram={projectMonogram(name)} hue={projectHue(projectId)} />
    </span>
  );
}

const caret = (open: boolean) => (
  <span className="cohorte-tree__caret" aria-hidden>
    {open ? '▾' : '▸'}
  </span>
);

function TicketLine({ line, tile, chosen }: { line: BacklogTicket; tile: string | null; chosen: boolean }) {
  const { row, name, muted, waits, words } = line;
  return (
    <li>
      <button
        type="button"
        className={muted ? 'cohorte-tree__ticket cohorte-tree__ticket--muted' : 'cohorte-tree__ticket'}
        aria-current={chosen ? 'true' : undefined}
        title={[row.title, waits].filter(Boolean).join('\n')}
        onClick={() => chooseTicket(row)}
      >
        {tile !== null && <Tile projectId={row.projectId} name={tile} />}
        <StateIcon kind={rowStateKind(row)} size={16} className="cohorte-tree__state" />
        <span className="cohorte-tree__title truncate">
          <CohorteParts text={row.title} parts={row.titleParts} />
        </span>
        {words !== null && (
          <span className="cohorte-tree__words" title={words.title}>
            {words.text}
          </span>
        )}
        <span className="cohorte-tree__name truncate" title={row.id}>
          {name}
        </span>
      </button>
    </li>
  );
}

function EpicNode({ node, open, chosen, tile, chosenTicket }: { node: BacklogEpic; open: boolean; chosen: boolean; tile: string | null; chosenTicket: CohorteTicketRequest | null }) {
  const { row, tickets } = node;
  return (
    <li>
      <div className={chosen ? 'cohorte-tree__epic cohorte-tree__epic--chosen' : 'cohorte-tree__epic'}>
        <button type="button" className="cohorte-tree__fold" aria-expanded={open} aria-label={`Tickets of ${row.title}`} onClick={() => toggleFold(epicFoldKey(row))}>
          {caret(open)}
        </button>
        <button type="button" className="cohorte-tree__open" aria-current={chosen ? 'true' : undefined} title={epicLineTooltip(row)} onClick={() => chooseEpic(row)}>
          {tile !== null && <Tile projectId={row.projectId} name={tile} />}
          <span className="cohorte-tree__title truncate">
            <CohorteParts text={row.title} parts={row.titleParts} />
          </span>
          <span className="cohorte-tree__name truncate" title={row.id}>
            {cohorteName(row)}
          </span>
          {row.progress && (
            <span className="cohorte-tree__progress">
              {row.progress.done}/{row.progress.total}
            </span>
          )}
        </button>
      </div>
      {open && tickets.length > 0 && (
        <ul className="cohorte-tree__list">
          {tickets.map((line) => (
            <TicketLine key={line.row.id} line={line} tile={null} chosen={chosenTicket !== null && isTicket(line.row, chosenTicket)} />
          ))}
        </ul>
      )}
    </li>
  );
}

export default function CohorteBacklog({ tree, folded, scope, chosenEpic, chosenTicket, projectName }: CohorteBacklogProps) {
  const restOpen = !tree.restHeading || !folded[restFoldKey(scope)];
  return (
    <>
      {tree.epics.map((node) => (
        <EpicNode
          key={epicFoldKey(node.row)}
          node={node}
          open={!folded[epicFoldKey(node.row)]}
          chosen={chosenEpic !== null && isTicket(node.row, chosenEpic)}
          tile={projectName?.(node.row.projectId) ?? null}
          chosenTicket={chosenTicket}
        />
      ))}
      {tree.restHeading && (
        <li>
          <button type="button" className="cohorte-tree__rest" aria-expanded={restOpen} onClick={() => toggleFold(restFoldKey(scope))}>
            {caret(restOpen)}
            <span className="cohorte-tree__title truncate">Without an epic</span>
            <span className="cohorte-tree__progress">{tree.rest.length}</span>
          </button>
        </li>
      )}
      {restOpen &&
        tree.rest.map((line) => (
          <TicketLine
            key={`${line.row.projectId}/${line.row.id}`}
            line={line}
            tile={projectName?.(line.row.projectId) ?? null}
            chosen={chosenTicket !== null && isTicket(line.row, chosenTicket)}
          />
        ))}
    </>
  );
}
