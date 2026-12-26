// A window that another one replaces (83 or 82c, then 82) hands the focus back first: the next `Modal`
// takes note of what has the focus when it opens, and returns to it when the last one closes.

import { useCallback, useRef } from 'react';

export function useOpener(): () => void {
  const opener = useRef<Element | null | undefined>(undefined);
  // Read during the first render, before the window's own autofocus.
  if (opener.current === undefined) opener.current = document.activeElement;
  return useCallback(() => {
    if (opener.current instanceof HTMLElement && opener.current.isConnected) opener.current.focus();
  }, []);
}
