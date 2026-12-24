// PLIC-31 V10-8 — while a card that can say yes is up, nothing under the mouse has a tooltip. The
// webview draws a `title` over the page, outside of it: it may carry the agent's words, it may cover the
// request, and no look at the page sees it. So the attribute is off the hovered or focused elements, everywhere,
// before the webview's own delay is over, and back once the mouse has left them.

import { useEffect } from 'react';
import { onAskTick } from '../ask-sight';

const held = new Map<Element, string>();
let cards = 0;

function giveBack(all: boolean): void {
  for (const [el, title] of held) {
    if (!all && el.isConnected && el.matches(':hover, :focus-visible')) continue;
    // Set anew in the meantime: that one is the right one.
    if (!el.hasAttribute('title')) el.setAttribute('title', title);
    held.delete(el);
  }
}

function look(): void {
  giveBack(false);
  for (const el of document.querySelectorAll('[title]:not([title=""]):is(:hover, :focus-visible)')) {
    held.set(el, el.getAttribute('title')!);
    el.removeAttribute('title');
  }
}

export function useNoTooltips(): void {
  useEffect(() => {
    cards += 1;
    // One of its own for each card: the ticker knows a watcher by its function.
    const stop = onAskTick(() => look());
    return () => {
      stop();
      cards -= 1;
      if (cards === 0) giveBack(true);
    };
  }, []);
}
