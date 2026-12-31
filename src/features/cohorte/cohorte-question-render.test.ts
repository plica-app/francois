// The Question tab (FR-11, FR-16, FR-18, SEC-4): nothing chosen at first, one group per question,
// nothing to click when only a terminal takes the answer, and never HTML or a link from a question.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteStageRequest, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { newDraft, writeWords, chooseOption } from '../../lib/cohorte-requests';
import { ticketKey, useCohorteStore } from '../../lib/cohorteStore';
import CohorteQuestionTab, { GoneNoticeBlock } from './CohorteQuestionTab';
import CohorteStageQuestion from './CohorteStageQuestion';
import CohorteBar from './CohorteBar';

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
  flow: [],
  actions: [],
  decisions: ['answer'],
  ...over,
});
const request: CohorteStageRequest = {
  id: 'r1',
  stage: 'build',
  at: 0,
  answerable: true,
  questions: [
    {
      header: 'CSV',
      question: 'Which <b>separator</b>?',
      multiSelect: false,
      options: [{ label: 'Semicolon', description: 'For Excel', recommended: true }, { label: '[c](http://x)' }],
    },
    { question: 'Which columns?', multiSelect: true, options: [{ label: 'Name' }] },
  ],
};
const ask = (over: Partial<CohorteStageRequest> = {}) =>
  ({ kind: 'question' as const, line: 'build' as const, questions: [], answers: [], request: { ...request, ...over } });
const tab = (d: CohorteTicketDetail) => renderToStaticMarkup(createElement(CohorteQuestionTab, { detail: d, now: 180_000 }));
const bar = (d: CohorteTicketDetail, at: 'question' | 'ticket' = 'question') => renderToStaticMarkup(createElement(CohorteBar, { detail: d, tab: at }));
const buttons = (markup: string) => [...markup.matchAll(/<button[^>]*>([^<]*)/g)].map((m) => m[1]);

describe('an answerable request', () => {
  const out = tab(detail({ ask: ask() }));

  it('shows the questions with nothing chosen, one group each', () => {
    expect(out).not.toContain('checked=""');
    expect(out.match(/role="group"/g)).toHaveLength(2);
    expect(out.match(/type="radio"/g)).toHaveLength(2);
    expect(out.match(/type="checkbox"/g)).toHaveLength(1);
    expect(out).toContain('1 of 2');
    expect(out).toContain('Several answers are possible');
    expect(out).toContain('recommended');
    expect(out).toContain('For Excel');
    expect(out).toContain('Or in your own words');
    expect(out).toContain('Your answer, sent as you type it');
  });

  it('shows HTML as text, and gives a link no address of its own (SEC-4)', () => {
    expect(out).not.toContain('<b>');
    expect(out).toContain('&lt;b&gt;separator&lt;');
    expect(out).not.toMatch(/href="(?!#")/);
  });

  it('says who asks and when, and what happens meanwhile', () => {
    expect(out).toContain('Asked by');
    expect(out).toContain('Build');
    expect(out).toContain('3m ago');
    expect(out).toContain('The stage waits for you. When you ship, Cohorte asks you to confirm this answer.');
    expect(tab(detail({ ask: ask({ at: undefined }) }))).not.toContain(' ago');
  });

  it('labels a question with no choices', () => {
    expect(tab(detail({ ask: ask({ questions: [{ question: 'Title?', multiSelect: false, options: [] }] }) }))).toContain('>Your own words<');
  });

  it('has a quiet terminal button on the left and a disabled Answer with its count', () => {
    const b = bar(detail({ ask: ask() }));
    expect(buttons(b)).toEqual(['Open the terminal', 'Answer']);
    expect(b).toMatch(/btn--ghost[^>]*>Open the terminal/);
    expect(b).toMatch(/btn--attention[^>]*disabled=""[^>]*>Answer/);
    expect(b).toContain('2 of 2 left');
    expect(bar(detail({ ask: ask() }), 'ticket')).not.toMatch(/disabled=""[^>]*>Answer/);
  });
});

describe('while a stage answer is being sent', () => {
  it('disables Take, Pause, Keep going and Stop now', () => {
    // A server render reads the initial state, so the draft is put there.
    const initial = useCohorteStore.getInitialState();
    const before = initial.requests;
    const actionButtons = (d: CohorteTicketDetail) =>
      [...bar(d, 'ticket').matchAll(/<button([^>]*)>(Take|Pause after this stage|Keep going|Stop now)</g)];
    const cases = [
      detail({ actions: ['take'] }),
      detail({ actions: ['pause', 'stop'] }),
      detail({ actions: ['resume', 'stop'], pending: 'pause' }),
    ];
    for (const d of cases) expect(actionButtons(d).every((m) => !m[1].includes('disabled'))).toBe(true);
    initial.requests = { [ticketKey(detail())]: { ...newDraft(request), status: 'busy' } };
    try {
      const found = cases.flatMap(actionButtons);
      expect(found.map((m) => m[2])).toEqual(['Take', 'Pause after this stage', 'Stop now', 'Keep going', 'Stop now']);
      for (const m of found) expect(m[1]).toContain('disabled=""');
    } finally {
      initial.requests = before;
    }
  });
});

describe('a read that gives no request during a send (FR-14)', () => {
  it('keeps the questions being sent', () => {
    const initial = useCohorteStore.getInitialState();
    const before = initial.requests;
    initial.requests = { [ticketKey(detail())]: { ...newDraft(request), status: 'busy' } };
    try {
      const out = tab(detail({ ask: { kind: 'question', questions: [], answers: [] } }));
      expect(out).toContain('Semicolon');
      expect(out).toContain('type="radio"');
      expect(out).not.toContain('only in a terminal');
    } finally {
      initial.requests = before;
    }
  });
});

describe('the read-only form', () => {
  it('has no input, the sentence, and the terminal as the main button', () => {
    const d = detail({ ask: ask({ answerable: false, cut: true }) });
    const out = tab(d);
    expect(out).not.toContain('<input');
    expect(out).not.toContain('<textarea');
    expect(out).toContain('Semicolon');
    expect(out).toContain('Cohorte takes this answer only in a terminal.');
    expect(out).toContain('Shortened. The rest is in Cohorte.');
    expect(buttons(bar(d))).toEqual(['Open the terminal']);
    expect(bar(d)).toMatch(/btn--attention[^>]*>Open the terminal/);
  });

  it('shows the question as before when Cohorte gave no request', () => {
    const d = detail({ ask: { kind: 'question', reason: 'Which mode?', questions: [{ question: 'Pick', options: ['Half up'] }], answers: [] } });
    const out = tab(d);
    expect(out).toContain('Which mode?');
    expect(out).toContain('Half up');
    expect(out).not.toContain('<input');
  });

  it('shows a permission with what it asks to run and no Allow or Refuse', () => {
    const d = detail({ ask: { kind: 'permission', line: 'build', reason: 'git push origin x', questions: [], answers: [] } });
    const out = tab(d);
    expect(out).toContain('An agent asks for a permission');
    expect(out).toMatch(/cohorte-ask__code">git push origin x/);
    expect(out).toContain('Cohorte takes this answer only in the terminal that runs the stage.');
    expect(buttons(out + bar(d))).toEqual(['Open the terminal']);
  });
});

describe('one question', () => {
  const q = request.questions[0];
  const render = (answer: ReturnType<typeof newDraft>['answers'][number], locked = false) =>
    renderToStaticMarkup(
      createElement(CohorteStageQuestion, { id: 'q', question: q, index: 0, total: 1, answer, problem: null, locked, onChoose: () => {}, onWords: () => {} }),
    );

  it('dims what is not used and says so', () => {
    const chosen = chooseOption(newDraft(request), 0, 0);
    expect(render(writeWords(chosen, 0, 'x').answers[0])).toContain('Not used: your words are the answer.');
    const back = chooseOption(writeWords(chosen, 0, 'x'), 0, 1);
    expect(render(back.answers[0])).toContain('Not used: the choice above is the answer.');
    expect(render(chosen.answers[0])).not.toContain('Not used');
  });

  it('is read-only while busy or sent', () => {
    const out = render(newDraft(request).answers[0], true);
    expect(out).toContain('disabled=""');
    expect(out).toContain('readonly=""');
  });
});

describe('the notice', () => {
  it('shows what was typed as text, with Dismiss', () => {
    const out = renderToStaticMarkup(
      createElement(GoneNoticeBlock, {
        notice: { message: 'gone', entries: [{ question: 'Q?', chosen: ['A'], words: '<b>w</b>' }] },
        onDismiss: () => {},
      }),
    );
    expect(out).toContain('&lt;b&gt;w&lt;/b&gt;');
    expect(out).toContain('Q?');
    expect(out).toContain('Dismiss');
    expect(out).not.toContain('<textarea');
  });
});
