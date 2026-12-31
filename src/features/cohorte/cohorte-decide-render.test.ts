// The Decide tab as drawn (SEC-1, FR-12): a job name or an error is text, never HTML.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteTicketDetail, CohorteTicketMore } from '../../../contract/cohorte-tickets';

const store = vi.hoisted(() => ({ state: {} as Record<string, unknown> }));
vi.mock('../../lib/cohorteChangesStore', () => ({
  // `subscribe`: cohorteStore, imported by the answer field, listens to it.
  useCohorteChangesStore: Object.assign((select: (s: unknown) => unknown) => select(store.state), { subscribe: () => () => {} }),
}));

import CohorteDecideTab from './CohorteDecideTab';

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
};
const nasty = '<img src=x onerror=alert(1)> [go](javascript:alert(1)) **b**';
const draw = (more: CohorteTicketMore, changes: CohorteTicketMore['changes'] | null = null) => {
  store.state = { more, changes, reading: false, failed: false };
  return renderToStaticMarkup(createElement(CohorteDecideTab, { detail }));
};
const criteria = { total: 1, notProven: 1, proven: 0, unknown: 0, open: [{ text: nasty }], provenIds: [], provenBy: [] };

describe('the Decide tab', () => {
  it('draws job names and errors as they are, formats points, and runs no HTML or script link', () => {
    const out = draw({
      red: { pr: 1, failed: [{ name: nasty, errors: [nasty] }], other: [{ name: nasty, conclusion: nasty }], repair: 'off', note: nasty },
      decide: { points: [{ what: nasty, needs: nasty }], items: [], criteria, choices: [] },
    });
    expect(out).not.toContain('<img');
    expect(out).not.toContain('href="javascript:');
    expect(out).toContain('**b**');
    expect(out).toContain('md-strong');
    expect(out).toContain('&lt;img');
  });

  it('has no Proven section when nothing is proven', () => {
    const out = draw({ decide: { points: [], items: [], criteria, choices: [] } });
    expect(out).toContain('Not proven');
    expect(out).not.toMatch(/>Proven</);
  });

  it('says a missing need', () => {
    const out = draw({ decide: { points: [], items: [{ item: 'x' }], criteria: { ...criteria, total: 0, notProven: 0, open: [] }, choices: [] } });
    expect(out).toContain('Cohorte does not say what it needs.');
  });

  it('names the focusable errors with a role that takes a label', () => {
    const out = draw({ red: { pr: 1, failed: [{ name: 'lint', errors: ['x'] }], other: [], repair: 'off' } });
    expect(out).toMatch(/<pre[^>]*role="group"[^>]*aria-label="Errors of lint"/);
  });

  it('draws the files left out under the parts', () => {
    const out = draw({}, { files: 3, more: 2, groups: [{ name: 'core', additions: 1, deletions: 0, files: [] }] });
    expect(out.indexOf('and 2 more files')).toBeGreaterThan(out.indexOf('>core<'));
  });

  it('draws nothing beyond the reason for an ask with no read', () => {
    expect(draw({})).not.toContain('cohorte-section');
  });
});
