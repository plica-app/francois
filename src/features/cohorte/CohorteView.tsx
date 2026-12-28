// The Cohorte screen: the tickets in scope, lane by lane, ordered by what they ask.

import { useEffect, useRef, useState } from 'react';
import { useCohorteEpicStore } from '../../lib/cohorteEpicStore';
import { cohorteInView } from '../../lib/cohorte-talks';
import { lookAgain, openNewTicket, useCohorteStore } from '../../lib/cohorteStore';
import { Button } from '../../ui/Button';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useStore } from '../../lib/store';
import { EmptyPane } from '../../ui/EmptyPane';
import { LoaderPane } from '../../ui/Loaders';
import { isTalk, isTalkOf, isTicket, itemCursorId } from '../../lib/cohorte-rows';
import { cohorteList, DEFAULT_FOLDED, headerScope, LANE_LABELS, toggleLane, waitingLabel } from './cohorte-list';
import { noCohorteCard, problemCards, problemLines, type ProblemCard } from './cohorte-problems';
import CohorteDetail from './CohorteDetail';
import CohorteEpicDetail from './CohorteEpicDetail';
import CohorteEpicRow from './CohorteEpicRow';
import CohorteNewTicket from './CohorteNewTicket';
import CohorteTalk from './CohorteTalk';
import CohorteProblems from './CohorteProblems';
import CohorteRow from './CohorteRow';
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
  const lines = status === 'list' ? problemLines(problems, context) : [];
  const activeRoot = activeProjectId === null ? null : (projects.find((p) => p.id === activeProjectId)?.root ?? null);
  const scope = headerScope(activeRoot, snapshot?.planned ? snapshot.projects.length : null, home);
  const chosen = useCohorteStore((s) => s.chosen);
  const atList = useCohorteStore((s) => s.atList);
  const chosenTalk = useCohorteStore((s) => s.talk);
  const composing = useCohorteStore((s) => s.composing);
  const epic = useCohorteEpicStore((s) => s.chosen);
  const epicAtList = useCohorteEpicStore((s) => s.atList);
  const canStart = cohorteInView(snapshot, activeProjectId);
  // FR-10: a choice that left the list in view shows the prompt, and comes back with its row.
  // There is one choice among tickets, conversations, the form and epics.
  const rows = groups.flatMap((g) => g.rows);
  const ticketShown = chosen !== null && rows.some((r) => isTicket(r, chosen));
  // A conversation without a row (filed, its tickets elsewhere) is no longer on screen.
  const talkRow = chosenTalk ? rows.find((r) => isTalkOf(r, chosenTalk)) : undefined;
  const talk = talkRow && isTalk(talkRow) ? talkRow : null;
  const form = composing && canStart;
  const shownEpic = epic !== null && groups.some((g) => g.epics.some((e) => isTicket(e, epic)));
  const paged = ((form || talk !== null || ticketShown) && !atList) || (shownEpic && !epicAtList);
  let panel = <EmptyPane>Choose a ticket to see where it stands</EmptyPane>;
  if (form) panel = <CohorteNewTicket />;
  else if (talk) panel = <CohorteTalk key={itemCursorId(talk)} talk={talk} projectName={projectName(talk.projectId)} now={now} />;
  else if (ticketShown && chosen) panel = <CohorteDetail key={`${chosen.projectId}/${chosen.id}`} />;
  else if (shownEpic && epic) panel = <CohorteEpicDetail key={`${epic.projectId}/${epic.id}`} />;
  const list = useRef<HTMLDivElement>(null);

  // A new look each time the screen opens (FR-5).
  useEffect(() => lookAgain(), []);

  // After *Back*, the focus returns to the row.
  useEffect(() => {
    if (atList || epicAtList) list.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
  }, [atList, epicAtList]);

  return (
    <div className="cohorte">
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
        {canStart && (
          <Button size="sm" shortcut="N" onClick={openNewTicket}>
            New ticket
          </Button>
        )}
      </header>
      <div className={paged ? 'cohorte__body cohorte__body--ticket' : 'cohorte__body'}>
        <div ref={list} className="cohorte__scroll" tabIndex={0} role="region" aria-label="Cohorte tickets">
          <CohorteProblems cards={cards} lines={lines} />
          {status === 'loading' && (error !== null ? <p className="cohorte__error">{error}</p> : <LoaderPane label="Reading Cohorte" />)}
          {status === 'empty' && <EmptyPane>No Cohorte tickets</EmptyPane>}
          {groups.map(({ lane, epics, rows }) => {
            const open = !folded.has(lane);
            return (
              <section key={lane} className="cohorte-lane">
                <h2 className="cohorte-lane__heading">
                  <button type="button" className="cohorte-lane__toggle" aria-expanded={open} onClick={() => setFolded(toggleLane(folded, lane))}>
                    <span className="cohorte-lane__caret" aria-hidden>
                      {open ? '▾' : '▸'}
                    </span>
                    {LANE_LABELS[lane]}
                    <span className="cohorte-lane__count">{epics.length + rows.length}</span>
                  </button>
                </h2>
                {open && (
                  <ul className="cohorte-lane__rows">
                    {epics.map((row) => (
                      <CohorteEpicRow
                        key={`epic/${row.projectId}/${row.id}`}
                        row={row}
                        projectName={activeProjectId === null ? projectName(row.projectId) : null}
                        chosen={epic !== null && isTicket(row, epic)}
                      />
                    ))}
                    {rows.map((row) => (
                      <CohorteRow
                        key={itemCursorId(row)}
                        row={row}
                        projectName={activeProjectId === null ? projectName(row.projectId) : null}
                        now={now}
                        chosen={(chosen !== null && isTicket(row, chosen)) || (chosenTalk !== null && isTalkOf(row, chosenTalk))}
                      />
                    ))}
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
