// The ticket's terminal wiring: only the terminal's own input reaches `shell_write` (FR-5).
import { describe, expect, it, vi } from 'vitest';
import type { ShellEnsureData, ShellEvent } from '../../../contract/shell-terminal';
import { attachedBefore } from '../../lib/cohorteStore';
import { connectCohorteTerminal, reportKind, type CohorteTerminalDeps } from './cohorte-terminal';

const settle = () => new Promise((r) => setTimeout(r, 0));

/** xterm's shape as far as the wiring uses it: `write` is asynchronous and answers queries on `onData`. */
function fakeTerm() {
  let data: (d: string) => void = () => {};
  const written: string[] = [];
  const callbacks: (() => void)[] = [];
  return {
    written,
    emit: (d: string) => data(d),
    flush: () => callbacks.splice(0).forEach((cb) => cb()),
    write: (d: string, cb?: () => void) => {
      written.push(d);
      if (cb) callbacks.push(cb);
    },
    onData: (cb: (d: string) => void) => {
      data = cb;
      return { dispose: () => (data = () => {}) };
    },
  };
}

const ensured = (over: Partial<ShellEnsureData> = {}): ShellEnsureData => ({
  shellId: 'sh',
  shells: [],
  cols: 80,
  rows: 10,
  scrollbackReplay: 'Type yes to ship: ',
  replayEnd: 18,
  ...over,
});

function setup({ attached = false, data = ensured(), ensure }: { attached?: boolean; data?: ShellEnsureData; ensure?: CohorteTerminalDeps['ensure'] } = {}) {
  const term = fakeTerm();
  const sent: string[] = [];
  let push: (e: ShellEvent) => void = () => {};
  const on = { typed: vi.fn(), ended: vi.fn(), attached: vi.fn(), failed: vi.fn() };
  const dispose = connectCohorteTerminal(term, {
    shellId: 'sh',
    owner: { kind: 'cohorte', projectId: 'p', ticketId: 't' },
    attachedBefore: attached,
    ensure: ensure ?? (async () => ({ ok: true, data })),
    write: (shellId, text) => {
      expect(shellId).toBe('sh');
      sent.push(text);
    },
    subscribe: (cb) => {
      push = cb;
      return Promise.resolve(() => (push = () => {}));
    },
    onTyped: on.typed,
    onEnded: on.ended,
    onAttached: on.attached,
    onFailed: on.failed,
  });
  return { term, sent, on, dispose, push: (e: ShellEvent) => push(e) };
}

const owner = { kind: 'cohorte', projectId: 'p', ticketId: 't' } as const;

async function live(options?: Parameters<typeof setup>[0]) {
  const s = setup(options);
  await settle();
  s.term.flush();
  return s;
}

describe('sending nothing by itself', () => {
  it('sends no byte on opening, on returning, or on disposing', async () => {
    const first = await live();
    const again = await live({ attached: true });
    first.dispose();
    again.dispose();
    expect([first.sent, again.sent]).toEqual([[], []]);
  });

  it('sends nothing while the past output is written back', async () => {
    const s = setup({ attached: true });
    await settle();
    s.term.emit('y');
    s.term.emit('\x1b[2;5R');
    s.term.emit('\x1b[?1;2c');
    expect(s.sent).toEqual([]);
    s.term.flush();
    s.term.emit('y');
    expect(s.sent).toEqual(['y']);
  });

  it('answers the cursor query of a first opening (Windows waits for it), without counting as typed', async () => {
    const s = setup();
    await settle();
    s.term.emit('\x1b[1;1R');
    expect(s.sent).toEqual(['\x1b[1;1R']);
    expect(s.on.typed).not.toHaveBeenCalled();
  });

  it('never sends a focus report', async () => {
    const s = await live();
    s.term.emit('\x1b[I');
    s.term.emit('\x1b[O');
    expect(s.sent).toEqual([]);
    expect(s.on.typed).not.toHaveBeenCalled();
  });
});

describe('a shell this window does not know (FR-5)', () => {
  it('counts as already attached, so replaying its cursor query sends nothing', async () => {
    // As after a reload: no entry, no decide pending.
    const s = setup({ attached: attachedBefore(owner, 'sh'), data: ensured({ scrollbackReplay: '\x1b[6n' }) });
    await settle();
    s.term.emit('\x1b[1;1R'); // xterm answering the replayed query
    s.term.flush();
    expect(s.sent).toEqual([]);
  });

  it('is what the component asks', () => {
    expect(sources['/src/features/cohorte/CohorteTerminal.tsx']).toContain('attachedBefore: attachedBefore(owner, shellId),');
  });
});

describe('what the user types', () => {
  it('sends exactly the bytes given and marks the terminal typed', async () => {
    const s = await live();
    s.term.emit('yes');
    s.term.emit('\r');
    s.term.emit('\x1b[200~a pasted line\x1b[201~');
    expect(s.sent).toEqual(['yes', '\r', '\x1b[200~a pasted line\x1b[201~']);
    expect(s.on.typed).toHaveBeenCalled();
  });

  it.each([2, 3, 4, 5, 6, 7, 8])('counts a modified F3 (ESC[1;%iR) as typed once attached, and sends it', async (mod) => {
    const s = await live();
    s.term.emit(`\x1b[1;${mod}R`);
    expect(s.sent).toEqual([`\x1b[1;${mod}R`]);
    expect(s.on.typed).toHaveBeenCalled();
  });

  it('takes the same bytes for a cursor report during the first replay', async () => {
    const s = setup();
    await settle();
    s.term.emit('\x1b[1;5R');
    expect(s.sent).toEqual(['\x1b[1;5R']);
    expect(s.on.typed).not.toHaveBeenCalled();
  });
});

describe('output that arrives around the attach', () => {
  const data = (text: string, end: number): ShellEvent => ({ type: 'shell.data', shellId: 'sh', owner, data: text, end });

  it('holds it until the answer, then writes only what the replay does not cover, once', async () => {
    let answer: () => void = () => {};
    const s = setup({
      ensure: () => new Promise((resolve) => (answer = () => resolve({ ok: true, data: ensured({ scrollbackReplay: 'abcdef', replayEnd: 6 }) }))),
    });
    await settle();
    s.push(data('cd', 4)); // wholly in the replay
    s.push(data('efgh', 8)); // half in it
    s.push(data('ij', 10)); // after it
    expect(s.term.written).toEqual([]);
    answer();
    await settle();
    expect(s.term.written).toEqual(['abcdef', 'gh', 'ij']);
  });

  it('trims the events arriving after the answer the same way', async () => {
    const s = await live({ data: ensured({ scrollbackReplay: 'abcdef', replayEnd: 6 }) });
    s.push(data('ef', 6));
    s.push(data('fg', 7));
    s.push(data('hi', 9));
    expect(s.term.written).toEqual(['abcdef', 'g', 'hi']);
  });

  it('listens before it asks, so nothing falls between the two', async () => {
    const order: string[] = [];
    connectCohorteTerminal(fakeTerm(), {
      shellId: 'sh',
      owner,
      attachedBefore: false,
      ensure: async () => {
        order.push('ensure');
        return { ok: true, data: ensured() };
      },
      write: () => {},
      subscribe: async () => {
        await settle();
        order.push('listening');
        return () => {};
      },
      onTyped: () => {},
      onEnded: () => {},
      onAttached: () => {},
      onFailed: () => {},
    });
    await settle();
    await settle();
    expect(order).toEqual(['listening', 'ensure']);
  });
});

describe('the replies xterm makes by itself', () => {
  const forwarded = [
    '\x1b[1;1R', // cursor position
    '\x1b[?12;40R', // cursor position, DEC form
    '\x1b[0n', // device status
    '\x1b[?1;2c', // primary device attributes
    '\x1b[?6c',
    '\x1b[>0;276;0c', // secondary device attributes
    '\x1b[0n\x1b[2;5R\x1b[?1;2c', // several in one string
  ];
  const dropped = [
    '\x1b[I', // focus in
    '\x1b[O', // focus out
    '\x1b[8;10;80t', // window size in characters
    '\x1b[4;220;800t', // window size in pixels
    '\x1b[6;22;8t', // cell size
    '\x1b[?2004;1$y', // DEC mode report
    '\x1b[4;2$y', // ANSI mode report
    '\x1b]10;rgb:ffff/ffff/ffff\x1b\\', // OSC colour report
    '\x1b]4;1;rgb:0000/0000/0000\x07',
    '\x1bP1$r0m\x1b\\', // DCS status string
    '\x1bP>|xterm.js(5.5.0)\x1b\\',
    '\x1bP0$r\x1b\\',
    '\x1b]11;\r', // an OSC that holds an Enter
    '\x1b[1;1R\x1b[8;10;80t', // a forwarded report glued to a dropped one
    '\x1b[0n\x1b]10;rgb:ffff/ffff/ffff\x1b\\',
  ];
  // The two-character Alt keys, keys, and anything that only starts like a report.
  const users = [
    '\x1b]',
    '\x1bP',
    '\r',
    '\x03',
    '\x1b',
    '\x1b[A',
    '\x1b[c',
    'R',
    'yes',
    '\x1b[1;1R\r',
    '\x1b[0n\x03',
    '\x1b[?1;2cyes',
    '\r\x1b[1;1R',
    '\x1b[1;1\rR',
    '\x1b[200~\x1b[1;1R\x1b[201~',
  ];

  it.each(forwarded)('forwards %j without counting it as typed', async (data) => {
    const s = await live();
    s.term.emit(data);
    expect(s.sent).toEqual([data]);
    expect(s.on.typed).not.toHaveBeenCalled();
  });

  it.each(dropped)('drops %j', async (data) => {
    const s = await live();
    s.term.emit(data);
    expect(s.sent).toEqual([]);
    expect(s.on.typed).not.toHaveBeenCalled();
  });

  it.each(users)('leaves %j to the user', async (data) => {
    const s = await live();
    s.term.emit(data);
    expect(s.sent).toEqual([data]);
    expect(s.on.typed).toHaveBeenCalled();
  });

  // The language of the dropped reports: CSI reports, then at most one OSC or DCS string, which
  // takes all that follows it. The first input is the one CodeQL names.
  it.each([
    '\x1bP' + 'a\x1bP'.repeat(30),
    '\x1b[I\x1b[O\x1b[8;24;80t',
    '\x1b[I\x1b]11;rgb:0000/0000/0000\x07\r\n',
    '\x1bPq\x1b[A\r',
    '\x1b]\x1b]',
  ])('takes %j for a report to drop', (data) => {
    expect(reportKind(data)).toBe('drop');
  });

  it.each(['', '\x1b[I\x1b]', '\x1b[I\x1bP', '\x1b[I\r', '\x1b[I\x1b[A', 'a\x1bPq', '\r\x1b[I'])('does not take %j for a report', (data) => {
    expect(reportKind(data)).toBeNull();
  });

  it('can never forward an Enter or a control key in a reply', () => {
    // Every control byte, put before, inside and after each forwarded report.
    const controls = [...Array(32).keys(), 127].map((c) => String.fromCharCode(c));
    for (const report of forwarded) {
      for (const control of controls) {
        for (let at = 0; at <= report.length; at++) {
          const data = report.slice(0, at) + control + report.slice(at);
          expect(reportKind(data), JSON.stringify(data)).not.toBe('reply');
        }
      }
    }
  });
});

describe('the end', () => {
  it('writes live output of its own shell only, and reports the exit once', async () => {
    const s = await live();
    s.push({ type: 'shell.data', shellId: 'other', owner, data: 'no', end: 99 });
    s.push({ type: 'shell.data', shellId: 'sh', owner, data: 'Shipping', end: 26 });
    s.push({ type: 'shell.exit', shellId: 'sh', owner, exitCode: 0 });
    expect(s.term.written).toContain('Shipping');
    expect(s.term.written).not.toContain('no');
    expect(s.on.ended).toHaveBeenCalledTimes(1);
    s.term.emit('y');
    expect(s.sent).toEqual([]);
  });

  it('reports a command already ended when attaching', async () => {
    const s = await live({ data: ensured({ exitCode: 1 }) });
    expect(s.on.ended).toHaveBeenCalledTimes(1);
  });

  it('reports a shell that cannot be attached', async () => {
    const s = setup({ ensure: async () => ({ ok: false, error: { code: 'SHELL_NOT_FOUND', message: 'shell not found' } }) });
    await settle();
    expect(s.on.failed).toHaveBeenCalledWith('shell not found');
    expect(s.on.ended).toHaveBeenCalledTimes(1);
    s.term.emit('y');
    expect(s.sent).toEqual([]);
  });

  it.each<[string, CohorteTerminalDeps['ensure'], string]>([
    ['a rejected invoke', () => Promise.reject(new Error('bridge down')), 'Error: bridge down'],
    ['another error', async () => ({ ok: false, error: { code: 'INTERNAL', message: 'no replay' } }), 'no replay'],
  ])('keeps the terminal running, typed and usable after %s', async (_name, ensure, message) => {
    const s = setup({ ensure });
    s.push({ type: 'shell.data', shellId: 'sh', owner, data: 'held', end: 40 });
    await settle();
    s.push({ type: 'shell.data', shellId: 'sh', owner, data: 'live', end: 44 });
    expect(s.on.failed).toHaveBeenCalledWith(message);
    expect(s.on.ended).not.toHaveBeenCalled();
    expect(s.on.typed).toHaveBeenCalled();
    expect(s.term.written).toEqual(['held', 'live']);
    s.term.emit('y');
    expect(s.sent).toEqual(['y']);
  });

  it('does nothing once disposed', async () => {
    const s = setup();
    s.dispose();
    await settle();
    expect(s.term.written).toEqual([]);
    expect(s.on.attached).not.toHaveBeenCalled();
  });
});

// FR-5, over the sources: every caller of `shell_write` is listed, and the only one that can reach a
// `cohorte` owner is the wiring above, fed by the terminal's own input.
const sources = import.meta.glob<string>(['/src/**/*.{ts,tsx}', '!/src/**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

const matching = (pattern: RegExp) =>
  Object.entries(sources)
    .filter(([, text]) => pattern.test(text))
    .map(([path]) => path)
    .sort();

describe('no path but the user input reaches shell_write (FR-5)', () => {
  it('knows every caller of shellWrite', () => {
    expect(matching(/\bshellWrite\b|'shell_write'/)).toEqual([
      '/src/demo/cohorte-terminal-demo.ts',
      '/src/demo/demo.ts',
      '/src/features/cohorte/CohorteTerminal.tsx',
      '/src/features/conversation/StepDetailPanel.tsx',
      '/src/features/shell/ShellTerminal.tsx',
      '/src/lib/api.ts',
    ]);
  });

  it('gives the Cohorte terminal the write only as the dependency of its wiring', () => {
    const component = sources['/src/features/cohorte/CohorteTerminal.tsx'];
    expect(component.match(/\bshellWrite\b/g)).toHaveLength(2); // the import and `write:`
    expect(component).toMatch(/write: \(id, data\) => void shellWrite\(id, data\)/);
    // The wiring writes from `onData` alone.
    const wiring = sources['/src/features/cohorte/cohorte-terminal.ts'];
    expect(wiring.match(/deps\.write\(/g)).toHaveLength(1);
    expect(wiring).toMatch(/term\.onData\(/);
  });

  it('never pastes or injects a text in it, beyond the Ctrl byte of a key pressed', () => {
    const component = sources['/src/features/cohorte/CohorteTerminal.tsx'];
    expect(component).not.toMatch(/\.paste\(/);
    expect(component.match(/\.input\([^)]*\)/g)).toEqual(['.input(ctrlChar)']);
  });

  it('keeps the other two writers on session and project shells', () => {
    expect(sources['/src/features/conversation/StepDetailPanel.tsx']).toContain("shellEnsure({ owner: { kind: 'session', sessionId } })");
    // Nothing outside the Cohorte feature and the demo builds a cohorte owner.
    expect(matching(/kind: 'cohorte'/).filter((p) => !p.startsWith('/src/features/cohorte/') && !p.startsWith('/src/demo/'))).toEqual([]);
  });
});
