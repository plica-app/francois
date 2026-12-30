// The Activity tab's words and figures (FR-7, FR-8, FR-11, FR-12).
import { describe, expect, it } from 'vitest';
import type { CohorteActivity, CohorteFinding, CohorteLog, CohorteRun, CohorteRunState } from '../../../contract/cohorte-tickets';
import { findingsView, holdLog, isAtEnd, kindWord, logHeading, runRow } from './cohorte-activity';

const NOW = 1_000_000_000;
const run = (over: Partial<CohorteRun> = {}): CohorteRun => ({ id: 'r', stage: 'review', state: 'done', ...over });
const log = (over: Partial<NonNullable<CohorteLog['run']>> = {}): CohorteLog => ({
  run: { id: 'r', stage: 'review', running: true, ...over },
  lines: [],
});

describe('the heading (FR-8)', () => {
  it('is Now with the elapsed time of the run it is about', () => {
    expect(logHeading(log(), [run({ startedAt: NOW - 402_000, costUsd: 0.2 })], NOW)).toEqual({
      label: 'Now · review',
      figure: '6:42',
      live: true,
    });
  });

  it('is Last with duration and cost once it stopped', () => {
    const runs = [run({ startedAt: NOW - 220_000, endedAt: NOW, costUsd: 0.48 })];
    expect(logHeading(log({ running: false }), runs, NOW)).toEqual({ label: 'Last · review', figure: '3m 40s · $0.48', live: false });
  });

  it('keeps only what is published', () => {
    expect(logHeading(log({ running: false }), [run({ costUsd: 0.48 })], NOW).figure).toBe('$0.48');
    expect(logHeading(log({ running: false }), [run()], NOW).figure).toBeNull();
    expect(logHeading(log(), [run()], NOW).figure).toBeNull();
  });

  it('is the stage alone while the run is not listed yet', () => {
    expect(logHeading(log({ id: 'new' }), [run({ startedAt: 1 })], NOW)).toEqual({ label: 'Now · review', figure: null, live: true });
  });

  it('is Now or Last alone with no stage', () => {
    expect(logHeading(log({ stage: undefined }), [], NOW).label).toBe('Now');
    expect(logHeading(log({ stage: undefined, running: false }), [], NOW).label).toBe('Last');
  });
});

describe('a run row (FR-11)', () => {
  const states: [CohorteRunState, string, string | null][] = [
    ['running', 'running', 'running'],
    ['done', 'done', 'done'],
    ['failed', 'failed', 'failed'],
    ['stopped', 'idle', 'stopped'],
    ['unknown', 'unknown', 'unknown state'],
  ];
  it.each(states)('%s has its glyph and its word', (state, glyph, word) => {
    expect(runRow(run({ state }), NOW)).toMatchObject({ glyph, word });
  });

  it('shows the elapsed time of a run in progress, and its cost only when published', () => {
    expect(runRow(run({ state: 'running', startedAt: NOW - 402_000 }), NOW).figures).toBe('6:42');
    expect(runRow(run({ state: 'running', startedAt: NOW - 402_000, costUsd: 0.2 }), NOW).figures).toBe('6:42 · $0.20');
  });

  it('leaves out every figure Cohorte does not give', () => {
    expect(runRow(run(), NOW)).toMatchObject({ figures: '', model: undefined, verdict: undefined, note: undefined });
    expect(runRow(run({ state: 'running' }), NOW).figures).toBe('');
  });

  it('gives the note of a failed or stopped run only, and the verdict of any', () => {
    for (const state of ['failed', 'stopped'] as const) expect(runRow(run({ state, note: 'n' }), NOW).note).toBe('n');
    for (const state of ['done', 'running', 'unknown'] as const) expect(runRow(run({ state, note: 'n' }), NOW).note).toBeUndefined();
    expect(runRow(run({ verdict: 'SHIP' }), NOW).verdict).toBe('SHIP');
  });
});

describe('findings (FR-12)', () => {
  const finding = (severity: string, problem = 'p'): CohorteFinding => ({ severity, problem });
  const activity = (over: Partial<CohorteActivity>): CohorteActivity => ({ runs: [], findings: [], leftAside: [], ...over });

  it('has one section per list that holds something, with its figure', () => {
    const view = findingsView(activity({ findings: [finding('MEDIUM')], leftAside: [finding('LOW'), finding('MEDIUM'), finding('LOW')] }));
    expect(view.map((s) => [s.title, s.figure, s.items.length])).toEqual([
      ['Findings', '1 medium', 1],
      ['Left aside', '2 low, 1 medium', 3],
    ]);
  });

  it('says nothing is left open when a review ended with a verdict', () => {
    const view = findingsView(activity({ runs: [run({ verdict: 'SHIP' })] }));
    expect(view).toEqual([{ title: 'Findings', figure: null, items: [], empty: 'Nothing left open' }]);
  });

  it('is absent otherwise', () => {
    expect(findingsView(activity({}))).toEqual([]);
    expect(findingsView(activity({ runs: [run()] }))).toEqual([]);
    expect(findingsView(activity({ runs: [run({ stage: 'build', verdict: 'OK' })] }))).toEqual([]);
  });
});

describe('the words of a line', () => {
  it('has no word for the agent, nor for a kind this build does not know', () => {
    expect(['text', 'unknown'].map((k) => kindWord(k as 'text'))).toEqual(['', '']);
    expect((['tool', 'info', 'error', 'you'] as const).map(kindWord)).toEqual(['tool', 'info', 'error', 'you']);
  });
});

describe('keeping the newest in view (FR-7)', () => {
  it('knows the end of the log', () => {
    expect(isAtEnd({ scrollTop: 100, clientHeight: 100, scrollHeight: 200 })).toBe(true);
    expect(isAtEnd({ scrollTop: 98, clientHeight: 100, scrollHeight: 200 })).toBe(true);
    expect(isAtEnd({ scrollTop: 50, clientHeight: 100, scrollHeight: 200 })).toBe(false);
  });

  it('holds what was on screen once scrolled up, until the end is back', () => {
    const first = { log: log(), heading: logHeading(log(), [], NOW), start: 0 };
    const next = { ...first, start: 3 };
    expect(holdLog(null, first, true)).toBeNull();
    const held = holdLog(null, first, false);
    expect(held).toBe(first);
    expect(holdLog(held, next, false)).toBe(first);
    expect(holdLog(held, next, true)).toBeNull();
  });
});
