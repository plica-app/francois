// The two tabs of a ticket (FR-16, FR-17, SEC-2): what is not published is absent, and nothing in the
// notes is ever HTML.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CohortePlan, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import CohortePlanTab from './CohortePlanTab';
import CohorteTicketTab from './CohorteTicketTab';

const NOW = new Date(2026, 11, 25, 17).getTime();

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 'Remind patients',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});
const plan: CohortePlan = {
  summary: 'Send a reminder.',
  criteria: [{ id: 'C1', text: 'It goes out' }],
  contract: 'contract/x.ts',
  surfaces: [{ key: 'core', tasks: ['Schedule'] }],
  risks: ['A limit'],
  assumptions: ['An address'],
  coherence: ['A clash'],
  questions: ['A second one?'],
};

const ticket = (d: CohorteTicketDetail) => renderToStaticMarkup(createElement(CohorteTicketTab, { detail: d, now: NOW }));
const planTab = (d: CohorteTicketDetail) => renderToStaticMarkup(createElement(CohortePlanTab, { detail: d }));
const inOrder = (html: string, parts: string[]) => {
  const at = parts.map((p) => html.indexOf(p));
  expect(at.every((i) => i >= 0)).toBe(true);
  expect(at).toEqual([...at].sort((a, b) => a - b));
};

describe('the Ticket tab', () => {
  it('draws nothing in place of what is not published', () => {
    const out = ticket(detail());
    for (const word of ['Need', 'Value', 'criteria', 'Notes', 'feedback', 'Record', 'Not available', '<dt']) expect(out).not.toContain(word);
  });

  it('shows need, value, criteria, notes, feedback, then the record', () => {
    const out = ticket(
      detail({
        need: 'the need',
        value: 'the value',
        criteria: ['first', 'second'],
        notes: '## Where\n\n- room 2',
        notesCut: true,
        feedback: ['more slots'],
        key: 'AGD-58',
        requester: 'Claire',
        priority: 'high',
        size: 'S',
        createdAt: new Date(2026, 11, 21, 12).getTime(),
        pr: { number: 214, state: 'OPEN', checks: 'green' },
        dependsOn: ['a'],
        worktree: '../wt/x',
        rounds: 2,
        costUsd: 3.4,
      }),
    );
    inOrder(out, ['Need', 'Value', 'Acceptance criteria', 'Notes', 'Your feedback', 'Record']);
    inOrder(out, ['Tracker', 'Asked by', 'Priority', 'Size', 'Written', 'Pull request', 'Depends on', 'Worktree', 'Rounds', 'Cost']);
    expect(out).toContain('#214 · OPEN · checks green');
    expect(out).toContain('Monday');
    expect(out).toContain('class="md-heading md-heading--h2"');
    expect(out).toContain('Shortened. The rest is in Cohorte.');
    expect(out).not.toContain('Updated');
  });

  it('runs no HTML, image or script link from the notes (SEC-2)', () => {
    const out = ticket(detail({ notes: '<img src=x onerror=alert(1)>\n\n![a](http://x/y.png)\n\n[go](javascript:alert(1))' }));
    expect(out).not.toContain('<img');
    expect(out).not.toContain('href="javascript:');
    expect(out).toContain('&lt;img');
  });

  it('formats need and feedback, and shows their HTML as text', () => {
    const out = ticket(detail({ need: '**bold** <b>x', feedback: ['# head'] }));
    expect(out).toContain('<strong class="md-strong">');
    expect(out).toContain('&lt;b&gt;x');
    expect(out).toContain('md-heading--h1');
    expect(out).not.toContain('**bold**');
    expect(out).not.toContain('# head');
  });

  it('draws an ask that is not about the plan at the top, with its field and no button', () => {
    const out = ticket(
      detail({ need: 'the need', ask: { kind: 'checkpoint', checkpoint: 2, questions: [], answers: ['correct', 'continue'] } }),
    );
    inOrder(out, ['Cohorte stopped and needs you', '<textarea', 'Need']);
    expect(out).not.toContain('<button');
  });

  it('leaves a plan ask to the Plan tab', () => {
    const out = ticket(detail({ ask: { kind: 'lead', questions: [], answers: ['reply'] } }));
    expect(out).not.toContain('<textarea');
    expect(out).not.toContain('The lead waits');
  });
});

describe('the Plan tab', () => {
  const cp1 = { kind: 'checkpoint' as const, checkpoint: 1 as const, reason: 'The lead wrote the plan.', questions: [], answers: ['reply' as const, 'approve' as const] };

  it('heads checkpoint 1, then the plan, then Your words, then what is beside', () => {
    const out = planTab(detail({ plan, ask: cp1 }));
    inOrder(out, [
      'The plan is ready',
      'Send a reminder.',
      'Criteria',
      'Tasks · core',
      'Contract',
      'Points that clash',
      '>Your words<',
      '<textarea',
      'Open questions',
      'Risks',
      'Taken for granted',
    ]);
    expect(out).toContain('Relayed as your words');
    expect(out).not.toContain('attention-block');
  });

  it('shows the reason only when it differs from the title', () => {
    expect(planTab(detail({ plan, ask: cp1 }))).toContain('>The lead wrote the plan.</span>');
    expect(planTab(detail({ plan, ask: { ...cp1, reason: 'The plan is ready.' } }))).not.toContain('>The plan is ready.<');
  });

  it('says the plan is not available at checkpoint 1 without one', () => {
    expect(planTab(detail({ ask: cp1 }))).toContain('The plan is not available');
  });

  it('puts what the lead asks first, then the field, then the plan', () => {
    const out = planTab(detail({ plan, ask: { kind: 'lead', questions: [], answers: ['reply'], lead: { message: 'Which one?' } } }));
    inOrder(out, ['The lead waits for your reply', 'Which one?', '<textarea', 'Send a reminder.']);
  });

  it('shows the plan alone, with no field, when nothing is asked', () => {
    const out = planTab(detail({ plan }));
    expect(out).toContain('Send a reminder.');
    expect(out).not.toContain('<textarea');
    expect(out).not.toContain('The plan is ready');
  });
});
