// Every text of the view is formatted (FR-1), and what stays as it is stays to the character (FR-2).
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteEpicDetail, CohortePlan, CohorteTalk as Talk, CohorteTicketDetail, CohorteTicketMore } from '../../../contract/cohorte-tickets';

const stores = vi.hoisted(() => ({ changes: {} as Record<string, unknown> }));
vi.mock('../../lib/cohorteChangesStore', () => ({
  // `subscribe`: cohorteStore listens to it.
  useCohorteChangesStore: Object.assign((select: (s: unknown) => unknown) => select(stores.changes), { subscribe: () => () => {} }),
}));
vi.mock('../../lib/cohorteLogStore', () => ({
  useCohorteLogStore: (select: (s: unknown) => unknown) => select({ log: null, start: 0, failed: false }),
  followLog: () => () => {},
  projectMoved: () => {},
  retryLog: () => {},
}));

import CohorteActivityTab from './CohorteActivityTab';
import { AskQuestions, AskReason } from './CohorteAskBlock';
import CohorteDecideTab from './CohorteDecideTab';
import CohorteQuestionTab from './CohorteQuestionTab';
import CohorteTalk from './CohorteTalk';
import CohorteEpicGoal from './CohorteEpicGoal';
import CohorteLeadAsk from './CohorteLeadAsk';
import CohortePlanTab from './CohortePlanTab';
import CohorteStageQuestion from './CohorteStageQuestion';
import { CohorteParts, CohorteText } from './CohorteText';
import CohorteTicketTab from './CohorteTicketTab';
import { choicePicks } from './cohorte-question';

const SAMPLE = '## Head\n\n**bold** and `code`\n\n| a | b |\n|---|---|\n| 1 | 2 |';
const html = renderToStaticMarkup;
const noMarks = (out: string) => {
  for (const mark of ['**', '##', '|---', '`']) expect(out).not.toContain(mark);
};

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 'T',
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
  summary: SAMPLE,
  criteria: [{ id: 'C1', text: SAMPLE }],
  contract: SAMPLE,
  surfaces: [{ key: 'core', tasks: [SAMPLE] }],
  risks: [SAMPLE],
  assumptions: [SAMPLE],
  coherence: [SAMPLE],
  questions: [SAMPLE],
};

describe('block texts', () => {
  it('formats the Ticket tab and keeps the criteria numbers', () => {
    const out = html(createElement(CohorteTicketTab, { detail: detail({ need: SAMPLE, value: SAMPLE, criteria: [SAMPLE, SAMPLE], feedback: [SAMPLE] }), now: 0 }));
    noMarks(out);
    expect(out).toContain('class="cohorte-facts__number">2</span>');
    expect(out).toContain('md-table');
  });

  it('formats the Plan tab', () => {
    noMarks(html(createElement(CohortePlanTab, { detail: detail({ plan }) })));
  });

  it("formats an epic's goal and value", () => {
    const epic: CohorteEpicDetail = { id: 'e', projectId: 'p', title: 'E', state: 's', tickets: [], left: 0, notValidated: 0, parallel: 1, actions: [], progress: { done: 0, total: 1 }, goal: SAMPLE, value: SAMPLE };
    noMarks(html(createElement(CohorteEpicGoal, { detail: epic, now: 0 })));
  });

  it("formats the lead's questions, message and choices", () => {
    noMarks(html(createElement(CohorteLeadAsk, { lead: { questions: [{ question: SAMPLE, header: '**H**', multiSelect: false, options: [{ label: '`l`', description: SAMPLE }] }] } })));
    noMarks(html(createElement(CohorteLeadAsk, { lead: { message: SAMPLE } })));
  });

  it("formats a stage's question and names the group by its element", () => {
    const out = html(
      createElement(CohorteStageQuestion, {
        id: 'q',
        question: { question: SAMPLE, header: '**H**', multiSelect: false, options: [{ label: '`l`', description: SAMPLE }] },
        index: 0,
        total: 1,
        answer: { chosen: [], words: '', ownLast: false },
        problem: null,
        locked: false,
        onChoose: () => {},
        onWords: () => {},
      }),
    );
    noMarks(out);
    expect(out).toContain('aria-labelledby="q-text"');
    expect(out).toContain('id="q-text"');
  });

  it('shows HTML as text and draws no image (FR-3)', () => {
    const out = html(createElement(CohorteText, { text: '<img src=x> ![a](http://x/y.png)' }));
    expect(out).toContain('&lt;img');
    expect(out).not.toContain('<img');
    expect(out).not.toContain('!');
  });

  it('keeps the lines of a plain text', () => {
    const out = html(createElement(CohorteText, { text: 'one  two\nthree', className: 'x' }));
    expect(out).toContain('class="cohorte-md x"');
    expect(out).toContain('one  two');
    expect(out).toContain('<br/>');
  });
});

/** A block text whose heading names it, so that a text which is not drawn fails the test too. */
const block = (name: string) => SAMPLE.replace('Head', name);
/** A one-line text of a choice or a header. */
const line = (name: string) => `**${name}** and \`code\``;
const formatted = (out: string, names: string[]) => {
  noMarks(out);
  for (const name of names) expect(out).toContain(`>${name}<`);
};

const question = (p: string) => ({
  header: line(`${p}header`),
  question: block(`${p}question`),
  multiSelect: false,
  options: [{ label: line(`${p}label`), description: block(`${p}description`) }],
});

describe('every other tab (§6)', () => {
  it('formats the read-only Question tab', () => {
    const request = { id: 'r', stage: 'build' as const, answerable: false, questions: [question('q-')] };
    const out = html(createElement(CohorteQuestionTab, { detail: detail({ ask: { kind: 'question', questions: [], answers: [], request } }), now: 0 }));
    formatted(out, ['q-header', 'q-question', 'q-label', 'q-description']);
  });

  const talk = (over: Partial<Talk>): Talk => ({ runId: 'r', projectId: 'p', title: 'T', need: block('need'), state: 'asks', questions: [], tickets: [], ...over });
  const conversation = (over: Partial<Talk>) => html(createElement(CohorteTalk, { talk: talk(over), projectName: 'P', now: 0 }));

  it("formats a conversation's need in both places, its questions and their choices", () => {
    const out = conversation({ questions: [question('t-')] });
    formatted(out, ['need', 't-header', 't-question', 't-label', 't-description']);
    expect(out.match(/>need</g)).toHaveLength(2);
  });

  it("formats the product owner's message, waiting or not", () => {
    formatted(conversation({ state: 'waits', message: block('message') }), ['message']);
    formatted(conversation({ state: 'filed', message: block('message') }), ['message']);
  });

  it('formats the Decide tab', () => {
    const more: CohorteTicketMore = {
      decide: {
        since: 1,
        points: [{ what: block('point'), needs: block('point-needs') }],
        items: [{ item: block('item'), why: block('item-why'), needs: block('item-needs') }],
        criteria: {
          total: 2,
          notProven: 1,
          proven: 1,
          unknown: 0,
          open: [{ text: block('open'), why: block('open-why') }],
          provenIds: [{ id: 'C1', text: block('proven') }],
          provenBy: [line('by')],
        },
        choices: [{ question: block('choice'), chosen: block('chosen'), why: block('choice-why') }],
        leftAside: { counts: [{ severity: 'low', n: 1 }], first: block('left') },
      },
    };
    stores.changes = { more, changes: null, reading: false, failed: false };
    const ask = { kind: 'checkpoint' as const, checkpoint: 3 as const, reason: block('reason'), since: 1, questions: [], answers: [] };
    const out = html(createElement(CohorteDecideTab, { detail: detail({ ask }) }));
    formatted(out, ['reason', 'point', 'point-needs', 'item', 'item-why', 'item-needs', 'open', 'open-why', 'proven', 'by', 'choice', 'chosen', 'choice-why', 'left']);
  });

  it("formats the Activity tab's findings and those left aside", () => {
    stores.changes = {
      more: { activity: { runs: [], findings: [{ severity: 'low', problem: block('finding') }], leftAside: [{ severity: 'low', problem: block('aside') }] } },
    };
    formatted(html(createElement(CohorteActivityTab, { detail: detail() })), ['finding', 'aside']);
    stores.changes = {};
  });
});

describe('what stays as it is (FR-2)', () => {
  const command = 'rm `x` **/*.log ## **y**';

  it('draws a permission reason to the character', () => {
    expect(html(createElement(AskReason, { kind: 'permission', text: command }))).toContain(command);
  });

  it('formats any other reason and question', () => {
    noMarks(html(createElement(AskReason, { kind: 'question', text: SAMPLE })));
    noMarks(html(createElement(AskQuestions, { ask: { kind: 'question', questions: [{ question: SAMPLE, options: ['**o**'] }], answers: [] } })));
  });
});

describe('one-line texts (FR-5, FR-8)', () => {
  it('draws parts as spans, with no link', () => {
    const out = html(createElement(CohorteParts, { text: 'run a.ts now', parts: [{ text: 'run ' }, { text: 'a.ts', code: true }, { text: ' now', strong: true, em: true }] }));
    expect(out).toContain('<code class="cohorte-part__code">a.ts</code>');
    expect(out).toContain('<strong><em> now</em></strong>');
    expect(out).not.toContain('<a');
  });

  it('falls back to the plain string', () => {
    expect(html(createElement(CohorteParts, { text: '**as is**' }))).toBe('**as is**');
  });
});

describe('the pick rule of a choice (FR-10)', () => {
  it('picks on a plain click on a link only', () => {
    expect(choicePicks({ onLink: true, modifier: false, locked: false })).toBe(true);
    expect(choicePicks({ onLink: true, modifier: true, locked: false })).toBe(false);
    expect(choicePicks({ onLink: true, modifier: false, locked: true })).toBe(false);
    // Anywhere else the label already picks: the browser does it.
    expect(choicePicks({ onLink: false, modifier: false, locked: false })).toBe(false);
  });
});
