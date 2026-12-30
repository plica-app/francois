// FRAN-59 — the same components, compact inside a narrow pane and untouched outside one.
import { createElement, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { ToolConversationBlock } from '../../contract/conversation-view';
import type { PermissionConversationBlock } from '../../contract/permission-guardrails';
import { ToolRow } from '../features/conversation/Block';
import { PlanCard } from '../features/conversation/PlanCard';
import PermissionCard from '../features/permissions/PermissionCard';
import { COMPACT_PANE_BELOW_PX, isCompactWidth, PaneCompactContext } from '../lib/pane-compact';

// Its store hook has no server snapshot; a row whose block touched no file is what is drawn here.
vi.mock('../features/code/agent-touch', async (original) => ({ ...(await original<object>()), useBlockTarget: () => null }));

const PATH = 'services/billing/src/charge.ts';
const render = (el: ReactElement, compact: boolean) =>
  renderToStaticMarkup(createElement(PaneCompactContext.Provider, { value: compact }, el));

const edit: ToolConversationBlock = {
  kind: 'tool',
  blockId: 't',
  isStreaming: false,
  tool: 'Edit',
  glyph: '✎',
  glyphColor: '#8fbab8',
  bodyColor: '#8b93a3',
  summary: PATH,
  meta: '+11 −6',
  hasDetail: true,
};
const row = createElement(ToolRow, { b: edit, sessionId: 's' });

describe('isCompactWidth', () => {
  it('is compact below the reading column', () => {
    expect(isCompactWidth(429)).toBe(true);
    expect(isCompactWidth(COMPACT_PANE_BELOW_PX - 1)).toBe(true);
    expect(isCompactWidth(COMPACT_PANE_BELOW_PX)).toBe(false);
  });

  it('has no opinion on a pane with no box', () => {
    expect(isCompactWidth(0)).toBeNull();
  });
});

describe('a tool step', () => {
  it('names the file in a narrow pane, with the path in the tooltip', () => {
    const html = render(row, true);
    expect(html).toContain('>charge.ts<');
    expect(html).not.toContain(`>${PATH}<`);
    expect(html).toContain(`title="Edit  ${PATH}"`);
  });

  it('keeps the whole path at full width', () => {
    expect(render(row, false)).toContain(`>${PATH}<`);
    expect(renderToStaticMarkup(row)).toBe(render(row, false));
  });

  it('starts with its diff closed', () => {
    const html = render(row, true);
    expect(html).toContain('aria-expanded="false"');
    expect(html).not.toContain('step-detail');
  });
});

describe('an edit approval', () => {
  const block: PermissionConversationBlock = {
    kind: 'permission',
    blockId: 'p',
    isStreaming: true,
    state: 'pending',
    ask: {
      toolName: 'Edit',
      summary: PATH,
      inputJson: JSON.stringify({ file_path: PATH, old_string: 'a', new_string: 'b' }),
      cwd: '/repo',
      pattern: 'Edit(services/**)',
      patternLabel: 'Edit',
    },
  };

  // PLIC-31: the path and the diff are read in the approval zone, which no pane narrows.
  it('waits as a reminder that names the file, at any width', () => {
    const pending = createElement(PermissionCard, { b: block, sessionId: 's' });
    expect(render(pending, true)).toContain('>charge.ts<');
    expect(render(pending, true)).toBe(render(pending, false));
  });

  it('names the file once answered', () => {
    const done = createElement(PermissionCard, { b: { ...block, state: 'allowed' as const }, sessionId: 's' });
    expect(render(done, true)).toContain('>charge.ts<');
    expect(render(done, false)).toContain(`>${PATH}<`);
  });
});

describe('the plan step in flight', () => {
  const plan = createElement(PlanCard, { plan: [{ content: 'Fix it', status: 'in_progress' as const }], live: true });

  it('is the live dot in a narrow pane, never the arc', () => {
    expect(render(plan, true)).toContain('live-dot');
    expect(render(plan, true)).not.toContain('plancard__icon--spin');
  });
});
