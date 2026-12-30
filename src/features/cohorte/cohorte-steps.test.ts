// The seven steps of one line (FR-1 to FR-3).
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type {
  CohorteAsk,
  CohorteFlowLine,
  CohorteLineId,
  CohorteLineState,
  CohorteTicketAsk,
  CohorteTicketDetail,
} from '../../../contract/cohorte-tickets';
import { stepViews } from './cohorte-steps';
import CohorteSteps from './CohorteSteps';

const STEPS: CohorteLineId[] = ['ticket', 'plan', 'build', 'review', 'verify', 'ship', 'merge'];
const NOW = 1_000_000_000;

const ask = (kind: CohorteAsk, over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({ kind, questions: [], answers: [], ...over });

const flow = (states: Partial<Record<CohorteLineId, Partial<CohorteFlowLine>>> = {}): CohorteFlowLine[] =>
  STEPS.map((id) => ({ id, state: 'todo' as CohorteLineState, ...states[id] }));

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: flow(),
  actions: [],
  decisions: [],
  ...over,
});

const views = (over: Partial<CohorteTicketDetail>) => stepViews(detail(over), NOW);
const current = (over: Partial<CohorteTicketDetail>) => views(over).find((s) => s.current);
const words = (over: Partial<CohorteTicketDetail>) => current(over)?.words;

const at = (id: CohorteLineId, state: CohorteLineState, over: Partial<CohorteTicketDetail> = {}) => ({
  flow: flow({ [id]: { state } }),
  current: id,
  ...over,
});

/** The checkpoint sits right after `after` in the flow. */
function withCheckpoint(after: CohorteLineId, id: 'checkpoint1' | 'checkpoint2', state: CohorteLineState, note?: string) {
  const lines = flow(Object.fromEntries(STEPS.slice(0, STEPS.indexOf(after) + 1).map((s) => [s, { state: 'done' }])));
  lines.splice(STEPS.indexOf(after) + 1, 0, { id, state, ...(note ? { note } : {}) });
  return lines;
}

describe('the seven steps', () => {
  it('are always all seven, in order, whatever the flow holds', () => {
    expect(views({}).map((s) => s.name)).toEqual(['Ticket', 'Plan', 'Build', 'Review', 'Verify', 'Ship', 'Merge']);
    expect(views({ flow: [] })).toHaveLength(7);
    expect(views({ flow: withCheckpoint('plan', 'checkpoint1', 'done') })).toHaveLength(7);
  });

  it('folds a waiting checkpoint into the step before it, which waits', () => {
    const lines = views({ flow: withCheckpoint('plan', 'checkpoint1', 'waiting'), current: 'checkpoint1' });
    expect(lines[1]).toMatchObject({ id: 'plan', state: 'waiting', current: true });
  });

  it('changes nothing for a done checkpoint', () => {
    expect(views({ flow: withCheckpoint('plan', 'checkpoint1', 'done') })[1].state).toBe('done');
  });

  it.each(STEPS)('folds checkpoint 2 after %s', (step) => {
    const found = current({
      flow: withCheckpoint(step, 'checkpoint2', 'waiting'),
      current: 'checkpoint2',
      ask: ask('checkpoint', { checkpoint: 2, line: 'checkpoint2' }),
    });
    expect(found).toMatchObject({ id: step, state: 'waiting', words: 'checkpoint 2' });
  });

  it('marks none and makes no state up with no current', () => {
    expect(current({})).toBeUndefined();
    expect(views({}).every((s) => s.words === '')).toBe(true);
  });
});

describe('the words of the current step (first row that matches)', () => {
  it('lost wins', () => {
    expect(words(at('review', 'failed', { ask: ask('lost', { line: 'review' }) }))).toBe('lost');
  });

  it('failed, and rejected on the Ticket step', () => {
    expect(words(at('review', 'failed', { ask: ask('failed') }))).toBe('failed');
    expect(words(at('ticket', 'failed'))).toBe('rejected');
  });

  it('checkpoint N', () => {
    for (const n of [1, 2, 3] as const) expect(words(at('ship', 'waiting', { ask: ask('checkpoint', { checkpoint: n }) }))).toBe(`checkpoint ${n}`);
  });

  it.each([
    ['question', 'asks a question'],
    ['permission', 'asks for a permission'],
    ['lead', 'your reply'],
    ['validate', 'to validate'],
  ] as const)('%s reads %s', (kind, expected) => {
    expect(words(at('build', 'waiting', { ask: ask(kind) }))).toBe(expected);
  });

  it('to merge on a waiting Merge', () => {
    expect(words(at('merge', 'waiting'))).toBe('to merge');
  });

  it.each([
    ['waiting', 'waiting'],
    ['done', 'done'],
    ['todo', 'to do'],
    ['unknown', 'Not available'],
  ] as const)('%s reads %s', (state, expected) => {
    expect(words(at('build', state))).toBe(expected);
  });

  it('running, with the time since it started', () => {
    expect(words(at('build', 'running'))).toBe('running');
    expect(words({ flow: flow({ build: { state: 'running', startedAt: NOW - 402_000 } }), current: 'build' })).toBe('running 6:42');
  });
});

describe('the details of a step (FR-3)', () => {
  it('says its state, words and figure, and a folded checkpoint adds its own', () => {
    const lines = withCheckpoint('plan', 'checkpoint1', 'done', 'go');
    lines[1] = { id: 'plan', state: 'done', model: 'opus', durationMs: 252_000, costUsd: 0.62 };
    const plan = views({ flow: lines })[1];
    expect(plan.details).toBe('Plan: Done · framed by the lead · opus · 4m 12s · $0.62 · Checkpoint 1: approved · “go”');
  });

  it('does not repeat the state as a figure', () => {
    expect(views({})[2].details).toBe('Build: To do');
  });
});

describe('CohorteSteps', () => {
  const out = renderToStaticMarkup(createElement(CohorteSteps, { detail: detail(at('plan', 'waiting', { ask: ask('lead') })), now: NOW }));

  it('marks the current step and gives every step its details', () => {
    expect(out.split('<li').length - 1).toBe(7);
    expect(out.split('aria-current="step"').length - 1).toBe(1);
    expect(out).toContain('your reply');
    expect(out).toContain('title="Build: To do"');
    expect(out).toContain('<span class="sr-only">Build: To do</span>');
  });
});
