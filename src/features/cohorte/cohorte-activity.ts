// What the Activity tab says (follow-a-ticket FR-7, FR-8, FR-11, FR-12). Pure.

import type {
  CohorteActivity,
  CohorteFinding,
  CohorteLog,
  CohorteLogLine,
  CohorteRun,
  CohorteRunState,
  CohorteTextPart,
} from '../../../contract/cohorte-tickets';
import { formatStepElapsed } from '../../lib/tool-step';
import { costText, durationText } from './cohorte-flow';

export const ACTIVITY_WORDS = {
  log: 'Log',
  reading: 'Reading the log',
  nothingRan: 'Nothing ran yet',
  failed: 'Could not follow the log',
  retry: 'Try again',
  newest: 'Newest',
  shortenedLine: 'shortened',
  stages: 'Stages',
  findings: 'Findings',
  leftAside: 'Left aside',
  nothingLeft: 'Nothing left open',
  cut: 'Shortened. Cohorte has the rest.',
};

const joined = (parts: (string | null)[]) => parts.filter((p) => p !== null).join(' · ');
const cost = (run: CohorteRun) => (run.costUsd === undefined ? null : costText(run.costUsd));
const elapsed = (run: CohorteRun, now: number) => (run.startedAt === undefined ? null : formatStepElapsed(now - run.startedAt));
const duration = (run: CohorteRun) =>
  run.startedAt === undefined || run.endedAt === undefined ? null : durationText(run.endedAt - run.startedAt);

export interface LogHeading {
  label: string;
  figure: string | null;
  /** The run is in progress: the figure is cyan. */
  live: boolean;
}

/** FR-8. The figures are those of the listed run with the log's `run.id`. */
export function logHeading(log: CohorteLog, runs: CohorteRun[], now: number): LogHeading {
  const about = log.run;
  if (!about) return { label: ACTIVITY_WORDS.log, figure: null, live: false };
  const run = runs.find((r) => r.id === about.id);
  const label = joined([about.running ? 'Now' : 'Last', about.stage || null]);
  const figure = !run ? '' : about.running ? (elapsed(run, now) ?? '') : joined([duration(run), cost(run)]);
  return { label, figure: figure || null, live: about.running };
}

export type RunGlyph = 'running' | 'done' | 'failed' | 'idle' | 'unknown';

const RUN_GLYPHS: Record<CohorteRunState, RunGlyph> = {
  running: 'running',
  done: 'done',
  failed: 'failed',
  stopped: 'idle',
  unknown: 'unknown',
};

export interface RunRow {
  glyph: RunGlyph;
  /** The state in words: a glyph never says it alone. */
  word: string;
  /** Said on the row for a run that did not end well, else to a screen reader only. */
  wordShown: boolean;
  figures: string;
  model?: string;
  verdict?: string;
  note?: string;
  noteParts?: CohorteTextPart[];
}

/** FR-11. A figure Cohorte does not give is left out. */
export function runRow(run: CohorteRun, now: number): RunRow {
  const ended = run.state === 'failed' || run.state === 'stopped';
  return {
    glyph: RUN_GLYPHS[run.state],
    word: run.state === 'unknown' ? 'unknown state' : run.state,
    wordShown: ended,
    figures: joined([run.state === 'running' ? elapsed(run, now) : duration(run), cost(run)]),
    model: run.model,
    verdict: run.verdict,
    note: ended ? run.note : undefined,
    ...(ended && run.noteParts ? { noteParts: run.noteParts } : {}),
  };
}

export interface FindingsSection {
  title: string;
  figure: string | null;
  items: CohorteFinding[];
  empty?: string;
}

/** *1 medium, 2 low*, in Cohorte's order of appearance. */
function severities(items: CohorteFinding[]): string {
  const counts = new Map<string, number>();
  for (const { severity } of items) counts.set(severity.toLowerCase(), (counts.get(severity.toLowerCase()) ?? 0) + 1);
  return [...counts].map(([word, n]) => `${n} ${word}`).join(', ');
}

/** FR-12. Cohorte empties both lists once they are fixed or merged. */
export function findingsView({ runs, findings, leftAside }: CohorteActivity): FindingsSection[] {
  const sections = [
    { title: ACTIVITY_WORDS.findings, items: findings },
    { title: ACTIVITY_WORDS.leftAside, items: leftAside },
  ]
    .filter((s) => s.items.length > 0)
    .map((s) => ({ ...s, figure: severities(s.items) }));
  if (sections.length > 0) return sections;
  const reviewed = runs.some((r) => r.stage === 'review' && r.verdict !== undefined);
  return reviewed ? [{ title: ACTIVITY_WORDS.findings, figure: null, items: [], empty: ACTIVITY_WORDS.nothingLeft }] : [];
}

/** The 48px column: the agent's words carry none, and neither does a kind this build does not know. */
export const kindWord = (kind: CohorteLogLine['kind']): string => (kind === 'text' || kind === 'unknown' ? '' : kind);

// ---------- the newest in view (FR-7) ----------

/** Within a few pixels of the bottom: zoomed pages do not land on a whole one. */
export const isAtEnd = ({ scrollTop, clientHeight, scrollHeight }: { scrollTop: number; clientHeight: number; scrollHeight: number }): boolean =>
  scrollHeight - scrollTop - clientHeight <= 4;

export interface LogView {
  log: CohorteLog;
  heading: LogHeading;
  /** The number of the first line. */
  start: number;
}

/** What stays on screen: nothing held at the end of the log, else what was there when the user left it. */
export const holdLog = (held: LogView | null, shown: LogView, atEnd: boolean): LogView | null => (atEnd ? null : (held ?? shown));
