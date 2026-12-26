// The wiring between the ticket's xterm and its shell. FR-5: nothing is typed for the user. The one
// write is in `onData`, which carries what xterm got from the user (keys, input method, paste),
// plus a strictly filtered set of the replies xterm makes by itself to a program's queries. Kept free
// of xterm so it is testable.

import type { AppError, Result } from '../../../contract/common';
import type { ShellEnsureData, ShellEnsurePayload, ShellEvent, ShellId, ShellOwner } from '../../../contract/shell-terminal';

export interface CohorteTerm {
  write(data: string, done?: () => void): void;
  onData(cb: (data: string) => void): { dispose(): void };
}

export interface CohorteTerminalDeps {
  shellId: ShellId;
  owner: ShellOwner;
  /** This window has already written this shell's past output once. */
  attachedBefore: boolean;
  ensure: (payload: ShellEnsurePayload) => Promise<Result<ShellEnsureData>>;
  write: (shellId: ShellId, data: string) => void;
  subscribe: (cb: (e: ShellEvent) => void) => Promise<() => void>;
  onTyped: () => void;
  onEnded: () => void;
  /** The past output is written back; live from here. */
  onAttached: (data: ShellEnsureData) => void;
  onFailed: (message: AppError['message']) => void;
}

// The whole string must be cursor position (R), device status (n) or device attributes (c) reports:
// digits and separators only, so a forwarded reply can never hold an Enter or a control key.
// eslint-disable-next-line no-control-regex -- terminal replies start with ESC by definition
const FORWARDED_REPORTS = /^(\x1b\[[?>]?\d+(;\d+)*[Rnc])+$/;

// Anything else xterm says on its own: focus, window (t) and mode ($y) reports, and OSC or DCS
// strings. `ESC ]` and `ESC P` alone are the user's Alt keys, hence the `+`. A string takes all
// that follows it, so it comes once, last, outside the repetition: nothing to backtrack over. The
// lookahead keeps the empty string out.
// eslint-disable-next-line no-control-regex -- same
const OTHER_REPORTS = /^(?=\x1b)(?:\x1b\[(?:[IO]|[?>]?\d+(?:;\d+)*(?:[Rnct]|\$y)))*(?:\x1b[\]P][\s\S]+)?$/;

/** Sorts what xterm emits: a reply to forward, one to drop, or `null` for what the user typed. */
export function reportKind(data: string): 'reply' | 'drop' | null {
  if (FORWARDED_REPORTS.test(data)) return 'reply';
  return OTHER_REPORTS.test(data) ? 'drop' : null;
}

// eslint-disable-next-line no-control-regex -- the cursor position report, `ESC [ row ; col R`
const CURSOR_REPORT = /^\x1b\[\d+;\d+R$/;

// A modified F3 is byte for byte a cursor report on row 1: after the replay it counts as the user's.
// eslint-disable-next-line no-control-regex -- same
const MODIFIED_F3 = /^\x1b\[1;[2-8]R$/;

type ShellData = Extract<ShellEvent, { type: 'shell.data' }>;

/** Attaches, writes the past output back, then follows the shell. Returns the release. */
export function connectCohorteTerminal(term: CohorteTerm, deps: CohorteTerminalDeps): () => void {
  let disposed = false;
  let replaying = true;
  let ended = false;
  let unlisten: (() => void) | undefined;

  const end = () => {
    if (ended) return;
    ended = true;
    deps.onEnded();
  };

  const input = term.onData((data) => {
    if (disposed || ended) return;
    const report = reportKind(data);
    if (report === 'drop') return;
    // Nothing goes out while the past output is written back. The one exception, on a first
    // opening only: the cursor query Windows' pseudo console waits for before it goes on.
    if (replaying && (deps.attachedBefore || !CURSOR_REPORT.test(data))) return;
    deps.write(deps.shellId, data);
    if (report === null || (!replaying && MODIFIED_F3.test(data))) deps.onTyped();
  });

  // Output is held until `ensure` answers: only then is it known where the replay stops.
  let held: ShellData[] = [];
  let from: number | null = null;

  /** Writes the part of `data` past `from`: it covers `[end - data.length, end)`. */
  const show = ({ data, end: upTo }: ShellData, from: number) => {
    const fresh = data.slice(Math.max(0, data.length - Math.max(0, upTo - from)));
    if (fresh) term.write(fresh);
  };

  const follow = (position: number) => {
    from = position;
    held.forEach((e) => show(e, position));
    held = [];
  };

  const fail = (message: string, gone: boolean) => {
    deps.onFailed(message);
    if (gone) return end();
    // The shell may well be running: follow it live, and ask before closing it.
    deps.onTyped();
    follow(0);
    replaying = false;
  };

  void (async () => {
    // Listen before asking, so that no output falls between the replay and the first event.
    try {
      const release = await deps.subscribe((e) => {
        if (disposed || e.shellId !== deps.shellId) return;
        if (e.type !== 'shell.data') end();
        else if (from === null) held.push(e);
        else show(e, from);
      });
      if (disposed) return release();
      unlisten = release;
    } catch {
      // No live output, but the replay can still be shown.
    }
    if (disposed) return;
    try {
      const res = await deps.ensure({ owner: deps.owner, shellId: deps.shellId });
      if (disposed) return;
      if (!res.ok) return fail(res.error.message, res.error.code === 'SHELL_NOT_FOUND');
      term.write(res.data.scrollbackReplay, () => {
        if (disposed) return;
        replaying = false;
        deps.onAttached(res.data);
        if (res.data.exitCode !== undefined) end();
      });
      follow(res.data.replayEnd);
    } catch (e) {
      if (!disposed) fail(String(e), false);
    }
  })();

  return () => {
    disposed = true;
    input.dispose();
    unlisten?.();
  };
}
