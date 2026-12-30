// What each ask offers, across the tab that holds it and the bar: its buttons, its words, and one
// terminal hiding the other decisions. Rendered off the store's initial state, where no terminal has ended.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { askTab } from '../../lib/cohorte-tabs';
import CohorteBar from './CohorteBar';
import CohortePlanTab from './CohortePlanTab';
import CohorteQuestionTab from './CohorteQuestionTab';
import CohorteTicketTab from './CohorteTicketTab';

// xterm needs a DOM.
vi.mock('./CohorteTerminal', () => ({ default: () => createElement('div', { className: 'cohorte-term' }) }));

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [{ id: 'ship', state: 'waiting' }],
  current: 'ship',
  actions: [],
  decisions: [],
  ...over,
});

const bar = (d: CohorteTicketDetail) => renderToStaticMarkup(createElement(CohorteBar, { detail: d, tab: askTab(d.ask) ?? 'ticket' }));
const content = (d: CohorteTicketDetail) =>
  renderToStaticMarkup(
    askTab(d.ask) === 'plan'
      ? createElement(CohortePlanTab, { detail: d })
      : createElement(askTab(d.ask) === 'question' ? CohorteQuestionTab : CohorteTicketTab, { detail: d, now: 0 }),
  );
const page = (d: CohorteTicketDetail) => content(d) + bar(d);
const buttons = (markup: string) => [...markup.matchAll(/<button[^>]*>([^<]*)/g)].map((m) => m[1]);
const filled = (markup: string) => [...markup.matchAll(/<button[^>]*btn--attention[^>]*>([^<]*)/g)].map((m) => m[1]);

const checkpoint = { kind: 'checkpoint' as const, checkpoint: 3 as const, line: 'ship' as const, questions: [], answers: [] };

describe('the ask', () => {
  it('lists the decisions, the main one last on the right, with no line about a terminal', () => {
    const out = page(detail({ ask: checkpoint, decisions: ['ship', 'correct', 'abandon'] }));
    expect(buttons(out)).toEqual(['Abandon…', 'Correct…', 'Ship…']);
    expect(out).not.toContain('Opens a terminal');
    expect(out).not.toContain('<textarea');
    expect(out).not.toContain('⌘⏎');
    expect(out).toMatch(/btn--secondary[^>]*>Correct…/);
  });

  it('marks the plan field as optional to approve', () => {
    const out = content(detail({ ask: { ...checkpoint, checkpoint: 1, line: 'plan', answers: ['reply', 'approve'] } }));
    expect(out).toContain('optional to approve');
  });

  it('shows a permission in the code face, with no Allow or Deny', () => {
    const out = page(detail({ ask: { kind: 'permission', line: 'ship', reason: 'git push origin x', questions: [], answers: [] }, decisions: ['answer'] }));
    expect(out).toContain('An agent asks for a permission');
    expect(out).toMatch(/cohorte-ask__code">git push origin x/);
    expect(buttons(out)).toEqual(['Open the terminal']);
  });

  it('says to answer in the other terminal and offers nothing', () => {
    const d = detail({ ask: { kind: 'question', line: 'ship', questions: [], answers: [] } });
    expect(content(d)).toContain('Answer in the terminal that runs this ticket');
    expect(bar(d)).toBe('');
  });

  it('puts the quiet decisions before the answers, and does not send the user elsewhere', () => {
    const out = page(detail({ ask: { ...checkpoint, checkpoint: 2, answers: ['correct', 'continue'] }, decisions: ['reframe', 'abandon'] }));
    expect(buttons(out)).toEqual(['Reframe…', 'Abandon…', 'Correct', 'Continue']);
    expect(out).toMatch(/btn--ghost[^>]*>Reframe…/);
    expect(out).not.toContain('Answer in the terminal that runs this ticket');
  });

  it.each([
    [1, ['approve', 'reply'], ['defer', 'abandon'], ['Reply to the lead']],
    [2, ['correct', 'continue'], ['abandon', 'reframe', 'defer'], ['Continue']],
    [3, [], ['ship', 'correct', 'abandon'], ['Ship…']],
  ] as const)('fills exactly one button at checkpoint %i', (n, answers, decisions, expected) => {
    const out = page(detail({ ask: { ...checkpoint, checkpoint: n, answers: [...answers] }, decisions: [...decisions] }));
    expect(filled(out)).toEqual(expected);
  });

  it('fills the first decision of a lost run, and never Abandon', () => {
    const lost = { kind: 'lost' as const, line: 'ship' as const, questions: [], answers: [] };
    expect(filled(page(detail({ ask: lost, decisions: ['takeOver', 'abandon'] })))).toEqual(['Take over…']);
    expect(filled(page(detail({ ask: lost, decisions: ['abandon'] })))).toEqual([]);
  });

  it('follows the screen in the tree: field, decisions, answers', () => {
    const out = page(detail({ ask: { ...checkpoint, checkpoint: 2, answers: ['correct', 'continue'] }, decisions: ['defer'] }));
    const at = ['<textarea', 'Defer…', '>Correct', '>Continue'].map((part) => out.indexOf(part));
    expect(at.every((i) => i >= 0)).toBe(true);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });

  it('keeps the answers clickable on a blank field (FR-11)', () => {
    const out = bar(detail({ ask: { ...checkpoint, checkpoint: 2, answers: ['correct', 'continue'] } }));
    expect(out).not.toContain('disabled');
  });

  it('says once that an answer is taken in a terminal only', () => {
    const out = page(detail({ ask: { ...checkpoint, terminalOnly: true } }));
    expect(out.split('Cohorte takes this answer only in a terminal.').length - 1).toBe(1);
    expect(out).not.toContain('Answer in the terminal that runs this ticket');
  });

  it('hides the decisions while the ticket has a terminal, which sits above the buttons', () => {
    const out = bar(
      detail({ ask: checkpoint, decisions: ['ship'], actions: ['stop'], terminal: { shellId: 'sh', decision: 'ship', command: 'cohorte x', follows: false } }),
    );
    expect(buttons(out)).toEqual(['Stop now']);
    expect(out.indexOf('cohorte-term')).toBeLessThan(out.indexOf('Stop now'));
  });
});

describe('without an ask', () => {
  const merge = { flow: [{ id: 'merge' as const, state: 'waiting' as const }], current: 'merge' as const };

  it('offers Merge in the bar, outlined, and the pull request in the record', () => {
    const d = detail({ ...merge, pr: { number: 2 }, decisions: ['merge'] });
    expect(content(d)).toContain('#2');
    expect(bar(d)).toMatch(/btn--secondary[^>]*>Merge…/);
  });

  it('keeps a terminal in the bar', () => {
    const terminal = { shellId: 'sh', decision: 'answer' as const, command: 'cohorte autopilot t', follows: true };
    expect(bar(detail({ terminal }))).toContain('cohorte-term');
  });

  it('has no bar with nothing to offer or to say', () => {
    expect(bar(detail())).toBe('');
  });
});

describe('the actions in the bar', () => {
  it.each([
    [['take'], ['Take']],
    [['pause', 'stop'], ['Pause after this stage', 'Stop now']],
    [['resume', 'stop'], ['Keep going', 'Stop now']],
  ] as const)('offers %j, none of them filled', (actions, labels) => {
    const d = detail({ actions: [...actions], ...(actions[0] === 'resume' ? { pending: 'pause' as const } : {}) });
    const out = bar(d);
    expect(buttons(out)).toEqual(labels);
    expect(filled(out)).toEqual([]);
    expect(out).not.toContain('btn--primary');
  });

  it('keeps the actions before the answers, so the filled one is last', () => {
    const d = detail({ actions: ['stop'], ask: { ...checkpoint, checkpoint: 2, answers: ['continue'] } });
    expect(buttons(bar(d))).toEqual(['Stop now', 'Continue']);
  });

  it('keeps the focus holder while stopping, in a row hidden from view (C7)', () => {
    const out = bar(detail({ pending: 'stop' }));
    expect(out).toContain('Stopping…');
    expect(out).toContain('<div class="cohorte-actions" tabindex="-1"></div>');
    expect(out).toContain('cohorte-bar__row cohorte-bar__row--empty');
  });

  it('shows the row when the empty focus holder sits beside a button', () => {
    const out = bar(detail({ pending: 'stop', ask: { ...checkpoint, checkpoint: 2, answers: ['continue'] } }));
    expect(out).toContain('cohorte-actions');
    expect(out).not.toContain('cohorte-bar__row--empty');
  });

  it('says why nothing is offered', () => {
    expect(bar(detail({ state: 'discussion' }))).toContain('Still in discussion');
  });
});
