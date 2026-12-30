// The demo's changes: two parts with a deleted, a binary and a cut file, a worktree gone, and none.
import { describe, expect, it } from 'vitest';
import { listedFiles } from '../lib/cohorte-changes';
import { cohorteFileDiff, cohorteTicketMore } from './cohorte-changes-fixtures';

const data = <T>(r: { ok: true; data: T } | { ok: false }): T => {
  if (!r.ok) throw new Error('not ok');
  return r.data;
};

describe('the demo changes', () => {
  it('has two parts with a deleted, a binary and a cut file', () => {
    const changes = data(cohorteTicketMore('public-api-limit')).changes!;
    expect(changes.groups).toHaveLength(2);
    const files = listedFiles(changes);
    expect(files.some((f) => f.status === 'deleted')).toBe(true);
    expect(files.some((f) => f.binary)).toBe(true);
    expect(files.map((f) => data(cohorteFileDiff(f.path))).some((d) => d.cut)).toBe(true);
    expect(changes.files).toBe(files.length + changes.more);
  });

  it('has a worktree gone, and tickets with nothing published', () => {
    expect(data(cohorteTicketMore('drop-importer')).changes?.error).toBeTruthy();
    expect(data(cohorteTicketMore('virtual-roster')).changes).toBeUndefined();
  });
});
