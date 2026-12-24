// The recessed block an approval card sets its ask on (Figma 04 "Command"):
// the thing being approved, set as code — a tokenized command, a request line
// or a real diff — over one faint line saying where it runs. Every string it
// renders is derived purely in ./permission-code; this file is DOM assembly.
//
// PLIC-31 V5-1: folded, the block already shows EVERY argument of the call. Whatever is tall scrolls
// inside it, under a line that says how much there is — nothing is ever cut in silence. The caret
// only discloses the raw JSON (Figma 05); a click anywhere on the block does the same.

import type { ReactNode } from 'react';
import { Icon } from '../../ui/Icon';
import type { CodeSurface } from './permission-code';
import './permissions.css';

export default function CodeSurfaceView({
  surface,
  open,
  onToggle,
}: {
  surface: CodeSurface;
  /** undefined ⇒ there is nothing to disclose, so the block is inert. */
  open?: boolean;
  onToggle?: () => void;
}) {
  const label = open === true ? 'Hide the tool input' : 'Show the tool input';
  return (
    <div
      className={onToggle !== undefined ? 'csurf csurf--toggle' : 'csurf'}
      // The keyboard's way in is the caret button below; selecting text to copy is not a click.
      onClick={onToggle !== undefined ? () => { if (window.getSelection()?.isCollapsed !== false) onToggle(); } : undefined}
    >
      <div className="csurf__main">
        {body(surface)}
        {surface.fields.length > 0 && (
          <dl className="csurf__fields">
            {surface.fields.map((f) => (
              <div key={f.key} className="csurf__field">
                <dt className="csurf__key">{f.key}</dt>
                <dd className="csurf__value">
                  <Scrolled text={f.value}>{f.value}</Scrolled>
                </dd>
              </div>
            ))}
          </dl>
        )}
        <Where surface={surface} />
      </div>
      {onToggle !== undefined && (
        <button
          type="button"
          className="csurf__toggle"
          aria-expanded={open}
          aria-label={label}
          title={label}
          onClick={(e) => {
            e.stopPropagation();
            onToggle();
          }}
        >
          <Icon name={open === true ? 'chevron-down' : 'chevron-right'} size={14} className="csurf__caret" />
        </button>
      )}
    </div>
  );
}

/** What fits the block without scrolling, roughly; past either, the block says how much there is. */
const TALL_LINES = 12;
const TALL_CHARS = 900;

/** A block of text that scrolls when tall, and then says so. */
function Scrolled({ text, lines: given, children }: { text: string; lines?: number; children: ReactNode }) {
  const lines = given ?? text.split('\n').length;
  const tall = lines > TALL_LINES || text.length > TALL_CHARS;
  return (
    <>
      <div className="scz csurf__scroll" tabIndex={tall ? 0 : undefined} role={tall ? 'group' : undefined} aria-label={tall ? 'Full text' : undefined}>
        {children}
      </div>
      {tall && (
        <div className="csurf__size">
          {lines > 1 ? `${lines.toLocaleString('en-US')} lines` : `${text.length.toLocaleString('en-US')} characters`} — scroll to read it all
        </div>
      )}
    </>
  );
}

/** The faint second line: where it runs, or which file an edit touches. */
function Where({ surface }: { surface: CodeSurface }) {
  const { context, counts } = surface.header;
  if (context === '' && counts === null) return null;
  return (
    <span className="csurf__where">
      {context !== '' && (
        <span className="csurf__context" title={context}>
          {surface.kind === 'diff' ? context : `in ${context}`}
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

/** Past this the rows are one block of text: a span per line would only slow the card. */
const MAX_ROWS = 1500;

const SIGN = { add: '+', del: '−', context: ' ', elision: ' ' } as const;

function body(surface: CodeSurface) {
  if (surface.kind === 'command') {
    return (
      <Scrolled text={surface.tokens.map((t) => t.text).join('')}>
        <span className="csurf__line">
          <span className="csurf__prompt">{surface.header.language === 'powershell' ? 'PS' : '$'}</span>
          <span className="csurf__code">
            {surface.tokens.map((t, i) => (
              // Index-keyed on purpose: a command is a positional sequence, and
              // the same word legitimately repeats (`cp a a`).
              <span key={i} className={`csurf__tok csurf__tok--${t.tone}`}>
                {t.text}
              </span>
            ))}
          </span>
        </span>
      </Scrolled>
    );
  }

  if (surface.kind === 'fetch') {
    return (
      <Scrolled text={surface.host + surface.path}>
        <span className="csurf__line">
          <span className="csurf__prompt">↗</span>
          <span className="csurf__code">
            <span className="csurf__tok">{surface.method}</span> <span className="csurf__tok">{surface.scheme}</span>
            {/* The host is the only part of a URL that decides whether the request
                is safe, so it is the only part that carries weight. */}
            <span className="csurf__tok csurf__tok--host">{surface.host}</span>
            <span className="csurf__tok">{surface.path}</span>
          </span>
        </span>
      </Scrolled>
    );
  }

  if (surface.kind === 'diff') {
    const { rows } = surface;
    const text = rows.map((r) => `${SIGN[r.kind]} ${r.text}`).join('\n');
    return (
      <Scrolled text={text} lines={rows.length}>
        <span className="csurf__diff">
          {rows.length > MAX_ROWS ? (
            <span className="csurf__text">{text}</span>
          ) : (
            rows.map((r, i) => (
              <span key={i} className={`csurf__row csurf__row--${r.kind}`}>
                <span className="csurf__sign">{SIGN[r.kind]}</span>
                <span className="csurf__text">{r.text}</span>
              </span>
            ))
          )}
        </span>
      </Scrolled>
    );
  }

  return (
    <Scrolled text={surface.text}>
      <span className="csurf__line">
        <span className="csurf__code csurf__code--plain">{surface.text}</span>
      </span>
    </Scrolled>
  );
}
