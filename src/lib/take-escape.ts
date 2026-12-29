// For a layer that answers Escape: it marks the event, so that what is behind it (the Cohorte
// view's new ticket form) leaves it alone, even once the layer itself is gone.

export function takeEscape(e: Pick<KeyboardEvent, 'key' | 'preventDefault'>, act: () => void): void {
  if (e.key !== 'Escape') return;
  e.preventDefault();
  act();
}

/**
 * The roster's listener for its picks and its row menu. Returns the removal.
 *
 * Bubble phase on `document`: the palette, the popovers and the modals capture on `window` and
 * stop there, so theirs never arrives (even once they have closed), and the `window` bubble
 * listeners behind the roster hear it only afterwards. A field that only calls `preventDefault`
 * has taken it too.
 */
export function listenEscape(act: () => void, blocked: () => boolean): () => void {
  const onKey = (e: KeyboardEvent) => {
    if (!e.defaultPrevented && !blocked()) takeEscape(e, act);
  };
  document.addEventListener('keydown', onKey);
  return () => document.removeEventListener('keydown', onKey);
}
