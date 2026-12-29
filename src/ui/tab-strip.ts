// The keyboard of a tab strip: ← and → wrap, Home and End jump. `null`: not a key of the strip.
export function nextTab<T extends string>(key: string, ids: readonly T[], selected: string): T | null {
  const at = ids.indexOf(selected as T);
  if (ids.length === 0) return null;
  switch (key) {
    case 'ArrowLeft':
      return ids[(at - 1 + ids.length) % ids.length];
    case 'ArrowRight':
      return ids[(at + 1) % ids.length];
    case 'Home':
      return ids[0];
    case 'End':
      return ids[ids.length - 1];
    default:
      return null;
  }
}
