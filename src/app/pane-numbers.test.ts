// FRAN-181 — the numbered panes ([1], [3]-[6]) left with the Graphite & Signal
// redesign. Comments may still use the old numbers; text a user reads may not.

import { describe, expect, it } from 'vitest';

const sources = import.meta.glob<string>(['/src/**/*.{ts,tsx}', '!/src/**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

const withoutComments = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|\s)\/\/.*$/gm, '$1');

/** `pane [1]`, `panel [4]`, `· [4]`, and `· 1` / `· 2` in a title: those two keys only move focus. */
const PANE_NUMBER = /\bpan(?:e|el) \[\d\]|· \[[\d{]|title="[^"]* · [12]"/g;

describe('user-facing text', () => {
  it('names no place by its old pane number', () => {
    const hits = Object.entries(sources).flatMap(([path, text]) =>
      (withoutComments(text).match(PANE_NUMBER) ?? []).map((hit) => `${path}: ${hit}`),
    );
    expect(hits).toEqual([]);
  });
});
