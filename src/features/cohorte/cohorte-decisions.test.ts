// What shows for each ask, and the closing rules of the ticket's terminal (FR-6 to FR-12, §8).
import { describe, expect, it } from 'vitest';
import type { CohorteAsk, CohorteDecision, CohorteTerminal, CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import {
  answeredElsewhere,
  asksBeforeClosing,
  countsAsTyped,
  decisionButtons,
  escapeCloses,
  footLine,
  isLive,
  keepOpen,
  leavesTerminal,
  rowLineHeight,
  showsDecisionBox,
  terminalRows,
} from './cohorte-decisions';
import component from './CohorteTerminal.tsx?raw';

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});
const terminal = (over: Partial<CohorteTerminal> = {}): CohorteTerminal => ({
  shellId: 'sh',
  decision: 'ship',
  command: 'cohorte checkpoint t approve --detach',
  follows: false,
  ...over,
});
const ask = (kind: CohorteAsk) => ({ kind, questions: [], answers: [] });

describe('decision buttons', () => {
  it('labels each decision, in the core order', () => {
    const all: CohorteDecision[] = ['answer', 'validate', 'reject', 'ship', 'merge', 'defer', 'reframe', 'abandon', 'takeOver'];
    expect(decisionButtons(all, 'attention').map((b) => b.label)).toEqual([
      'Open the terminal',
      'Validate…',
      'Reject…',
      'Ship…',
      'Merge…',
      'Defer…',
      'Reframe…',
      'Abandon…',
      'Take over…',
    ]);
  });

  it('fills the first one violet in an ask, outlines it in the neutral block, keeps the others quiet', () => {
    expect(decisionButtons(['ship', 'abandon'], 'attention').map((b) => b.variant)).toEqual(['attention', 'ghost']);
    expect(decisionButtons(['merge'], 'neutral').map((b) => b.variant)).toEqual(['secondary']);
  });

  it('keeps every decision quiet beside an answer, and never fills Abandon', () => {
    expect(decisionButtons(['defer', 'abandon'], 'quiet').map((b) => b.variant)).toEqual(['ghost', 'ghost']);
    expect(decisionButtons(['abandon'], 'attention').map((b) => b.variant)).toEqual(['ghost']);
  });
});

describe('answered elsewhere (FR-12)', () => {
  it.each(['question', 'permission', 'checkpoint'] as const)('says so for a %s with nothing to choose', (kind) => {
    expect(answeredElsewhere(detail({ ask: ask(kind) }))).toBe(true);
    expect(answeredElsewhere(detail({ ask: ask(kind), decisions: ['answer'] }))).toBe(false);
    expect(answeredElsewhere(detail({ ask: ask(kind), terminal: terminal() }))).toBe(false);
  });

  it.each(['validate', 'lead', 'failed', 'lost'] as const)('stays silent for %s', (kind) => {
    expect(answeredElsewhere(detail({ ask: ask(kind) }))).toBe(false);
  });

  it('stays silent when the ask can be answered from here', () => {
    expect(answeredElsewhere(detail({ ask: { ...ask('checkpoint'), answers: ['correct'] } }))).toBe(false);
  });

  it('stays silent where the ask already says it is taken in a terminal only', () => {
    expect(answeredElsewhere(detail({ ask: { ...ask('checkpoint'), terminalOnly: true } }))).toBe(false);
  });

  it('stays silent with no ask', () => {
    expect(answeredElsewhere(detail())).toBe(false);
  });
});

describe('the box outside an ask and the pull request block (FR-10)', () => {
  it('is shown for a refusal alone: no ask, no decision, no terminal', () => {
    expect(showsDecisionBox(detail(), 'This decision is not possible now.', false)).toBe(true);
  });

  it('is shown for a decision or a terminal, else not', () => {
    expect(showsDecisionBox(detail({ decisions: ['ship'] }), null, false)).toBe(true);
    expect(showsDecisionBox(detail({ terminal: terminal() }), null, false)).toBe(true);
    expect(showsDecisionBox(detail(), null, false)).toBe(false);
  });

  it('leaves it to the ask or the pull request block', () => {
    expect(showsDecisionBox(detail({ ask: ask('validate') }), 'no', false)).toBe(false);
    expect(showsDecisionBox(detail(), 'no', true)).toBe(false);
  });
});

describe('the keyboard around the terminal', () => {
  const key = (over: Partial<Parameters<typeof leavesTerminal>[0]> = {}) => ({
    key: 'Tab',
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    ...over,
  });

  it('lets Tab and Shift+Tab leave an ended terminal only', () => {
    expect(leavesTerminal(key(), true)).toBe(true); // Shift is not looked at
    expect(leavesTerminal(key(), false)).toBe(false);
    expect(leavesTerminal(key({ key: 'a' }), true)).toBe(false);
    expect(leavesTerminal(key({ ctrlKey: true }), true)).toBe(false);
  });

  it('gives the focus back to the terminal on Keep it open', () => {
    const order: string[] = [];
    keepOpen(() => order.push('dismiss'), { focus: () => order.push('focus') });
    expect(order).toEqual(['dismiss', 'focus']);
  });

  it('is wired into the component', () => {
    expect(component).toMatch(/if \(leavesTerminal\(e, .*\.ended \?\? false\)\) return false;/);
    expect(component).toContain('onClick={() => keepOpen(() => setAsking(false), termRef.current)}');
    expect(component).toContain('useStore((s) => s.theme)');
  });
});

describe('the terminal rules (FR-8)', () => {
  it('hides the other decisions while the terminal is live, and shows them once it ended', () => {
    expect(isLive(undefined, false)).toBe(false);
    expect(isLive(terminal(), false)).toBe(true);
    expect(isLive(terminal(), true)).toBe(false);
  });

  it('counts an unknown terminal (window reload) as typed', () => {
    expect(countsAsTyped(terminal(), undefined)).toBe(true);
    expect(countsAsTyped(terminal(), false)).toBe(false);
  });

  it('counts an answer that runs the ticket as typed from its opening', () => {
    const answer = terminal({ decision: 'answer' });
    expect(countsAsTyped(answer, false)).toBe(true);
    expect(countsAsTyped({ ...answer, follows: true }, false)).toBe(false);
    expect(escapeCloses(answer, false)).toBe(false);
    expect(asksBeforeClosing(answer, false, false)).toBe(true);
  });

  it('lets Escape close only while nothing was typed', () => {
    expect(escapeCloses(terminal(), false)).toBe(true);
    expect(escapeCloses(terminal(), true)).toBe(false);
    expect(escapeCloses(terminal({ follows: true }), true)).toBe(false);
  });

  it('asks before closing only when typed, running and not following', () => {
    expect(asksBeforeClosing(terminal(), false, false)).toBe(false);
    expect(asksBeforeClosing(terminal(), true, false)).toBe(true);
    expect(asksBeforeClosing(terminal(), true, true)).toBe(false);
    expect(asksBeforeClosing(terminal({ follows: true }), true, false)).toBe(false);
  });

  it('writes the line under the terminal', () => {
    expect(footLine(terminal(), false, false)).toBe('Esc closes the terminal and changes nothing');
    expect(footLine(terminal(), true, false)).toBe('What runs here stops if you close this terminal or quit Francois');
    expect(footLine(terminal(), true, true)).toBe('Cohorte has finished');
    expect(footLine(terminal(), false, true)).toBe('Cohorte has finished');
    expect(footLine(terminal({ follows: true }), true, false)).toBeNull();
  });

  it('gives an answer 16 rows, a reframe 10, every other decision 6', () => {
    expect(terminalRows(terminal({ decision: 'answer' }))).toBe(16);
    expect(terminalRows(terminal({ decision: 'reframe' }))).toBe(10);
    expect(terminalRows(terminal())).toBe(6);
  });
});

describe('the 22px row (frame 87)', () => {
  // xterm: device cell = floor(ceil(measured × dpr) × lineHeight); css = round(rows × cell / dpr) / rows.
  const drawn = (measured: number, dpr: number, lineHeight: number, rows: number) =>
    Math.round((Math.floor(Math.ceil(measured * dpr) * lineHeight) * rows) / dpr) / rows;
  const fix = (measured: number, dpr: number, rows: number) =>
    rowLineHeight(drawn(measured, dpr, 1, rows) * rows, rows, dpr)!;

  it('draws 22px from the measured cell, at any pixel ratio', () => {
    for (const dpr of [1, 1.25, 1.5, 2, 3]) {
      for (const measured of [14, 15.5, 16, 16.25, 17]) {
        for (const rows of [6, 10, 16]) {
          const row = drawn(measured, dpr, fix(measured, dpr, rows), rows);
          expect(Math.abs(row - 22)).toBeLessThanOrEqual(0.5);
        }
      }
    }
  });

  it('never goes under the line height xterm accepts', () => {
    expect(rowLineHeight(180, 6, 1)).toBe(1);
  });

  it('gives nothing while the terminal cannot be measured', () => {
    expect(rowLineHeight(0, 6, 2)).toBeNull();
  });
});
