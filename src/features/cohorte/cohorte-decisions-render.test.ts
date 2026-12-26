// The ask block for each ask: its buttons, its words, and one terminal hiding the other decisions.
// Rendered off the store's initial state, where no terminal has ended.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import CohorteFlow from './CohorteFlow';

// xterm needs a DOM.
vi.mock('./CohorteTerminal', () => ({ default: () => createElement('div', { className: 'cohorte-term' }) }));

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  flow: [{ id: 'ship', state: 'waiting' }],
  current: 'ship',
  actions: [],
  decisions: [],
  ...over,
});

const html = (d: CohorteTicketDetail) => renderToStaticMarkup(createElement(CohorteFlow, { detail: d, now: 0 }));
const buttons = (markup: string) => [...markup.matchAll(/<button[^>]*>([^<]*)/g)].map((m) => m[1]);

const checkpoint = { kind: 'checkpoint' as const, checkpoint: 3 as const, line: 'ship' as const, questions: [], answers: [] };

describe('the ask block', () => {
  it('lists the decisions with the line that says what a click does', () => {
    const out = html(detail({ ask: checkpoint, decisions: ['ship', 'abandon'] }));
    expect(buttons(out)).toEqual(['Ship…', 'Abandon…']);
    expect(out).toContain('Opens a terminal, where you type the decision');
  });

  it('shows a permission in the code face, with no Allow or Deny', () => {
    const out = html(detail({ ask: { kind: 'permission', line: 'ship', reason: 'git push origin x', questions: [], answers: [] }, decisions: ['answer'] }));
    expect(out).toContain('An agent asks for a permission');
    expect(out).toMatch(/cohorte-ask__code">git push origin x/);
    expect(buttons(out)).toEqual(['Open the terminal']);
  });

  it('says to answer in the other terminal and offers nothing', () => {
    const out = html(detail({ ask: { kind: 'question', line: 'ship', questions: [], answers: [] } }));
    expect(out).toContain('Answer in the terminal that runs this ticket');
    expect(buttons(out)).toEqual([]);
  });

  it('puts the decisions before the answers in one foot, and does not send the user elsewhere', () => {
    const out = html(detail({ ask: { ...checkpoint, checkpoint: 2, answers: ['correct', 'continue'] }, decisions: ['reframe', 'abandon'] }));
    expect(out).toContain('cohorte-ask__foot');
    expect(buttons(out)).toEqual(['Reframe…', 'Abandon…', 'Correct', 'Continue']);
    expect(out).toMatch(/btn--ghost[^>]*>Reframe…/);
    expect(out).not.toContain('Answer in the terminal that runs this ticket');
  });

  const filled = (markup: string) => [...markup.matchAll(/<button[^>]*btn--attention[^>]*>([^<]*)/g)].map((m) => m[1]);

  it.each([
    [1, ['approve', 'reply'], ['defer', 'abandon'], ['Reply to the lead']],
    [2, ['correct', 'continue'], ['abandon', 'reframe', 'defer'], ['Continue']],
    [3, [], ['ship', 'abandon'], ['Ship…']],
  ] as const)('fills exactly one button at checkpoint %i', (n, answers, decisions, expected) => {
    const out = html(detail({ ask: { ...checkpoint, checkpoint: n, answers: [...answers] }, decisions: [...decisions] }));
    expect(filled(out)).toEqual(expected);
  });

  it('fills the first decision of a lost run, and never Abandon', () => {
    const lost = { kind: 'lost' as const, line: 'ship' as const, questions: [], answers: [] };
    expect(filled(html(detail({ ask: lost, decisions: ['takeOver', 'abandon'] })))).toEqual(['Take over…']);
    expect(filled(html(detail({ ask: lost, decisions: ['abandon'] })))).toEqual([]);
  });

  it('follows the screen in the tree: field, decisions, answers', () => {
    const out = html(detail({ ask: { ...checkpoint, checkpoint: 2, answers: ['correct', 'continue'] }, decisions: ['defer'] }));
    const at = ['<textarea', 'Defer…', '>Correct', '>Continue'].map((part) => out.indexOf(part));
    expect(at.every((i) => i >= 0)).toBe(true);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });

  it('says once that an answer is taken in a terminal only', () => {
    const out = html(detail({ ask: { ...checkpoint, terminalOnly: true } }));
    expect(out).toContain('Cohorte takes this answer only in a terminal.');
    expect(out).not.toContain('Answer in the terminal that runs this ticket');
  });

  it('hides the decisions while the ticket has a terminal', () => {
    const out = html(
      detail({ ask: checkpoint, decisions: ['ship'], terminal: { shellId: 'sh', decision: 'ship', command: 'cohorte x', follows: false } }),
    );
    expect(out).toContain('cohorte-term');
    expect(buttons(out)).toEqual([]);
  });
});

describe('without an ask', () => {
  const merge = { flow: [{ id: 'merge' as const, state: 'waiting' as const }], current: 'merge' as const };

  it('offers Merge in the pull request block, outlined', () => {
    const out = html(detail({ ...merge, pr: { number: 2 }, decisions: ['merge'] }));
    expect(out).toContain('#2');
    expect(out).toMatch(/btn--secondary[^>]*>Merge…/);
  });

  it('keeps a terminal in the line in hand, and above the flow without one', () => {
    const terminal = { shellId: 'sh', decision: 'answer' as const, command: 'cohorte autopilot t', follows: true };
    expect(html(detail({ terminal }))).toMatch(/<li[\s\S]*cohorte-term[\s\S]*<\/li>/);
    expect(html(detail({ terminal, current: undefined }))).toMatch(/cohorte-term[\s\S]*<ol/);
  });
});
