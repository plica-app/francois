// Demo ticket terminals: a scripted command that asks and waits for typing. Imported only by
// demo.ts, so it is dropped from a normal build with the rest of the fake fleet.

import type { CohorteDecideResponse, CohorteDecision, CohorteTerminal } from '../../contract/cohorte-tickets';
import type { ShellEvent, ShellOwner } from '../../contract/shell-terminal';
import { cohorteDemoPrompt } from './cohorte-confirm-demo';
import { cohorteDetail } from './cohorte-fixtures';

interface Demo {
  projectId: string;
  ticketId: string;
  terminal: CohorteTerminal;
  output: string;
  line: string;
  exitCode?: number;
}

const demos = new Map<string, Demo>();
let seq = 0;

const COMMANDS: Record<CohorteDecision, (id: string) => string> = {
  validate: (id) => `ticket move ${id} backlog`,
  reject: (id) => `ticket move ${id} rejected`,
  ship: (id) => `checkpoint ${id} approve --detach`,
  correct: (id) => `checkpoint ${id} correct --detach`,
  merge: (id) => `merge ${id} --detach`,
  defer: (id) => `checkpoint ${id} defer --detach`,
  reframe: (id) => `checkpoint ${id} reframe --detach`,
  abandon: (id) => `checkpoint ${id} abandon`,
  takeOver: (id) => `take-over ${id}`,
  answer: (id) => `autopilot ${id}`,
  approve: (id) => `checkpoint ${id} approve --detach`,
};

const prompt = (decision: CohorteDecision, ticketId: string, title: string) =>
  decision === 'answer'
    ? `? (build) What should ${ticketId} do?\r\n  1  Go on\r\n  2  your own words\r\nYour answer: `
    : `${COMMANDS[decision](ticketId)}\r\n${cohorteDemoPrompt(decision, ticketId, title)}`;

const of = (projectId: string, ticketId: string) => [...demos.values()].find((d) => d.projectId === projectId && d.ticketId === ticketId);

export function cohorteDemoTerminal(projectId: string, ticketId: string): CohorteTerminal | undefined {
  return of(projectId, ticketId)?.terminal;
}

export function cohorteDemoDecide(projectId: string, ticketId: string, decision: CohorteDecision): CohorteDecideResponse {
  const running = of(projectId, ticketId);
  if (running && running.exitCode === undefined) return { ok: true, data: running.terminal };
  const detail = cohorteDetail(projectId, ticketId);
  if (!detail.ok || !detail.data.decisions.includes(decision)) {
    return { ok: false, error: { code: 'INVALID_INPUT', message: 'This decision is not possible now.' } };
  }
  if (running) demos.delete(running.terminal.shellId);
  seq += 1;
  const terminal: CohorteTerminal = {
    shellId: `demo-cohorte-${seq}`,
    decision,
    command: `cohorte ${COMMANDS[decision](ticketId)}`,
    follows: false,
  };
  demos.set(terminal.shellId, { projectId, ticketId, terminal, output: prompt(decision, ticketId, detail.data.title), line: '' });
  return { ok: true, data: terminal };
}

/** One keystroke or paste: echoed, and judged on Enter. Nothing but `yes` confirms. */
function type(demo: Demo, data: string, emit: (e: ShellEvent) => void): void {
  const owner: ShellOwner = { kind: 'cohorte', projectId: demo.projectId, ticketId: demo.ticketId };
  const { shellId, decision } = demo.terminal;
  const say = (text: string) => {
    demo.output += text;
    emit({ type: 'shell.data', shellId, owner, data: text, end: demo.output.length });
  };
  const exit = (exitCode: number) => {
    demo.exitCode = exitCode;
    emit({ type: 'shell.exit', shellId, owner, exitCode });
  };
  for (const char of data) {
    if (demo.exitCode !== undefined) return;
    if (char === '\r') {
      const done = decision === 'answer' ? demo.line !== '' : demo.line === 'yes';
      say(`\r\n${done ? 'Confirmed.' : 'Nothing was confirmed.'}\r\n`);
      exit(done ? 0 : 1);
    } else if (char === '\x03') {
      say('^C\r\n');
      exit(130);
    } else if (char === '\x7f') {
      if (demo.line === '') continue;
      demo.line = demo.line.slice(0, -1);
      say('\b \b');
    } else if (char >= ' ') {
      demo.line += char;
      say(char);
    }
  }
}

/** The `shell_*` commands that concern a ticket's terminal; `undefined` for any other shell. */
export function cohorteDemoShell(cmd: string, args: Record<string, unknown> | undefined, emit: (e: ShellEvent) => void): unknown {
  if (!cmd.startsWith('shell_')) return undefined;
  const owner = args?.owner as ShellOwner | undefined;
  const demo = demos.get(String(args?.shellId ?? ''));
  if (!demo) {
    return owner?.kind === 'cohorte' ? { ok: false, error: { code: 'SHELL_NOT_FOUND', message: 'shell not found' } } : undefined;
  }
  if (cmd === 'shell_ensure') {
    const data = { shellId: demo.terminal.shellId, shells: [], cols: 80, rows: 10, scrollbackReplay: demo.output, replayEnd: demo.output.length, exitCode: demo.exitCode };
    return { ok: true, data };
  }
  if (cmd === 'shell_write') type(demo, String(args?.data ?? ''), emit);
  if (cmd === 'shell_dispose') demos.delete(demo.terminal.shellId);
  return { ok: true, data: null };
}
