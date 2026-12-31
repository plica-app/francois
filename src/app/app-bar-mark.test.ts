// read-a-ticket-s-text-formatted-and-find-cohorte FR-12 — the Cohorte button of the app bar wears
// Cohorte's mark, and keeps its name and its count.

import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import AppBar from './AppBar';

vi.mock('../features/cohorte/cohorte-list', async (importOriginal) => {
  const original = await importOriginal<typeof import('../features/cohorte/cohorte-list')>();
  return { ...original, cohorteList: () => ({ waiting: 3 }) };
});

const cohorteButton = (width: number): string => {
  vi.stubGlobal('window', { innerWidth: width });
  // AppBar measures its nav in a layout effect, which React 18 warns about on a static render.
  vi.spyOn(console, 'error').mockImplementation(() => {});
  const html = renderToStaticMarkup(createElement(AppBar, { appVersion: '1.0.0' }));
  return (html.match(/<button[\s\S]*?<\/button>/g) ?? []).find((b) => b.includes('>Cohorte</span>')) ?? '';
};

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('the Cohorte button of the app bar', () => {
  it.each([1440, 720])('has the mark, its name and its count at %ipx', (width) => {
    const button = cohorteButton(width);
    expect(button).toContain('aria-label="Cohorte, 3 Cohorte tickets waiting on you"');
    expect(button).toMatch(/<svg[^>]*class="app-bar__nav-icon"/);
    expect(button).toMatch(/<svg[^>]*viewBox="5 10 44 44"/);
    expect(button).toMatch(/<svg[^>]*width="14" height="14"/);
    expect(button).toMatch(/<svg[^>]*aria-hidden="true"/);
    expect(button).toContain('M 44.03 23.08 A 12 12 0 1 0 44.03 40.92');
    expect(button).not.toContain('lucide');
    expect(button).toMatch(/<span class="app-bar__badge"[^>]*>3<\/span>/);
  });
});
