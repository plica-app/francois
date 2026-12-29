// Which panel the Cohorte view shows, from the choices of both stores, the groups in view and the
// new ticket form, which covers the choice without dropping it.

import type { CohorteEpicRequest, CohorteTicketRequest } from '../../../contract/cohorte-tickets';
import { isTalk, isTalkOf, isTicket, type CohorteTalkRow } from '../../lib/cohorte-rows';
import type { CohorteList } from './cohorte-list';

export interface CohortePanelInput {
  groups: CohorteList['groups'];
  chosen: CohorteTicketRequest | null;
  talk: { projectId: string; runId: string } | null;
  epic: CohorteEpicRequest | null;
  /** The new ticket form is drawn. */
  composing: boolean;
  atList: boolean;
  epicAtList: boolean;
}

export interface CohortePanel {
  panel: 'form' | 'talk' | 'ticket' | 'epic' | 'none';
  /** The row of the `talk` panel. */
  talk: CohorteTalkRow | null;
  /** On a narrow screen the panel takes the list's place. */
  paged: boolean;
  /** The list holds the focus. */
  listFocus: boolean;
}

/** Each store's `atList` is read only for what that store shows. */
export function cohortePanel(input: CohortePanelInput): CohortePanel {
  const { groups, chosen, talk, epic, composing, atList, epicAtList } = input;
  const shown = (panel: CohortePanel['panel'], left: boolean, row: CohorteTalkRow | null = null): CohortePanel => ({
    panel,
    talk: row,
    paged: !left,
    listFocus: left,
  });
  // The list never takes the focus from the form.
  if (composing) return { panel: 'form', talk: null, paged: !atList, listFocus: false };
  // A choice that left the list in view shows the prompt, and comes back with its row (FR-10). A
  // conversation without a row (filed, its tickets elsewhere) is no longer on screen.
  const rows = groups.flatMap((g) => g.rows);
  const found = talk ? rows.find((r) => isTalkOf(r, talk)) : undefined;
  if (found && isTalk(found)) return shown('talk', atList, found);
  if (chosen && rows.some((r) => isTicket(r, chosen))) return shown('ticket', atList);
  if (epic && groups.some((g) => g.epics.some((e) => isTicket(e, epic)))) return shown('epic', epicAtList);
  return { panel: 'none', talk: null, paged: false, listFocus: atList };
}
