// Row names, keys, position, the lines cut into hunks, and the sentences of FR-11.
import { describe, expect, it } from 'vitest';
import type { CohorteChangedFile, CohorteDiffLine, CohorteFileDiff, CohorteTicketDetail } from '../../contract/cohorte-tickets';
import { changedCountLabel, diffRows, isTaken, listedFiles, nextFile, position, rowNames, unshown } from './cohorte-changes';

const file = (path: string, over: Partial<CohorteChangedFile> = {}): CohorteChangedFile => ({
  path,
  status: 'modified',
  additions: 1,
  deletions: 0,
  binary: false,
  ...over,
});

describe('rowNames', () => {
  it('shows the name alone when it is unique', () => {
    expect(rowNames([file('core/src/a.rs'), file('core/src/b.rs')])).toEqual(['a.rs', 'b.rs']);
  });

  it('tells two mod.rs apart with the shortest folder path', () => {
    expect(rowNames([file('src/session/mod.rs'), file('src/diff/mod.rs'), file('src/diff/a.rs')])).toEqual(['session/mod.rs', 'diff/mod.rs', 'a.rs']);
  });

  it('goes further up when one folder is not enough, and keeps a shallow path whole', () => {
    expect(rowNames([file('a/x/mod.rs'), file('b/x/mod.rs'), file('mod.rs')])).toEqual(['a/x/mod.rs', 'b/x/mod.rs', 'mod.rs']);
  });
});

describe('listedFiles', () => {
  it('runs across the parts in Cohorte’s order', () => {
    const group = (name: string, paths: string[]) => ({ name, additions: 0, deletions: 0, files: paths.map((p) => file(p)) });
    expect(listedFiles({ groups: [group('core', ['b', 'a']), group('web', ['c'])], files: 3, more: 0 }).map((f) => f.path)).toEqual(['b', 'a', 'c']);
  });
});

describe('nextFile', () => {
  const paths = ['a', 'b', 'c'];
  it('steps with the arrows without wrapping', () => {
    expect(nextFile(paths, 'b', 'ArrowDown')).toBe('c');
    expect(nextFile(paths, 'b', 'ArrowUp')).toBe('a');
    expect(nextFile(paths, 'c', 'ArrowDown')).toBe('c');
    expect(nextFile(paths, 'a', 'ArrowUp')).toBe('a');
  });

  it('jumps to the ends, and ignores other keys', () => {
    expect(nextFile(paths, 'b', 'Home')).toBe('a');
    expect(nextFile(paths, 'b', 'End')).toBe('c');
    expect(nextFile(paths, 'b', 'Enter')).toBeNull();
    expect(nextFile([], 'b', 'End')).toBeNull();
  });
});

describe('position', () => {
  it('counts on the listed files', () => {
    expect(position(['a', 'b', 'c'], 'b')).toBe('2 of 3');
  });
});

describe('changedCountLabel', () => {
  it('reads out as N files changed', () => {
    expect(changedCountLabel(7)).toBe('7 files changed');
    expect(changedCountLabel(1)).toBe('1 file changed');
  });
});

describe('isTaken', () => {
  const detail = (over: Partial<CohorteTicketDetail>) => over as CohorteTicketDetail;
  it('is a ticket Cohorte publishes a branch, a worktree, a cost or rounds for', () => {
    expect(isTaken(detail({}))).toBe(false);
    for (const over of [{ branch: 'feat/a' }, { worktree: '../wt' }, { costUsd: 0 }, { rounds: 0 }]) expect(isTaken(detail(over))).toBe(true);
  });
});

describe('diffRows', () => {
  const lines: CohorteDiffLine[] = [
    { kind: 'hunk', text: 'lines 1–3  fn a' },
    { kind: 'ctx', oldNo: 1, newNo: 1, text: 'x' },
    { kind: 'del', oldNo: 2, text: 'let taken = 1;' },
    { kind: 'add', newNo: 2, text: 'let free = 1;' },
    { kind: 'note', text: 'skipped' },
    { kind: 'hunk', text: 'lines 40–41' },
    { kind: 'del', oldNo: 40, text: 'old' },
    { kind: 'add', newNo: 41, text: 'new' },
  ];

  it('gives each line Cohorte’s number, the old one for a removed line, and a sign', () => {
    const rows = diffRows(lines);
    expect(rows.map((r) => r.nos[0] ?? '')).toEqual(['', '1', '2', '2', '', '', '40', '41']);
    expect(rows.map((r) => r.sign)).toEqual(['', ' ', '−', '+', '', '', '−', '+']);
    expect(rows[0]).toMatchObject({ kind: 'hunk', text: 'lines 1–3  fn a', nos: [] });
    expect(rows[4]).toMatchObject({ kind: 'note', text: 'skipped', nos: [] });
  });

  it('marks changed words inside a hunk only', () => {
    const rows = diffRows(lines);
    expect(rows[2].spans.some((s) => s.emphasis)).toBe(true);
    expect(rows[1].spans).toEqual([]);
    const across = diffRows([
      { kind: 'del', oldNo: 1, text: 'value a' },
      { kind: 'note', text: 'n' },
      { kind: 'add', newNo: 1, text: 'value b' },
    ]);
    expect(across.every((r) => r.spans.length === 0)).toBe(true);
  });
});

describe('unshown', () => {
  const diff = (over: Partial<CohorteFileDiff> = {}): CohorteFileDiff => ({ path: 'a', lines: [], ...over });
  const line: CohorteDiffLine = { kind: 'add', newNo: 1, text: 'x' };

  it('shows Cohorte’s note as it is, under the lines or alone', () => {
    expect(unshown(diff({ note: 'Too large.' }), file('a'))).toEqual({ note: 'Too large.', cut: null });
    expect(unshown(diff({ note: 'Too large.', lines: [line] }), file('a', { binary: true }))).toEqual({ note: 'Too large.', cut: null });
  });

  it('says why nothing is shown when Cohorte does not', () => {
    expect(unshown(diff(), file('a', { binary: true })).note).toBe('Binary file. Its content is not shown.');
    expect(unshown(diff(), file('a', { status: 'deleted' })).note).toBe('This file was deleted.');
    expect(unshown(diff(), file('a')).note).toBe('Nothing to show for this file.');
    expect(unshown(diff({ lines: [line] }), file('a'))).toEqual({ note: null, cut: null });
  });

  it('says that lines were cut', () => {
    expect(unshown(diff({ lines: [line], cut: true }), file('a')).cut).toBe('Only the first 5000 lines are shown.');
  });
});
