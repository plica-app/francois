// The Cohorte screen: the tickets in scope, lane by lane, ordered by what they ask.

import { useEffect, useRef, useState } from 'react';
import { useCohorteStore } from '../../lib/cohorteStore';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useStore } from '../../lib/store';
import { EmptyPane } from '../../ui/EmptyPane';
import { LoaderPane } from '../../ui/Loaders';
import { cohorteList, DEFAULT_FOLDED, headerScope, isTicket, LANE_LABELS, toggleLane, waitingLabel } from './cohorte-list';
import CohorteDetail from './CohorteDetail';
import CohorteRow from './CohorteRow';
import './cohorte.css';

export default function CohorteView({ home }: { home: string }) {
  const snapshot = useCohorteStore((s) => s.snapshot);
  const error = useCohorteStore((s) => s.error);
  const activeProjectId = useStore((s) => s.activeProjectId);
  const projects = useStore((s) => s.projects);
  const [folded, setFolded] = useState(DEFAULT_FOLDED);
  const now = useElapsedClock(true, 30_000);

  const { status, groups, unavailable, waiting, running } = cohorteList(snapshot, activeProjectId);
  const projectName = (id: string) => projects.find((p) => p.id === id)?.name ?? id;
  const activeRoot = activeProjectId === null ? null : (projects.find((p) => p.id === activeProjectId)?.root ?? null);
  const scope = headerScope(activeRoot, snapshot?.projects.length ?? 0, home);
  const chosen = useCohorteStore((s) => s.chosen);
  const atList = useCohorteStore((s) => s.atList);
  // FR-10: a choice that left the list in view shows the prompt, and comes back with its row.
  const shown = chosen !== null && groups.some((g) => g.rows.some((r) => isTicket(r, chosen)));
  const list = useRef<HTMLDivElement>(null);

  // After *Back*, the focus returns to the row.
  useEffect(() => {
    if (atList) list.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
  }, [atList]);

  return (
    <div className="cohorte">
      <header className="cohorte__head">
        <h1 className="cohorte__heading">Cohorte</h1>
        {snapshot !== null && (
          <span className="cohorte__scope truncate" title={activeRoot ?? undefined}>
            {scope}
          </span>
        )}
        <span className="cohorte__spacer" />
        {waiting > 0 && <span className="cohorte__waiting">{waitingLabel(waiting)}</span>}
        {waiting > 0 && running > 0 && (
          <span className="cohorte__sep" aria-hidden>
            ·
          </span>
        )}
        {running > 0 && <span className="cohorte__running">{running} running</span>}
      </header>
      <div className={shown && !atList ? 'cohorte__body cohorte__body--ticket' : 'cohorte__body'}>
        <div ref={list} className="cohorte__scroll" tabIndex={0} role="region" aria-label="Cohorte tickets">
          {unavailable.map((id) => (
            <p key={id} className="cohorte__unavailable">
              Could not read Cohorte for {projectName(id)}
            </p>
          ))}
          {status === 'loading' && (error !== null ? <p className="cohorte__unavailable">{error}</p> : <LoaderPane label="Reading Cohorte" />)}
          {status === 'empty' && <EmptyPane>No Cohorte tickets</EmptyPane>}
          {groups.map(({ lane, rows }) => {
            const open = !folded.has(lane);
            return (
              <section key={lane} className="cohorte-lane">
                <h2 className="cohorte-lane__heading">
                  <button type="button" className="cohorte-lane__toggle" aria-expanded={open} onClick={() => setFolded(toggleLane(folded, lane))}>
                    <span className="cohorte-lane__caret" aria-hidden>
                      {open ? '▾' : '▸'}
                    </span>
                    {LANE_LABELS[lane]}
                    <span className="cohorte-lane__count">{rows.length}</span>
                  </button>
                </h2>
                {open && (
                  <ul className="cohorte-lane__rows">
                    {rows.map((row) => (
                      <CohorteRow
                        key={`${row.projectId}/${row.id}`}
                        row={row}
                        projectName={activeProjectId === null ? projectName(row.projectId) : null}
                        now={now}
                        chosen={chosen !== null && isTicket(row, chosen)}
                      />
                    ))}
                  </ul>
                )}
              </section>
            );
          })}
        </div>
        <div className="cohorte__ticket">
          {shown ? <CohorteDetail key={`${chosen.projectId}/${chosen.id}`} /> : <EmptyPane>Choose a ticket to see where it stands</EmptyPane>}
        </div>
      </div>
    </div>
  );
}
