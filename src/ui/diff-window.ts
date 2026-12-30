// The window over the rows of DiffLines: where each one starts, and which one is at a position.

/** Where each row starts, and in the last place the height of them all. */
export function rowOffsets(rows: readonly { kind: string }[], rowHeight: number, hunkHeight: number): number[] {
  const offsets = [0];
  for (const row of rows) offsets.push(offsets[offsets.length - 1] + (row.kind === 'hunk' ? hunkHeight : rowHeight));
  return offsets;
}

/** The row under `top` pixels. */
export function rowAt(offsets: readonly number[], top: number): number {
  let low = 0;
  let high = offsets.length - 1;
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (offsets[mid] <= top) low = mid;
    else high = mid - 1;
  }
  return low;
}
