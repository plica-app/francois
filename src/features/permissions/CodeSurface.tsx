// What an approval would run, set as code: a tokenized command, a request line or a real diff, then
// EVERY other argument of the call and where it runs (PLIC-31 V5-1). Every string is derived purely in
// ./permission-code; this file is DOM assembly. The box around it (ui/AskFrame) does the scrolling and
// knows what was read. What would run comes first, so nothing else is ever in its way.

import { ClipText } from '../../ui/ClipText';
import type { CodeSurface } from './permission-code';
import './permissions.css';

export default function CodeSurfaceView({
  surface,
  sessionCwd,
  subagent = false,
}: {
  surface: CodeSurface;
  /** The session's folder: Claude Code names no other, though a subagent or a `cd` may be elsewhere. */
  sessionCwd?: string;
  /** A subagent asks: the folder is the session's, not known to be its own (PLIC-31 V7-6). */
  subagent?: boolean;
}): JSX.Element {
  // An edit is nothing without its file: there, where comes before what.
  const where = <Where surface={surface} sessionCwd={sessionCwd} subagent={subagent} />;
  return (
    <div className="csurf">
      {surface.kind === 'diff' && where}
      <Body surface={surface} />
      {surface.fields.length > 0 && (
        <dl className="csurf__fields">
          {surface.fields.map((f, i) => (
            // By place, not by name: two names may read the same (V8-2).
            <div key={i} className="csurf__field">
              <dt className="csurf__key">
                <ClipText text={f.key} />
              </dt>
              <dd className="csurf__value">
                <ClipText text={f.value} />
              </dd>
            </div>
          ))}
        </dl>
      )}
      {surface.kind !== 'diff' && where}
    </div>
  );
}

/** Where it runs, or which file an edit touches (PLIC-31 V7-4). */
function Where({ surface, sessionCwd, subagent }: { surface: CodeSurface; sessionCwd?: string; subagent: boolean }) {
  const { context, counts } = surface.header;
  if (context === '' && counts === null) return null;
  const lead = subagent ? "a subagent's call; the session's folder is" : context === sessionCwd ? 'session folder' : 'in';
  return (
    <div className="csurf__where">
      {context !== '' && (
        <span className="csurf__context">
          <ClipText text={surface.kind === 'diff' ? context : `${lead} ${context}`} />
        </span>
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

function Body({ surface }: { surface: CodeSurface }) {
  if (surface.kind === 'command') {
    return (
      <div className="csurf__line">
        <span className="csurf__prompt">{surface.header.language === 'powershell' ? 'PS' : '$'}</span>
        <span className="csurf__code">
          {surface.tokens.map((t, i) => (
            // Index-keyed on purpose: a command is a positional sequence, and
            // the same word legitimately repeats (`cp a a`).
            <span key={i} className={`csurf__tok csurf__tok--${t.tone}`}>
              <ClipText text={t.text} />
            </span>
          ))}
        </span>
      </div>
    );
  }

  if (surface.kind === 'fetch') {
    return (
      <div className="csurf__line">
        <span className="csurf__prompt">↗</span>
        <span className="csurf__code">
          <ClipText text={`${surface.method} ${surface.scheme}`} />
          {/* The host is the only part of a URL that decides whether the request
              is safe, so it is the only part that carries weight. */}
          <span className="csurf__tok csurf__tok--host">
            <ClipText text={surface.host} />
          </span>
          <ClipText text={surface.path} />
        </span>
      </div>
    );
  }

  if (surface.kind === 'diff') {
    const { rows } = surface;
    return (
      <div className="csurf__diff">
        {rows.length > MAX_ROWS ? (
          <span className="csurf__text">
            <ClipText text={rows.map((r) => `${SIGN[r.kind]} ${r.text}`).join('\n')} />
          </span>
        ) : (
          rows.map((r, i) => (
            <span key={i} className={`csurf__row csurf__row--${r.kind}`}>
              <span className="csurf__sign">{SIGN[r.kind]}</span>
              <span className="csurf__text">
                <ClipText text={r.text} />
              </span>
            </span>
          ))
        )}
      </div>
    );
  }

  return (
    <div className="csurf__code csurf__code--plain">
      <ClipText text={surface.text} />
    </div>
  );
}
