// The real terminal of a ticket (Figma 87, 89): the command, its output, and the line with *Close*.
// The user types the decision; Francois writes nothing in it (FR-5, see cohorte-terminal.ts).

import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';
import type { CohorteTerminal as TerminalInfo } from '../../../contract/cohorte-tickets';
import type { ShellOwner } from '../../../contract/shell-terminal';
import { onShellEvent, shellEnsure, shellResize, shellWrite } from '../../lib/api';
import {
  attachedBefore,
  closeTerminal,
  consumeFocus,
  keepFocus,
  markAttached,
  markEnded,
  markTyped,
  useCohorteStore,
} from '../../lib/cohorteStore';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { controlCharFor, isPaletteChord } from '../shell/shell';
import { buildTheme } from '../shell/xterm-theme';
import {
  asksBeforeClosing,
  CLOSING_QUESTION,
  escapeCloses,
  footLine,
  keepOpen,
  leavesTerminal,
  rowLineHeight,
  terminalRows,
} from './cohorte-decisions';
import { connectCohorteTerminal } from './cohorte-terminal';
import './cohorte-terminal.css';

/** The SHELL tab's theme, with the frames' violet cursor: this terminal waits on you. */
const theme = () => {
  const base = buildTheme();
  return { ...base, cursor: base.magenta };
};

export default function CohorteTerminal({ terminal, owner }: { terminal: TerminalInfo; owner: ShellOwner }) {
  const { shellId } = terminal;
  const rows = terminalRows(terminal);
  const state = useCohorteStore((s) => s.terminals[shellId]);
  const focusShell = useCohorteStore((s) => s.focusShell);
  const appTheme = useStore((s) => s.theme);
  const host = useRef<HTMLDivElement>(null);
  const termRef = useRef<Terminal | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const ended = state?.ended ?? false;
  const line = footLine(terminal, state?.typed, ended);

  useEffect(() => {
    const term = new Terminal({
      fontFamily: "'Geist Mono', ui-monospace, monospace",
      fontSize: 12.5,
      lineHeight: 1,
      cursorBlink: true,
      cursorStyle: 'block',
      scrollback: 5000,
      rows,
      theme: theme(),
    });
    termRef.current = term;
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host.current!);

    let sent = '';
    // The width follows the block; the rows stay the design's.
    const resize = () => {
      if (!host.current || host.current.offsetParent === null) return;
      if (term.options.lineHeight === 1) {
        const screen = host.current.querySelector<HTMLElement>('.xterm-screen');
        const lineHeight = rowLineHeight(screen?.offsetHeight ?? 0, term.rows, window.devicePixelRatio);
        if (lineHeight !== null) term.options.lineHeight = lineHeight;
      }
      const cols = fit.proposeDimensions()?.cols;
      if (!cols) return;
      if (cols !== term.cols) term.resize(cols, rows);
      if (sent === `${cols}` || useCohorteStore.getState().terminals[shellId]?.ended) return;
      sent = `${cols}`;
      void shellResize(shellId, cols, rows).catch(() => {});
    };

    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== 'keydown') return true;
      if (isPaletteChord(e)) return false;
      if (e.key === 'Escape' && !e.isComposing && escapeCloses(terminal, useCohorteStore.getState().terminals[shellId]?.typed)) {
        e.preventDefault();
        e.stopPropagation();
        void closeTerminal(shellId);
        return false;
      }
      // No preventDefault: the webview moves the focus.
      if (leavesTerminal(e, useCohorteStore.getState().terminals[shellId]?.ended ?? false)) return false;
      // As in ShellTerminal: AltGr would arm xterm's dead-key flag and eat a later key.
      if (e.key === 'AltGraph') return false;
      const ctrlChar = controlCharFor(e.keyCode, e.ctrlKey, e.shiftKey, e.altKey, e.metaKey);
      if (ctrlChar !== null) {
        e.preventDefault();
        e.stopPropagation();
        term.input(ctrlChar);
        return false;
      }
      e.stopPropagation();
      return true;
    });

    const disconnect = connectCohorteTerminal(term, {
      shellId,
      owner,
      attachedBefore: attachedBefore(owner, shellId),
      ensure: shellEnsure,
      write: (id, data) => void shellWrite(id, data).catch(() => {}),
      subscribe: onShellEvent,
      onTyped: () => markTyped(shellId),
      onEnded: () => markEnded(shellId),
      onAttached: () => {
        markAttached(shellId);
        resize();
      },
      onFailed: setFailed,
    });

    let timer: number | undefined;
    const observer = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(resize, 120);
    });
    observer.observe(host.current!);
    resize();

    return () => {
      observer.disconnect();
      window.clearTimeout(timer);
      disconnect();
      term.dispose();
      termRef.current = null;
    };
    // `terminal` and `owner` are fresh objects on every read; the shell is what they name.
    // eslint-disable-next-line react-hooks/exhaustive-deps -- remounting would drop the focus and replay the output
  }, [shellId]);

  useEffect(() => {
    if (focusShell !== shellId) return;
    termRef.current?.focus();
    consumeFocus();
  }, [focusShell, shellId]);

  // A terminal that moves to another block (the ask it sat in is gone) keeps the keyboard. Read in
  // a layout cleanup, while its node is still in the document.
  useLayoutEffect(() => {
    const node = host.current;
    return () => {
      if (node?.contains(document.activeElement)) keepFocus(shellId);
    };
  }, [shellId]);

  useEffect(() => {
    if (termRef.current) termRef.current.options.theme = theme();
  }, [appTheme]);

  const close = () => {
    if (asksBeforeClosing(terminal, state?.typed, ended)) setAsking(true);
    else void closeTerminal(shellId);
  };
  const question = asking && !ended;

  return (
    <div
      className="cohorte-term"
      onKeyDown={(e) => {
        if (e.key === 'Escape' && escapeCloses(terminal, state?.typed)) void closeTerminal(shellId);
      }}
    >
      <div className="cohorte-term__block">
        <p className="cohorte-term__command">$ {terminal.command}</p>
        <div ref={host} className="cohorte-term__host" />
        {failed !== null && (
          <p className="cohorte-term__failed" role="alert">
            {failed}
          </p>
        )}
      </div>
      <div className="cohorte-term__foot">
        <p className="cohorte-term__line" role="status">
          {question ? CLOSING_QUESTION : line}
        </p>
        <div className="cohorte-term__actions">
          {question ? (
            <>
              <Button size="sm" onClick={() => void closeTerminal(shellId)}>
                Close anyway
              </Button>
              {/* The safe answer holds the focus: the button that asked is gone. */}
              <Button size="sm" variant="ghost" autoFocus onClick={() => keepOpen(() => setAsking(false), termRef.current)}>
                Keep it open
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={close}>
              Close
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
