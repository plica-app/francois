// The Backlog under its epics (FR-6 to FR-8, FR-11): which line goes where, and what each one says.
// The order is the core's; this only groups it.

import type { CohorteEpicRow, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import type { ProjectId } from '../../../contract/common';
import { cohorteName, cohorteNamer, inTracker, isTalk, type CohorteRowItem } from '../../lib/cohorte-rows';

export interface BacklogTicket {
  row: CohorteTicketRow;
  name: string;
  /** It waits for another ticket. */
  muted: boolean;
  /** *Waits for AGD-44*, for the tooltip. */
  waits: string | null;
  /** Words of its own, short on the line and whole in their tooltip. */
  words: { text: string; title: string } | null;
}

export interface BacklogEpic {
  row: CohorteEpicRow;
  tickets: BacklogTicket[];
}

export interface BacklogTree {
  /** The epics and rows of the projects that are not grouped, and the conversations: as before. */
  plainEpics: CohorteEpicRow[];
  plainRows: CohorteRowItem[];
  epics: BacklogEpic[];
  /** The grouped tickets under no epic line. */
  rest: BacklogTicket[];
  /** *Without an epic* is drawn above `rest`: only when an epic line is in view. */
  restHeading: boolean;
}

export const epicFoldKey = ({ projectId, id }: { projectId: ProjectId; id: string }): string => `${projectId}/${id}`;

/** *Without an epic* is one line per scope: a project, or all of them. */
export const restFoldKey = (scope: ProjectId | null): string => `rest:${scope ?? '*'}`;

function words(row: CohorteTicketRow): BacklogTicket['words'] {
  if (row.state === 'discussion') return { text: 'discussion', title: 'discussion' };
  return inTracker(row) ? { text: 'in tracker', title: 'In progress in the tracker' } : null;
}

/** `null`: nothing of a grouped project is in the lane, which is then drawn as before. */
export function backlogTree(
  epics: CohorteEpicRow[],
  rows: CohorteRowItem[],
  grouped: ReadonlySet<ProjectId>,
  tickets: CohorteTicketRow[],
): BacklogTree | null {
  if (![...epics, ...rows].some((r) => grouped.has(r.projectId))) return null;

  const namers = new Map<ProjectId, (id: string) => string>();
  const namer = (projectId: ProjectId) => {
    const found = namers.get(projectId) ?? cohorteNamer(tickets.filter((t) => t.projectId === projectId));
    namers.set(projectId, found);
    return found;
  };
  const line = (row: CohorteTicketRow): BacklogTicket => {
    const waits = row.waitsFor?.length ? `Waits for ${row.waitsFor.map(namer(row.projectId)).join(', ')}` : null;
    return { row, name: cohorteName(row), muted: waits !== null, waits, words: words(row) };
  };

  const nodes = new Map<string, BacklogEpic>();
  const tree: BacklogTree = { plainEpics: [], plainRows: [], epics: [], rest: [], restHeading: false };
  for (const row of epics) {
    if (!grouped.has(row.projectId)) tree.plainEpics.push(row);
    else {
      const node = { row, tickets: [] };
      nodes.set(epicFoldKey(row), node);
      tree.epics.push(node);
    }
  }
  for (const row of rows) {
    if (isTalk(row) || !grouped.has(row.projectId)) tree.plainRows.push(row);
    else {
      const node = row.epic === undefined ? undefined : nodes.get(epicFoldKey({ projectId: row.projectId, id: row.epic }));
      (node ? node.tickets : tree.rest).push(line(row));
    }
  }
  tree.restHeading = tree.epics.length > 0 && tree.rest.length > 0;
  return tree;
}
