// The recessed block an approval card sets its ask on (Figma 04 "Command"):
// the thing being approved, set as code — a tokenized command, a request line
// or a real diff — over one faint line saying where it runs. Every string it
// renders is derived purely in ./permission-code; this file is DOM assembly.
//
// PLIC-31 V5-1, V6-3: folded, the block already shows EVERY argument of the call. Whatever is tall
// scrolls inside it, over a line that says how much is still hidden (ui/ReadBlock) — nothing is ever
// cut in silence — and `onSeen` tells the card when all of it has been on screen. The caret
// only discloses the raw JSON (Figma 05); a click anywhere on the block does the same.

import type { ReactNode } from 'react';
import { Icon } from '../../ui/Icon';
import { ReadBlock } from '../../ui/ReadBlock';
import type { CodeSurface } from './permission-code';
import './permissions.css';

export default function CodeSurfaceView({
  surface,
  open,
  onToggle,
  onSeen,
  sessionCwd,
  subagent = false,
}: {
  surface: CodeSurface;
  /** undefined ⇒ there is nothing to disclose, so the block is inert. */
  open?: boolean;
  onToggle?: () => void;
  /** One of its blocks was seen whole, or not yet; null once it is gone. */
  onSeen?: (block: string, seen: boolean | null) => void;
  /** The session's folder: Claude Code names no other, though a subagent or a `cd` may be elsewhere. */
  sessionCwd?: string;
  /** A subagent asks: the folder is the session's, not known to be its own (PLIC-31 V7-6). */
  subagent?: boolean;
}) {
  const label = open === true ? 'Hide the tool input' : 'Show the tool input';
  return (
    <div
      className={onToggle !== undefined ? 'csurf csurf--toggle' : 'csurf'}
      // The keyboard's way in is the caret button below; selecting text to copy is not a click.
      onClick={onToggle !== undefined ? () => { if (window.getSelection()?.isCollapsed !== false) onToggle(); } : undefined}
    >
      {/* What would run comes last, next to the buttons: no other argument pushes it away (V8-1). */}
      <div className="csurf__main">
        <Where surface={surface} sessionCwd={sessionCwd} subagent={subagent} onSeen={(seen) => onSeen?.('where', seen)} />
        {surface.fields.length > 0 && (
          <dl className="csurf__fields">
            {surface.fields.map((f, i) => (
              // By place, not by name: two names may read the same (V8-2).
              <div key={i} className="csurf__field">
                <dt className="csurf__key">
                  <Scrolled text={f.key} onSeen={(seen) => onSeen?.(`name ${i}`, seen)}>{f.key}</Scrolled>
                </dt>
                <dd className="csurf__value">
                  <Scrolled text={f.value} onSeen={(seen) => onSeen?.(`field ${i}`, seen)}>{f.value}</Scrolled>
                </dd>
              </div>
            ))}
          </dl>
        )}
        {body(surface, (seen) => onSeen?.('body', seen))}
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

type OnSeen = (seen: boolean | null) => void;

/** A block of the request, which scrolls when tall, and then says so. */
function Scrolled({ text, main = false, onSeen, children }: { text: string; main?: boolean; onSeen: OnSeen; children: ReactNode }) {
  return (
    <ReadBlock text={text} className={`scz csurf__scroll ${main ? 'csurf__body' : 'csurf__scroll--short'}`} noteClassName="csurf__size" onSeen={onSeen}>
      {children}
    </ReadBlock>
  );
}

/** The faint first line: where it runs, or which file an edit touches. Read whole, like the rest (PLIC-31 V7-4). */
function Where({ surface, sessionCwd, subagent, onSeen }: { surface: CodeSurface; sessionCwd?: string; subagent: boolean; onSeen: OnSeen }) {
  const { context, counts } = surface.header;
  if (context === '' && counts === null) return null;
  const lead = subagent ? "a subagent's call; the session's folder is" : context === sessionCwd ? 'session folder' : 'in';
  const text = surface.kind === 'diff' ? context : `${lead} ${context}`;
  return (
    <div className="csurf__where">
      {context !== '' && (
        <div className="csurf__context" title={context}>
          <Scrolled text={text} onSeen={onSeen}>{text}</Scrolled>
        </div>
      )}
      {counts !== null && (
        <>
          <span className="csurf__count csurf__count--add">+{counts.added}</span>
          <span className="csurf__count csurf__count--del">−{counts.removed}</span>
        </>
      )}
    </div>
  );
}

/** Past this the rows are one block of text: a span per line would only slow the card. */
const MAX_ROWS = 1500;

const SIGN = { add: '+', del: '−', context: ' ', elision: ' ' } as const;

function body(surface: CodeSurface, onSeen: OnSeen) {
  if (surface.kind === 'command') {
    return (
      <Scrolled text={surface.tokens.map((t) => t.text).join('')} main onSeen={onSeen}>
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
      <Scrolled text={surface.host + surface.path} main onSeen={onSeen}>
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
      <Scrolled text={text} main onSeen={onSeen}>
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
    <Scrolled text={surface.text} main onSeen={onSeen}>
      <span className="csurf__line">
        <span className="csurf__code csurf__code--plain">{surface.text}</span>
      </span>
    </Scrolled>
  );
}
