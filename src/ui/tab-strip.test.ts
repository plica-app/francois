// The keyboard of the tab strip (FR-7), and what it renders.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { nextTab } from './tab-strip';
import { TabStrip } from './TabStrip';

describe('nextTab', () => {
  const five = ['a', 'b', 'c', 'd', 'e'];

  it('stays on a lone tab', () => {
    for (const key of ['ArrowLeft', 'ArrowRight', 'Home', 'End']) expect(nextTab(key, ['a'], 'a')).toBe('a');
  });

  it('wraps between two tabs', () => {
    expect(nextTab('ArrowRight', ['a', 'b'], 'a')).toBe('b');
    expect(nextTab('ArrowRight', ['a', 'b'], 'b')).toBe('a');
    expect(nextTab('ArrowLeft', ['a', 'b'], 'a')).toBe('b');
  });

  it('goes to the previous, next, first and last of five', () => {
    expect(nextTab('ArrowLeft', five, 'c')).toBe('b');
    expect(nextTab('ArrowRight', five, 'c')).toBe('d');
    expect(nextTab('ArrowRight', five, 'e')).toBe('a');
    expect(nextTab('Home', five, 'd')).toBe('a');
    expect(nextTab('End', five, 'b')).toBe('e');
  });

  it('leaves every other key alone', () => {
    for (const key of ['Tab', 'ArrowDown', 'Enter', 'a']) expect(nextTab(key, five, 'a')).toBeNull();
    expect(nextTab('ArrowRight', [], 'a')).toBeNull();
  });
});

describe('TabStrip', () => {
  const out = renderToStaticMarkup(
    createElement(TabStrip, {
      tabs: [
        { id: 'plan', label: 'Plan', count: 1, countLabel: '1 waiting for you' },
        { id: 'ticket', label: 'Ticket' },
      ],
      selected: 'plan',
      onSelect: () => {},
      idBase: 'x',
      label: 'Ticket views',
    }),
  );

  it('is one tab stop, on the selected tab', () => {
    expect(out).toContain('role="tablist"');
    expect([...out.matchAll(/tabindex="(-?\d)"/g)].map((m) => m[1])).toEqual(['0', '-1']);
    expect([...out.matchAll(/aria-selected="(\w+)"/g)].map((m) => m[1])).toEqual(['true', 'false']);
    expect(out).toContain('aria-controls="x-panel"');
    expect(out).toContain('id="x-tab-plan"');
  });

  it('reads the count out in words', () => {
    expect(out).toContain('1 waiting for you');
    expect(out.split('tab__count').length - 1).toBe(1);
  });
});
