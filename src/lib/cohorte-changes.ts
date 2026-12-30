// What a ticket changed, as the Changes tab words and orders it: row names, the next file, the
// position, the lines with their word marks, and what is said when something is not shown. Pure.

import type { CohorteChangedFile, CohorteChanges, CohorteDiffLine, CohorteFileDiff, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import type { DiffLine } from '../../contract/diff-view';
import type { DiffRow } from '../ui/DiffLines';
import { computeIntralineSpans } from '../ui/intraline';

/** Cohorte publishes these only for a ticket it has taken. */
export const isTaken = (d: CohorteTicketDetail): boolean =>
  d.branch !== undefined || d.worktree !== undefined || d.costUsd !== undefined || d.rounds !== undefined;

/** A record keyed by repository paths: a file named `constructor` or `__proto__` must read as absent. */
export const own = <T,>(record: Record<string, T>, path: string): T | undefined =>
  Object.prototype.hasOwnProperty.call(record, path) ? record[path] : undefined;

/** Every listed file, in Cohorte's order, across the parts. */
export const listedFiles = (changes: CohorteChanges): CohorteChangedFile[] => changes.groups.flatMap((g) => g.files);

/** The name of each row of one part: two of the same name take the shortest folder path that tells them apart. */
export function rowNames(files: CohorteChangedFile[]): string[] {
  const parts = files.map((f) => f.path.split('/'));
  const tail = (p: string[], n: number) => p.slice(-n).join('/');
  return parts.map((own, i) => {
    let n = 1;
    while (n < own.length && parts.some((other, j) => j !== i && tail(other, n) === tail(own, n))) n += 1;
    return tail(own, n);
  });
}

/** The file a key leads to, without wrapping; `null`: not a key of the list. */
export function nextFile(paths: string[], current: string, key: string): string | null {
  if (paths.length === 0) return null;
  const at = paths.indexOf(current);
  const last = paths.length - 1;
  const to = key === 'ArrowDown' ? Math.min(at + 1, last) : key === 'ArrowUp' ? Math.max(at - 1, 0) : key === 'Home' ? 0 : key === 'End' ? last : null;
  return to === null ? null : paths[to];
}

export const position = (paths: string[], current: string): string => `${paths.indexOf(current) + 1} of ${paths.length}`;

export const changedCountLabel = (files: number): string => `${files} ${files === 1 ? 'file' : 'files'} changed`;

const SIGN = { add: '+', del: '−', ctx: ' ' } as const;

/** The rows to draw, the word marks computed hunk by hunk (a note ends a run too). */
export function diffRows(lines: CohorteDiffLine[]): DiffRow[] {
  const rows: DiffRow[] = [];
  let run: DiffLine[] = [];
  const flush = () => {
    const spans = computeIntralineSpans(run);
    run.forEach((line, i) => {
      const kind = line.kind === 'add' || line.kind === 'del' ? line.kind : 'ctx';
      const no = kind === 'del' ? line.oldNo : line.newNo;
      rows.push({ kind, nos: [no === undefined ? '' : String(no)], sign: SIGN[kind], text: line.text, spans: spans.get(i) ?? [] });
    });
    run = [];
  };
  for (const line of lines) {
    if (line.kind === 'hunk' || line.kind === 'note') {
      flush();
      rows.push({ kind: line.kind, nos: [], sign: '', text: line.text, spans: [] });
    } else {
      run.push(line);
    }
  }
  flush();
  return rows;
}

/** What is said under, or instead of, the lines (FR-11). */
export function unshown(diff: CohorteFileDiff, file: CohorteChangedFile): { note: string | null; cut: string | null } {
  const why = file.binary ? 'Binary file. Its content is not shown.' : file.status === 'deleted' ? 'This file was deleted.' : 'Nothing to show for this file.';
  return {
    note: diff.note ?? (diff.lines.length === 0 ? why : null),
    cut: diff.cut ? 'Only the first 5000 lines are shown.' : null,
  };
}
