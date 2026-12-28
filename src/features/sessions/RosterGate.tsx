// The roster's scroll container and its four "there is nothing to paint" states.
// Extracted from SessionListBody at design 12b: the pane now has TWO bodies
// (grouped by state, grouped by repo) and exactly one set of hydration/empty
// states, which belong to neither of them.

import type { ReactNode } from 'react';
import type { ProjectMeta } from '../../../contract/projects';
import { EmptyPane } from '../../ui/EmptyPane';
import { filteredEmptyLabel } from '../projects/projects';
import { rosterGateState, type RosterGateFacts } from './roster-gate';
import './sidebar.css';

export interface RosterGateProps extends RosterGateFacts {
  onRetry: () => void;
  activeProject: ProjectMeta | null;
  children: ReactNode;
}

export function RosterGate({ onRetry, activeProject, children, ...facts }: RosterGateProps): JSX.Element {
  const state = rosterGateState(facts);
  return (
    <div className="scz sidebar-list">
      {state === 'error' ? (
        <div className="sidebar-error">
          failed to load sessions
          <div onClick={onRetry} className="sidebar-error__retry">
            retry
          </div>
        </div>
      ) : state === 'loading' ? null : state === 'noSessions' ? (
        <EmptyPane className="sidebar-empty">no sessions yet · press n</EmptyPane>
      ) : state === 'projectEmpty' ? (
        // projects FR-29: a project is active and owns no session — distinct
        // from the global "no sessions yet" state.
        //
        // Keyed on the ID, not on the resolved object: `projects` is empty until
        // the switcher's project_list lands (and stays empty forever if it
        // fails), so keying on `activeProject` showed the '/'-filter message
        // "no matches · esc to clear" on first paint with no filter typed.
        // filteredEmptyLabel degrades to a generic line for a null project.
        <EmptyPane className="sidebar-empty">
          {filteredEmptyLabel(activeProject)}
          <div className="sidebar-empty__hint">press n to start one</div>
        </EmptyPane>
      ) : state === 'noMatches' ? (
        <EmptyPane className="sidebar-empty">no matches · esc to clear</EmptyPane>
      ) : (
        children
      )}
    </div>
  );
}
