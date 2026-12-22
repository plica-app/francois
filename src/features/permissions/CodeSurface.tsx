// The line an approval sets its ask on (FRAN-51, Figma T1 · 373:37477): the
// thing being approved, set as code — a tokenized command, a request line or a
// real diff — followed by where it runs. No surface of its own, except a diff,
// which keeps the one ground code gets in the transcript. Every string it
// renders is derived purely in ./permission-code; this file is DOM assembly.
//
// The block doubles as the disclosure control when the card has detail to
// reveal (Figma 05 shows the raw arguments under it): the surface already IS
// the headline, so a second "details" row would say nothing new.

import { Icon } from '../../ui/Icon';
import type { CodeSurface } from './permission-code';
import './permissions.css';

export default function CodeSurfaceView({
  surface,
  worktree,
  open,
  onToggle,
}: {
  surface: CodeSurface;
  /** The session's worktree branch, stated after a command's cwd. */
  worktree?: string;
  /** undefined ⇒ there is nothing to disclose, so the block is inert. */
  open?: boolean;
  onToggle?: () => void;
}) {
  const inner = (
    <>
      <span className="csurf__main">
        {body(surface)}
        <Where surface={surface} worktree={worktree} />
      </span>
      {onToggle !== undefined && (
        <Icon name={open === true ? 'chevron-down' : 'chevron-right'} size={14} className="csurf__caret" />
      )}
    </>
  );
  // A <button> only when there IS something to disclose — otherwise an inert
  // stop in the tab order that answers nothing when pressed.
  return onToggle !== undefined ? (
    <button
      type="button"
      className="csurf csurf--toggle"
      onClick={onToggle}
      aria-expanded={open}
      title={open === true ? 'Hide the tool input' : 'Show the tool input'}
    >
      {inner}
    </button>
  ) : (
    <div className="csurf">{inner}</div>
  );
}

/** Where it runs, or which file an edit touches. */
function Where({ surface, worktree }: { surface: CodeSurface; worktree?: string }) {
  const { context, counts } = surface.header;
  if (context === '' && counts === null) return null;
  return (
    <span>
      {/* Real spaces, so the line breaks here rather than inside a word. */}
      {surface.kind !== 'diff' && <> <span className="csurf__sep">·</span> </>}
      {context !== '' && (
        <span title={context}>
          {surface.kind === 'diff' ? context : `in ${context}`}
          {surface.kind === 'command' && worktree !== undefined && ` · worktree ${worktree}`}
        </span>
      )}
      {counts !== null && (
        <>
          <span className="csurf__count csurf__count--add">+{counts.added}</span>
          <span className="csurf__count csurf__count--del">−{counts.removed}</span>
        </>
      )}
    </span>
  );
}

function body(surface: CodeSurface) {
  if (surface.kind === 'command') {
    return (
      <span>
        {'$ '}
        <span className="csurf__code">
          {surface.tokens.map((t, i) => (
            // Index-keyed on purpose: a command is a positional sequence, and
            // the same word legitimately repeats (`cp a a`).
            <span key={i} className={`csurf__tok--${t.tone}`}>
              {i > 0 ? ' ' : ''}
              {t.text}
            </span>
          ))}
        </span>
      </span>
    );
  }

  if (surface.kind === 'fetch') {
    return (
      <span>
        {'↗ '}
        <span className="csurf__code">
          {surface.method} {surface.scheme}
          {/* The host is the only part of a URL that decides whether the request
              is safe, so it is the only part that carries weight. */}
          <span className="csurf__tok--host">{surface.host}</span>
          {surface.path}
        </span>
      </span>
    );
  }

  if (surface.kind === 'diff') {
    return (
      <span className="csurf__diff">
        {surface.rows.map((r, i) => (
          <span key={i} className={`csurf__row csurf__row--${r.kind}`}>
            <span className="csurf__sign">{r.kind === 'add' ? '+' : r.kind === 'del' ? '−' : ' '}</span>
            <span className="csurf__text">{r.text}</span>
          </span>
        ))}
      </span>
    );
  }

  return (
    <span>
      <span className="csurf__code">{surface.text}</span>
    </span>
  );
}
