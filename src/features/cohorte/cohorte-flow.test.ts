import { describe, expect, it } from 'vitest';
import type { CohorteFlowLine, CohorteTicketAsk, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import {
  askTitle,
  costText,
  dayText,
  durationText,
  lineFigure,
  lineGlyph,
  lineWords,
  noReasonText,
  sameAsTitle,
  ticketFacts,
  whenText,
} from './cohorte-flow';

const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const NOW = at(25, 17);

const line = (id: CohorteFlowLine['id'], state: CohorteFlowLine['state'], over: Partial<CohorteFlowLine> = {}): CohorteFlowLine => ({ id, state, ...over });

const ask = (over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({ kind: 'checkpoint', questions: [], answers: [], ...over });

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't-1',
  projectId: 'p1',
  title: 'T',
  state: 'cp1',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});

describe('figures', () => {
  it('writes durations, costs and dates as the frames do', () => {
    expect(durationText(42_000)).toBe('42s');
    expect(durationText(252_000)).toBe('4m 12s');
    expect(durationText(665_000)).toBe('11m 05s');
    expect(durationText(3_900_000)).toBe('1h 05m');
    expect(costText(0.6)).toBe('$0.60');
    expect(whenText(at(25, 9, 5), NOW)).toBe('today 09:05');
    expect(whenText(at(24, 18, 20), NOW)).toBe('yesterday 18:20');
    expect(whenText(at(21, 9, 12), NOW)).toBe('Mon 09:12');
    expect(whenText(at(2, 9, 12), NOW)).toBe('2 Dec 09:12');
    expect(whenText(new Date(2025, 0, 3, 9, 0).getTime(), NOW)).toBe('3 Jan 2025 09:00');
  });

  it('reads `–` for a step still to do and *Not available* for an unknown one', () => {
    expect(lineFigure(line('verify', 'todo'), detail(), NOW)).toBe('–');
    expect(lineFigure(line('verify', 'unknown'), detail(), NOW)).toBe('Not available');
  });

  it('a done line shows duration and cost, else when it ended, else *Not available*', () => {
    expect(lineFigure(line('plan', 'done', { durationMs: 252_000, costUsd: 0.62, endedAt: at(25, 9) }), detail(), NOW)).toBe('4m 12s · $0.62');
    expect(lineFigure(line('checkpoint1', 'done', { endedAt: at(25, 14, 2) }), detail(), NOW)).toBe('today 14:02');
    expect(lineFigure(line('build', 'done', { costUsd: 1.1 }), detail(), NOW)).toBe('$1.10');
    expect(lineFigure(line('ticket', 'done'), detail(), NOW)).toBe('Not available');
  });

  it('a waiting line says since when, only when Cohorte says it', () => {
    const d = detail({ current: 'checkpoint1', ask: ask({ since: NOW - 12 * 60_000, line: 'checkpoint1' }) });
    expect(lineFigure(line('checkpoint1', 'waiting'), d, NOW)).toBe('waiting 12m');
    expect(lineFigure(line('merge', 'waiting'), detail({ current: 'merge' }), NOW)).toBe('waiting');
  });

  it('a running line counts from the start of its run', () => {
    const running = line('review', 'running', { startedAt: NOW - 402_000, costUsd: 0.2 });
    expect(lineFigure(running, detail(), NOW)).toBe('6:42 · $0.20');
    expect(lineFigure(line('review', 'running'), detail(), NOW)).toBe('running');
  });

  it('a failed line shows its figures, else says so', () => {
    expect(lineFigure(line('review', 'failed', { durationMs: 1_320_000, costUsd: 2.5 }), detail(), NOW)).toBe('22m 00s · $2.50');
    expect(lineFigure(line('review', 'failed'), detail(), NOW)).toBe('failed');
  });
});

describe('words', () => {
  const plan = { summary: 's', criteria: [], surfaces: [{ key: 'frontend', tasks: [] }, { key: 'core', tasks: [] }], risks: [], assumptions: [], coherence: [], questions: [] };

  it('names the lead and the model once the plan is framed', () => {
    expect(lineWords(line('plan', 'done', { model: 'opus' }), detail())).toBe('framed by the lead · opus');
    expect(lineWords(line('plan', 'todo'), detail())).toBe('');
  });

  it('quotes the recorded reason on an approved checkpoint 1', () => {
    expect(lineWords(line('checkpoint1', 'done', { note: 'go' }), detail())).toBe('approved · “go”');
    expect(lineWords(line('checkpoint1', 'done'), detail())).toBe('approved');
    expect(lineWords(line('checkpoint1', 'waiting'), detail())).toBe('the plan');
  });

  it('lists the plan surfaces on build, and the question it asks', () => {
    expect(lineWords(line('build', 'todo'), detail({ plan }))).toBe('frontend · core');
    const asking = detail({ plan, ask: ask({ kind: 'question', line: 'build' }) });
    expect(lineWords(line('build', 'waiting'), asking)).toBe('frontend · core · asks a question');
  });

  it('gives review its verdict and round, and the model while it runs', () => {
    expect(lineWords(line('review', 'done', { verdict: 'SHIP', round: 2, model: 'sonnet' }), detail())).toBe('SHIP · round 2');
    expect(lineWords(line('review', 'running', { round: 1, model: 'sonnet' }), detail())).toBe('round 1 · sonnet');
  });

  it('keeps the recorded note of a failed step', () => {
    expect(lineWords(line('verify', 'failed', { note: 'two checks failed' }), detail())).toBe('two checks failed');
  });

  it('labels the checkpoints, ship and merge', () => {
    expect(lineWords(line('checkpoint2', 'waiting'), detail())).toBe('stopped');
    expect(lineWords(line('ship', 'todo'), detail())).toBe('checkpoint 3');
    expect(lineWords(line('merge', 'waiting'), detail({ pr: { number: 212, checks: 'green' } }))).toBe('PR #212 · checks green');
    expect(lineWords(line('merge', 'todo'), detail())).toBe('');
  });

  it('says a ticket is to validate, or was rejected', () => {
    expect(lineWords(line('ticket', 'waiting'), detail({ ask: ask({ kind: 'validate', line: 'ticket' }) }))).toBe('to validate');
    expect(lineWords(line('ticket', 'failed'), detail())).toBe('rejected');
  });
});

describe('the ask', () => {
  it('has one title per kind of ask', () => {
    expect(askTitle(ask({ kind: 'validate' }))).toBe('Validate this ticket');
    expect(askTitle(ask({ checkpoint: 1 }))).toBe('The plan is ready');
    expect(askTitle(ask({ checkpoint: 2 }))).toBe('Cohorte stopped and needs you');
    expect(askTitle(ask({ checkpoint: 3 }))).toBe('Ready to ship');
    expect(askTitle(ask())).toBe('Cohorte stopped and needs you');
    expect(askTitle(ask({ kind: 'lead' }))).toBe('The lead waits for your reply');
    expect(askTitle(ask({ kind: 'question' }))).toBe('A question for you');
    expect(askTitle(ask({ kind: 'permission' }))).toBe('An agent asks for a permission');
    expect(askTitle(ask({ kind: 'failed' }))).toBe('This ticket failed');
  });

  it('says what is missing when there is no reason, and that the lead message is not here', () => {
    expect(noReasonText(ask())).toEqual(['Cohorte gives no reason']);
    expect(noReasonText(ask({ reason: 'why' }))).toEqual([]);
    expect(noReasonText(ask({ kind: 'lead', reason: 'why' }))).toEqual(["The lead's message is not available here"]);
    expect(noReasonText(ask({ kind: 'lead' }))).toEqual(['Cohorte gives no reason', "The lead's message is not available here"]);
  });

  it('knows a reason that only says the title again', () => {
    expect(sameAsTitle(' the plan is ready. ', 'The plan is ready')).toBe(true);
    expect(sameAsTitle('The lead wrote the plan.', 'The plan is ready')).toBe(false);
  });
});

describe('a lost ticket', () => {
  const lost = (over: Partial<CohorteTicketAsk> = {}) => ask({ kind: 'lost', ...over });

  it('is titled after the gone process, and names the step it stopped in when known', () => {
    expect(askTitle(lost())).toBe('The process driving this ticket is gone');
    expect(noReasonText(lost({ line: 'review' }))).toEqual(['It stopped during review']);
    expect(noReasonText(lost({ line: 'checkpoint1', reason: 'closed' }))).toEqual(['It stopped during checkpoint 1']);
  });

  it('still says nobody is driving it when the step is unknown', () => {
    expect(noReasonText(lost())).toEqual(['Lost · nobody is driving it']);
  });

  it('says it on the line in hand, never that it runs', () => {
    const d = detail({ current: 'review', ask: lost({ line: 'review' }) });
    expect(lineWords(line('review', 'failed', { round: 1, model: 'sonnet' }), d)).toBe('Lost · nobody is driving it');
    expect(lineFigure(line('review', 'failed'), d, NOW)).toBe('lost');
    expect(lineWords(line('build', 'done', { model: 'sonnet' }), d)).not.toContain('Lost');
  });
});

describe('glyphs', () => {
  it('follows the state, and tells a question from an approval', () => {
    expect(lineGlyph(line('plan', 'done'), detail())).toBe('done');
    expect(lineGlyph(line('plan', 'running'), detail())).toBe('running');
    expect(lineGlyph(line('plan', 'failed'), detail())).toBe('failed');
    expect(lineGlyph(line('plan', 'todo'), detail())).toBe('pending');
    expect(lineGlyph(line('plan', 'unknown'), detail())).toBe('idle');
    expect(lineGlyph(line('build', 'waiting'), detail({ ask: ask({ kind: 'question', line: 'build' }) }))).toBe('question');
    expect(lineGlyph(line('plan', 'waiting'), detail({ ask: ask({ kind: 'lead', line: 'plan' }) }))).toBe('question');
    expect(lineGlyph(line('ship', 'waiting'), detail({ ask: ask({ line: 'ship' }) }))).toBe('approval');
  });
});

describe('facts', () => {
  it('draws only what Cohorte publishes', () => {
    expect(ticketFacts(detail(), NOW)).toEqual([]);
    const all = detail({
      requester: 'Claire',
      key: 'CLI-88',
      dependsOn: ['a', 'b'],
      worktree: '../wt/x',
      rounds: 0,
      costUsd: 3.4,
      createdAt: at(25, 14, 5),
      updatedAt: at(24, 16, 52),
    });
    expect(ticketFacts(all, NOW).map((f) => [f.label, f.value])).toEqual([
      ['Tracker', 'CLI-88'],
      ['Asked by', 'Claire'],
      ['Written', 'today'],
      ['Updated', 'yesterday'],
      ['Depends on', 'a, b'],
      ['Worktree', '../wt/x'],
      ['Rounds', '0'],
      ['Cost', '$3.40'],
    ]);
  });

  it('names a dependency by its key when it has one', () => {
    const facts = ticketFacts(detail({ dependsOn: ['a', 'b'] }), NOW, (id) => (id === 'a' ? 'AGD-44' : id));
    expect(facts).toEqual([{ label: 'Depends on', value: 'AGD-44, b' }]);
  });

  it('names a pull request known only by the ticket with its number alone', () => {
    expect(ticketFacts(detail({ pr: { number: 7 } }), NOW)).toEqual([{ label: 'Pull request', value: '#7' }]);
  });

  it('writes a day, never an hour', () => {
    expect(dayText(at(25, 1), NOW)).toBe('today');
    expect(dayText(at(24, 23), NOW)).toBe('yesterday');
    expect(dayText(at(21, 12), NOW)).toBe('Monday');
    expect(dayText(at(2, 12), NOW)).toBe('2 Dec');
    expect(dayText(new Date(2025, 0, 3, 12).getTime(), NOW)).toBe('3 Jan 2025');
  });
});
