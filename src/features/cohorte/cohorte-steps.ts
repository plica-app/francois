// The seven steps of a ticket, on one line (FR-1 to FR-3): a checkpoint is folded into the step just
// before it, the current step says its state, and every step keeps its details for the tooltip.

import type { CohorteFlowLine, CohorteLineId, CohorteLineState, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { formatStepElapsed } from '../../lib/tool-step';
import type { StateKind } from '../../ui/state-kind';
import { LINE_NAMES, lineFigure, lineGlyph, lineWords, NOT_AVAILABLE, STATE_LABELS } from './cohorte-flow';

const STEPS = ['ticket', 'plan', 'build', 'review', 'verify', 'ship', 'merge'] as const;
type StepId = (typeof STEPS)[number];

export interface StepView {
  id: StepId;
  name: string;
  state: CohorteLineState;
  current: boolean;
  lost: boolean;
  glyph: StateKind;
  /** The words of the current step; empty on the others. */
  words: string;
  /** The tooltip, also read out by a screen reader. */
  details: string;
}

const isStep = (id: CohorteLineId): id is StepId => (STEPS as readonly string[]).includes(id);

function currentWords(line: CohorteFlowLine, detail: CohorteTicketDetail, now: number): string {
  const { ask } = detail;
  if (ask?.kind === 'lost') return 'lost';
  if (line.state === 'failed') return line.id === 'ticket' ? 'rejected' : 'failed';
  if (ask?.kind === 'checkpoint' && ask.checkpoint !== undefined) return `checkpoint ${ask.checkpoint}`;
  if (ask?.kind === 'question') return 'asks a question';
  if (ask?.kind === 'permission') return 'asks for a permission';
  if (ask?.kind === 'lead') return 'your reply';
  if (ask?.kind === 'validate') return 'to validate';
  if (line.id === 'merge' && line.state === 'waiting') return 'to merge';
  if (line.state === 'running') {
    return line.startedAt !== undefined && line.endedAt === undefined ? `running ${formatStepElapsed(now - line.startedAt)}` : 'running';
  }
  return { waiting: 'waiting', done: 'done', todo: 'to do', unknown: NOT_AVAILABLE }[line.state];
}

/** Words and figure, without a dash or a repeat of the state's own name. */
function described(state: CohorteLineState, ...parts: string[]): string {
  const said = STATE_LABELS[state].toLowerCase();
  return parts.filter((p) => p !== '' && p !== '–' && p !== NOT_AVAILABLE && p.toLowerCase() !== said).join(' · ');
}

export function stepViews(detail: CohorteTicketDetail, now: number): StepView[] {
  // Each checkpoint goes with the step before it in the flow.
  const folded = new Map<StepId, CohorteFlowLine[]>();
  const holder = new Map<CohorteLineId, StepId>();
  let before: StepId = 'ticket';
  for (const line of detail.flow) {
    if (isStep(line.id)) before = line.id;
    else folded.set(before, [...(folded.get(before) ?? []), line]);
    holder.set(line.id, before);
  }
  const current = detail.current === undefined ? undefined : isStep(detail.current) ? detail.current : holder.get(detail.current);

  return STEPS.map((id) => {
    const line = detail.flow.find((l) => l.id === id) ?? { id, state: 'unknown' as const };
    const checkpoints = folded.get(id) ?? [];
    const state = checkpoints.some((c) => c.state === 'waiting') ? 'waiting' : line.state;
    const shown: CohorteFlowLine = { ...line, state };
    const isCurrent = id === current;
    const lost = isCurrent && detail.ask?.kind === 'lost';
    const words = isCurrent ? currentWords(shown, detail, now) : '';
    const own = described(state, lineWords(line, detail), lineFigure(line, detail, now));
    const extra = checkpoints.map((c) => `${LINE_NAMES[c.id]}: ${described(c.state, lineWords(c, detail), lineFigure(c, detail, now))}`);
    const details = [[`${LINE_NAMES[id]}: ${STATE_LABELS[state]}`, own].filter(Boolean).join(' · '), ...extra].join(' · ');
    return { id, name: LINE_NAMES[id], state, current: isCurrent, lost, glyph: lineGlyph(shown, detail), words, details };
  });
}
