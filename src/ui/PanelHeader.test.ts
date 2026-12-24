import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PanelHeader, panelHeaderClassName } from './PanelHeader';

describe('panelHeaderClassName', () => {
  it('adds the focused modifier only when focused', () => {
    expect(panelHeaderClassName(false)).toBe('panel-header');
    expect(panelHeaderClassName(true)).toBe('panel-header panel-header--focused');
  });
});

describe('PanelHeader', () => {
  it('shows the title and the bare count, with no pane number (FRAN-181)', () => {
    const html = renderToStaticMarkup(createElement(PanelHeader, { title: 'AGENTS', count: 4, focused: false }));
    expect(html).toBe('<div class="panel-header"><span>AGENTS</span><span>4</span></div>');
  });
});
