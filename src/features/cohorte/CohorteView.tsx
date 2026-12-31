// The Cohorte screen: the tickets in scope, lane by lane, ordered by what they ask.

import { useEffect, useRef, useState } from 'react';
import { useCohorteEpicStore } from '../../lib/cohorteEpicStore';
import { syncFailures } from '../../lib/cohorte-sync';
import { cohorteInView } from '../../lib/cohorte-talks';
import { lookAgain, openNewTicket, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useStore } from '../../lib/store';
import { EmptyPane } from '../../ui/EmptyPane';
import { LoaderPane } from '../../ui/Loaders';
import { isTalkOf, isTicket, itemCursorId } from '../../lib/cohorte-rows';
import { cohorteList, DEFAULT_FOLDED, headerScope, LANE_LABELS, laneCount, toggleLane, waitingLabel } from './cohorte-list';
import CohorteBacklog from './CohorteBacklog';
import { cohortePanel } from './cohorte-panel';
import { noCohorteCard, problemCards, problemLines, syncLines, type ProblemCard } from './cohorte-problems';
import CohorteDetail from './CohorteDetail';
import CohorteEpicDetail from './CohorteEpicDetail';
import CohorteEpicRow from './CohorteEpicRow';
import CohorteNewTicket from './CohorteNewTicket';
import CohorteTalk from './CohorteTalk';
import CohorteProblems from './CohorteProblems';
import CohorteRow from './CohorteRow';
import CohorteSync from './CohorteSync';
import { useNarrowView } from './useNarrowView';
import './cohorte.css';

export default function CohorteView({ home }: { home: string }) {
  const snapshot = useCohorteStore((s) => s.snapshot);
  const error = useCohorteStore((s) => s.error);
  const activeProjectId = useStore((s) => s.activeProjectId);
  const projects = useStore((s) => s.projects);
  const [folded, setFolded] = useState(DEFAULT_FOLDED);
  const now = useElapsedClock(true, 30_000);

  const accounts = useStore((s) => s.accounts);
  const { status, groups, problems, waiting, running } = cohorteList(snapshot, activeProjectId);
  const projectName = (id: string) => projects.find((p) => p.id === id)?.name ?? id;
  const context = { projects, accounts };
  let cards: ProblemCard[] = [];
  if (status === 'noCohorte') cards = [noCohorteCard(activeProjectId === null ? null : projectName(activeProjectId))];
  else if (status === 'problems') cards = problemCards(problems, context, activeProjectId === null);
  const refused = useCohorteStore((s) => s.syncError);
  const lines =
    status === 'list' || status === 'empty'
      ? [...problemLines(problems, context), ...syncLines(syncFailures(snapshot, activeProjectId, projectName), refused)]
      : [];
  const root = useRef<HTMLDivElement>(null);
  const narrow = useNarrowView(root);
  const activeRoot = activeProjectId === null ? null : (projects.find((p) => p.id === activeProjectId)?.root ?? null);
  const scope = headerScope(activeRoot, snapshot?.planned ? snapshot.projects.length : null, home);
  const chosen = useCohorteStore((s) => s.chosen);
  const atList = useCohorteStore((s) => s.atList);
  const chosenTalk = useCohorteStore((s) => s.talk);
  const composing = useCohorteStore((s) => s.composing);
  const epic = useCohorteEpicStore((s) => s.chosen);
  const epicAtList = useCohorteEpicStore((s) => s.atList);
  const foldedEpics = useCohorteEpicStore((s) => s.folded);
  const canStart = cohorteInView(snapshot, activeProjectId);
  const shown = cohortePanel({ groups, chosen, talk: chosenTalk, epic, composing: composing && canStart, atList, epicAtList });
  const form = shown.panel === 'form';
  const { talk } = shown;
  let panel = <EmptyPane>Choose a ticket to see where it stands</EmptyPane>;
  if (form) panel = <CohorteNewTicket />;
  else if (talk) panel = <CohorteTalk key={itemCursorId(talk)} talk={talk} projectName={projectName(talk.projectId)} now={now} />;
  else if (shown.panel === 'ticket' && chosen) panel = <CohorteDetail key={`${chosen.projectId}/${chosen.id}`} />;
  else if (shown.panel === 'epic' && epic) panel = <CohorteEpicDetail key={`${epic.projectId}/${epic.id}`} />;
  const list = useRef<HTMLDivElement>(null);

  // A new look each time the screen opens (FR-5).
  useEffect(() => lookAgain(), []);

  // After *Back* or *Close*, the focus returns to the row, else to the list.
  useEffect(() => {
    if (!shown.listFocus) return;
    (list.current?.querySelector<HTMLElement>('[aria-current="true"]') ?? list.current)?.focus();
  }, [shown.listFocus]);

  return (
    <div ref={root} className="cohorte">
      <header className="cohorte__head">
        <h1 className="cohorte__heading">Cohorte</h1>
        {scope !== null && (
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
        <CohorteSync now={now} narrow={narrow} />
        {canStart && (
          <Button size="sm" shortcut="N" onClick={openNewTicket}>
            New ticket
          </Button>
        )}
      </header>
      <div className={shown.paged ? 'cohorte__body cohorte__body--ticket' : 'cohorte__body'}>
        <div ref={list} className="cohorte__scroll" tabIndex={0} role="region" aria-label="Cohorte tickets">
          <CohorteProblems cards={cards} lines={lines} />
          {status === 'loading' && (error !== null ? <p className="cohorte__error">{error}</p> : <LoaderPane label="Reading Cohorte" />)}
          {status === 'empty' && <EmptyPane>No Cohorte tickets</EmptyPane>}
          {groups.map((group) => {
            const { lane, tree } = group;
            const { epics, rows } = tree ? { epics: tree.plainEpics, rows: tree.plainRows } : group;
            const open = !folded.has(lane);
            return (
              <section key={lane} className="cohorte-lane">
                <h2 className="cohorte-lane__heading">
                  <button type="button" className="cohorte-lane__toggle" aria-expanded={open} onClick={() => setFolded(toggleLane(folded, lane))}>
                    <span className="cohorte-lane__caret" aria-hidden>
                      {open ? '▾' : '▸'}
                    </span>
                    {LANE_LABELS[lane]}
                    <span className="cohorte-lane__count">{laneCount(group)}</span>
                  </button>
                </h2>
                {open && (
                  <ul className="cohorte-lane__rows">
                    {epics.map((row) => (
                      <CohorteEpicRow
                        key={`epic/${row.projectId}/${row.id}`}
                        row={row}
                        projectName={activeProjectId === null ? projectName(row.projectId) : null}
                        chosen={!form && epic !== null && isTicket(row, epic)}
                      />
                    ))}
                    {rows.map((row) => (
                      <CohorteRow
                        key={itemCursorId(row)}
                        row={row}
                        projectName={activeProjectId === null ? projectName(row.projectId) : null}
                        now={now}
                        chosen={!form && ((chosen !== null && isTicket(row, chosen)) || (chosenTalk !== null && isTalkOf(row, chosenTalk)))}
                      />
                    ))}
                    {tree && (
                      <CohorteBacklog
                        tree={tree}
                        folded={foldedEpics}
                        scope={activeProjectId}
                        chosenEpic={form ? null : epic}
                        chosenTicket={form ? null : chosen}
                        projectName={activeProjectId === null ? projectName : null}
                      />
                    )}
                  </ul>
                )}
              </section>
            );
          })}
        </div>
        <div className="cohorte__ticket">{panel}</div>
      </div>
    </div>
  );
}
