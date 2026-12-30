// The window over the rows: where each one starts, with taller hunk headings.
import { describe, expect, it } from 'vitest';
import { rowAt, rowOffsets } from './diff-window';

const rows = (...kinds: string[]) => kinds.map((kind) => ({ kind }));

describe('rowOffsets and rowAt', () => {
  const offsets = rowOffsets(rows('hunk', 'ctx', 'add', 'note'), 24, 30);

  it('adds each row’s own height', () => {
    expect(offsets).toEqual([0, 30, 54, 78, 102]);
  });

  it('finds the row under a scroll position', () => {
    expect([0, 29, 30, 53, 54, 101, 500].map((top) => rowAt(offsets, top))).toEqual([0, 0, 1, 1, 2, 3, 4]);
  });

  it('is a plain division when every row has one height', () => {
    expect(rowAt(rowOffsets(rows('ctx', 'ctx', 'ctx'), 22, 22), 45)).toBe(2);
  });
});
