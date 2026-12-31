// The Activity tab as drawn (SEC-1, FR-8 to FR-13): a line or a finding is text, never HTML.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteActivity, CohorteLog, CohorteTicketDetail } from '../../../contract/cohorte-tickets';

const stores = vi.hoisted(() => ({ changes: {} as Record<string, unknown>, log: {} as Record<string, unknown> }));
vi.mock('../../lib/cohorteChangesStore', () => ({
  useCohorteChangesStore: Object.assign((select: (s: unknown) => unknown) => select(stores.changes), { subscribe: () => () => {} }),
}));
vi.mock('../../lib/cohorteLogStore', () => ({
  useCohorteLogStore: (select: (s: unknown) => unknown) => select(stores.log),
  followLog: () => () => {},
  projectMoved: () => {},
  retryLog: () => {},
}));

import CohorteActivityTab from './CohorteActivityTab';

const detail: CohorteTicketDetail = {
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  costUsd: 2.1,
};
const nasty = '<img src=x onerror=alert(1)> [go](javascript:alert(1)) **b**';
const none: CohorteActivity = { runs: [], findings: [], leftAside: [] };
const draw = (log: CohorteLog | null, activity: CohorteActivity = none, failed = false) => {
  stores.changes = { more: { activity } };
  stores.log = { log, start: 0, failed };
  return renderToStaticMarkup(createElement(CohorteActivityTab, { detail }));
};
const lines = (...kinds: ('text' | 'tool' | 'error')[]): CohorteLog => ({
  run: { id: 'r', stage: 'review', running: false },
  lines: kinds.map((kind) => ({ kind, text: nasty })),
});

describe('the Activity tab', () => {
  it('draws lines and notes as they are, formats findings, and runs no HTML or script link', () => {
    const out = draw(lines('text', 'tool', 'error'), {
      runs: [{ id: 'r', stage: nasty, state: 'failed', model: nasty, verdict: nasty, note: nasty }],
      findings: [{ severity: nasty, where: nasty, problem: nasty }],
      leftAside: [],
    });
    expect(out).not.toContain('<img');
    expect(out).not.toContain('href="javascript:');
    expect(out).toContain('class="cohorte-log__text">&lt;img src=x onerror=alert(1)&gt; [go](javascript:alert(1)) **b**</p>');
    expect(out.match(/md-strong/g)).toHaveLength(1);
    expect(out).toContain('&lt;img');
  });

  it('waits for the first answer', () => {
    expect(draw(null)).toContain('Reading the log');
  });

  it('says nothing ran yet', () => {
    const out = draw({ lines: [] });
    expect(out).toContain('Nothing ran yet');
    expect(out).not.toContain('Reading the log');
  });

  it('keeps the lines of a follow that failed, with Try again', () => {
    const out = draw(lines('text'), none, true);
    expect(out).toContain('Could not follow the log');
    expect(out).toContain('Try again');
    expect(out).toContain('&lt;img');
    expect(draw(null, none, true)).not.toContain('Reading the log');
  });

  it('is not announced line by line', () => {
    const out = draw(lines('text'));
    expect(out).not.toContain('aria-live');
    expect(out).not.toContain('role="log"');
    expect(out).toMatch(/role="region"[^>]*aria-label="Log"[^>]*tabindex="0"/i);
  });

  it('marks a shortened line and a shortened read', () => {
    const out = draw({ ...lines(), lines: [{ kind: 'text', text: 'x', cut: true }] }, { ...none, cut: true });
    expect(out).toContain('>shortened<');
    expect(out).toContain('Shortened. Cohorte has the rest.');
  });

  it('heads the runs with the total cost', () => {
    const out = draw(null, { ...none, runs: [{ id: 'r', stage: 'plan', state: 'done' }] });
    expect(out).toContain('Stages');
    expect(out).toContain('$2.10');
  });
});
