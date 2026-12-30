// Demo changes: one ticket with two parts (a deleted, a binary and a cut file, two mod.rs), one whose
// worktree is gone, the others with nothing published. Imported only by demo.ts, with the fake fleet.

import type {
  CohorteChangedFile,
  CohorteChangeGroup,
  CohorteDiffLine,
  CohorteFileDiffResponse,
  CohorteTicketMoreResponse,
} from '../../contract/cohorte-tickets';
import { decideOf } from './cohorte-decide-fixtures';

const CHANGED = 'public-api-limit';
const GONE = 'drop-importer';

const file = (path: string, additions: number, deletions: number, over: Partial<CohorteChangedFile> = {}): CohorteChangedFile => ({
  path,
  status: 'modified',
  additions,
  deletions,
  binary: false,
  ...over,
});

const group = (name: string, files: CohorteChangedFile[]): CohorteChangeGroup => ({
  name,
  additions: files.reduce((sum, f) => sum + f.additions, 0),
  deletions: files.reduce((sum, f) => sum + f.deletions, 0),
  files,
});

/** A function, not a constant: nothing here may run at module scope (see demo.ts). */
const groups = (): CohorteChangeGroup[] => [
  group('core', [
    file('core/src/limit.rs', 72, 18),
    file('core/src/api/mod.rs', 9, 0),
    file('core/src/store/mod.rs', 4, 2),
    file('core/src/legacy_limit.rs', 0, 41, { status: 'deleted' }),
  ]),
  group('frontend', [
    file('web/src/LimitNotice.tsx', 16, 9, { status: 'added' }),
    file('web/src/generated/schema.ts', 5200, 0),
    file('web/public/limit.png', 0, 0, { status: 'added', binary: true }),
  ]),
];

export function cohorteTicketMore(id: string, repaired = false): CohorteTicketMoreResponse {
  const decide = decideOf(id, repaired);
  if (id === GONE) return { ok: true, data: { ...decide, changes: { groups: [], files: 0, more: 0, error: 'its worktree is gone' } } };
  if (id !== CHANGED) return { ok: true, data: decide };
  const parts = groups();
  const listed = parts.reduce((n, g) => n + g.files.length, 0);
  return { ok: true, data: { ...decide, changes: { groups: parts, files: listed + 2, more: 2 } } };
}

const CODE: CohorteDiffLine[] = [
  { kind: 'hunk', text: 'lines 84–91  fn allow' },
  { kind: 'ctx', oldNo: 84, newNo: 84, text: 'pub fn allow(client: ClientId) -> Result<()> {' },
  { kind: 'del', oldNo: 85, text: '    if count(client)? > LIMIT {' },
  { kind: 'add', newNo: 85, text: '    if count(client)? >= LIMIT {' },
  { kind: 'add', newNo: 86, text: '        // the next call would be over' },
  { kind: 'ctx', oldNo: 86, newNo: 87, text: '        return Err(Error::TooMany);' },
  { kind: 'ctx', oldNo: 87, newNo: 88, text: '    }' },
  { kind: 'note', text: '41 lines not shown' },
  { kind: 'hunk', text: 'lines 131–134  fn count' },
  { kind: 'ctx', oldNo: 130, newNo: 131, text: 'fn count(client: ClientId) -> Result<u32> {' },
  { kind: 'add', newNo: 132, text: '\tstore::count_since(client, window_start())' },
  { kind: 'ctx', oldNo: 131, newNo: 133, text: '}' },
];

export function cohorteFileDiff(path: string): CohorteFileDiffResponse {
  if (path.endsWith('.png')) return { ok: true, data: { path, lines: [] } };
  if (path.endsWith('legacy_limit.rs')) return { ok: true, data: { path, lines: [], note: 'The file was deleted: 41 lines removed.' } };
  if (path.endsWith('schema.ts')) {
    const lines: CohorteDiffLine[] = Array.from({ length: 5000 }, (_, i) =>
      i === 0 ? { kind: 'hunk', text: 'lines 1–5200' } : { kind: 'add', newNo: i, text: `export type Field${i} = string;` },
    );
    return { ok: true, data: { path, lines, cut: true } };
  }
  return { ok: true, data: { path, lines: CODE } };
}
