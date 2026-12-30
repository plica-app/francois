// The Changes tab (frame L107): the files a ticket changed, by part of the project, and the diff of
// the chosen one beside them. Paths and lines come from a repository: they are drawn as text only.

import { useEffect, useMemo, useRef, type KeyboardEvent } from 'react';
import type { CohorteChangedFile, CohorteChanges } from '../../../contract/cohorte-tickets';
import { diffRows, listedFiles, nextFile, own, position, rowNames, unshown } from '../../lib/cohorte-changes';
import { chooseFile, refreshChanges, retryDiff, useCohorteChangesStore, wantDiff } from '../../lib/cohorteChangesStore';
import { useDelayedFlag } from '../../lib/hooks/useDelayedFlag';
import { Button } from '../../ui/Button';
import { DiffLines } from '../../ui/DiffLines';
import { Slabs } from '../../ui/Loaders';
import './cohorte-changes.css';

// The sizes of cohorte-changes.css: the rows are windowed, so the two must agree.
const LINE_H = 24;
const HUNK_H = 30;

export default function CohorteChangesTab() {
  const changes = useCohorteChangesStore((s) => s.changes);
  const failed = useCohorteChangesStore((s) => s.failed);

  // FR-2: selecting the tab reads the list again.
  useEffect(() => refreshChanges(), []);

  // FR-3: a failed read with nothing to keep on screen, whether or not an empty list was answered.
  if (failed && (!changes || (changes.error === undefined && listedFiles(changes).length === 0))) {
    return (
      <div className="cohorte-changes__said" role="alert">
        <p>Could not read the changes</p>
        <Button size="sm" onClick={refreshChanges}>
          Try again
        </Button>
      </div>
    );
  }
  if (!changes) return null;

  return (
    <div className="cohorte-changes">
      {failed && (
        <p className="cohorte-changes__stale" role="status">
          Could not refresh the changes
        </p>
      )}
      {changes.error !== undefined ? (
        <div className="cohorte-changes__said">
          <p>The changes cannot be read</p>
          <p className="cohorte-changes__why">{changes.error}</p>
        </div>
      ) : (
        <Columns changes={changes} />
      )}
    </div>
  );
}

function Columns({ changes }: { changes: CohorteChanges }) {
  const chosen = useCohorteChangesStore((s) => s.chosen);
  const files = useMemo(() => listedFiles(changes), [changes]);
  const paths = useMemo(() => files.map((f) => f.path), [files]);
  const file = files.find((f) => f.path === chosen) ?? files[0];
  const selected = file?.path;

  // FR-7: the file shown first is the chosen one, so that a new list does not move it.
  useEffect(() => {
    if (selected !== undefined && selected !== chosen) chooseFile(selected);
  }, [selected, chosen]);

  // FR-8: one tab stop; the arrows choose at once and the focus follows, which keeps the row in view.
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (selected === undefined || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const to = nextFile(paths, selected, e.key);
    if (to === null) return;
    e.preventDefault();
    chooseFile(to);
    e.currentTarget.querySelectorAll<HTMLElement>('[role="option"]')[paths.indexOf(to)]?.focus();
  };

  return (
    <div className="cohorte-changes__cols">
      <div className="cohorte-changes__list">
        <div className="cohorte-changes__parts" role="listbox" aria-label="Changed files" onKeyDown={onKeyDown}>
          {changes.groups.map((group, g) => {
            const names = rowNames(group.files);
            return (
              <div
                key={g}
                className="cohorte-changes__part"
                role="group"
                aria-label={`${group.name}, ${group.additions} lines added, ${group.deletions} removed`}
              >
                <div className="cohorte-changes__heading" aria-hidden>
                  <span className="cohorte-changes__name">{group.name}</span>
                  <Figures additions={group.additions} deletions={group.deletions} />
                </div>
                {group.files.map((f, i) => (
                  <Row key={f.path} file={f} name={names[i]} selected={f.path === selected} />
                ))}
              </div>
            );
          })}
        </div>
        {changes.more > 0 && (
          <p className="cohorte-changes__more">
            {changes.more} more {changes.more === 1 ? 'file is' : 'files are'} not listed.
          </p>
        )}
      </div>
      {file && <FileDiff file={file} at={position(paths, file.path)} />}
    </div>
  );
}

function Figures({ additions, deletions }: { additions: number; deletions: number }) {
  return (
    <span className="cohorte-changes__figures">
      <span className="cohorte-changes__added">+{additions}</span>
      <span className="cohorte-changes__removed">−{deletions}</span>
    </span>
  );
}

function Row({ file, name, selected }: { file: CohorteChangedFile; name: string; selected: boolean }) {
  return (
    <button
      type="button"
      role="option"
      aria-selected={selected}
      tabIndex={selected ? 0 : -1}
      className={selected ? 'cohorte-changes__file cohorte-changes__file--chosen' : 'cohorte-changes__file'}
      title={file.path}
      onClick={() => chooseFile(file.path)}
    >
      <span className="cohorte-changes__name">{name}</span>
      {file.status === 'deleted' && <span className="cohorte-changes__word">deleted</span>}
      {file.binary && <span className="cohorte-changes__word">binary</span>}
      {!file.binary && !file.uncounted && <Figures additions={file.additions} deletions={file.deletions} />}
    </button>
  );
}

function FileDiff({ file, at }: { file: CohorteChangedFile; at: string }) {
  const { path } = file;
  const diff = useCohorteChangesStore((s) => own(s.diffs, path));
  const failed = useCohorteChangesStore((s) => own(s.diffFailed, path) === true);
  const scroll = useRef<HTMLDivElement>(null);
  const rows = useMemo(() => (diff ? diffRows(diff.lines) : []), [diff]);
  // Nothing under 300ms — a loader that flashes is worse than a beat of silence.
  const slow = useDelayedFlag(!diff && !failed, 300);

  useEffect(() => {
    wantDiff(path);
    if (scroll.current) scroll.current.scrollLeft = 0;
  }, [path]);
  useEffect(() => () => wantDiff(null), []);

  const said = diff && unshown(diff, file);

  return (
    <div className="cohorte-diff">
      <div className="cohorte-diff__head">
        <span className="cohorte-diff__path" title={path}>
          {path}
        </span>
        <span className="cohorte-diff__at">{at}</span>
      </div>
      <div ref={scroll} className="scz cohorte-diff__body" role="region" aria-label={`Diff of ${path}`} tabIndex={0}>
        {failed ? (
          <div className="cohorte-diff__said" role="alert">
            <p>Could not read this file</p>
            <Button size="sm" onClick={() => retryDiff(path)}>
              Try again
            </Button>
          </div>
        ) : !diff ? (
          slow && (
            <div className="cohorte-diff__loading">
              <Slabs size={16} />
            </div>
          )
        ) : (
          <>
            {rows.length > 0 && <DiffLines rows={rows} rowHeight={LINE_H} hunkHeight={HUNK_H} inset={0} scrollRef={scroll} resetKey={path} />}
            {said?.note && <p className="cohorte-diff__note">{said.note}</p>}
            {said?.cut && <p className="cohorte-diff__note">{said.cut}</p>}
          </>
        )}
      </div>
    </div>
  );
}
