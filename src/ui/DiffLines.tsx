// The windowed rows of a diff: only the rows in view are mounted, so a 5 000-line diff scrolls like a
// short one. Shared by the session's DIFF tab and a ticket's changes. Every row is exactly
// `rowHeight` tall (white-space: pre, never wrapped): the stylesheet and the caller must agree.
// Text is drawn as text: it comes from a repository and is never read as HTML.

import { useEffect, useMemo, useState, type RefObject } from 'react';
import { rowAt, rowOffsets } from './diff-window';
import type { IntralineSpan } from './intraline';
import './diff-lines.css';

export interface DiffRow {
  kind: 'hunk' | 'note' | 'add' | 'del' | 'ctx';
  /** The number gutters, in order; empty for a hunk heading or a note. */
  nos: string[];
  sign: string;
  text: string;
  spans: IntralineSpan[];
}

const OVERSCAN = 12; // rows rendered beyond each edge, to hide scroll blanking
const WINDOW_INITIAL = 80; // rows to render on first paint, before the scroll box is measured

interface DiffLinesProps {
  rows: DiffRow[];
  rowHeight: number;
  /** Height of a hunk heading, when it is not `rowHeight`. */
  hunkHeight?: number;
  /** Padding above the first row and below the last. */
  inset: number;
  /** The element that scrolls the rows. */
  scrollRef: RefObject<HTMLDivElement>;
  /** Another value: another content, shown from its top. */
  resetKey: unknown;
}

export function DiffLines({ rows, rowHeight, hunkHeight = rowHeight, inset, scrollRef, resetKey }: DiffLinesProps): JSX.Element {
  const [win, setWin] = useState({ start: 0, end: WINDOW_INITIAL });
  const offsets = useMemo(() => rowOffsets(rows, rowHeight, hunkHeight), [rows, rowHeight, hunkHeight]);

  // Recompute the visible window on scroll / resize.
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || rows.length === 0) return;
    const recompute = () => {
      const start = Math.max(0, rowAt(offsets, el.scrollTop) - OVERSCAN);
      const visible = Math.ceil(el.clientHeight / Math.min(rowHeight, hunkHeight)) + OVERSCAN * 2;
      const end = Math.min(rows.length, start + visible);
      // bail out when unchanged — otherwise every scroll tick re-renders the body
      setWin((prev) => (prev.start === start && prev.end === end ? prev : { start, end }));
    };
    recompute();
    el.addEventListener('scroll', recompute, { passive: true });
    const ro = new ResizeObserver(recompute);
    ro.observe(el);
    return () => {
      el.removeEventListener('scroll', recompute);
      ro.disconnect();
    };
  }, [rows.length, offsets, rowHeight, hunkHeight, scrollRef]);

  // Another content: jump back to the top and reset the window.
  useEffect(() => {
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
    setWin({ start: 0, end: WINDOW_INITIAL });
  }, [resetKey, scrollRef]);

  const start = Math.min(win.start, rows.length);
  const end = Math.min(win.end, rows.length);
  // The spacers reserve the off-screen rows so the scrollbar length stays correct
  // — a runtime value, hence inline.
  return (
    // eslint-disable-next-line no-restricted-syntax -- runtime geometry: the off-screen rows' height
    <div className="diff-rows" style={{ paddingTop: inset + offsets[start], paddingBottom: inset + offsets[rows.length] - offsets[end] }}>
      {rows.slice(start, end).map((r, i) => (
        <Row key={start + i} row={r} />
      ))}
    </div>
  );
}

function Row({ row }: { row: DiffRow }) {
  if (row.kind === 'hunk' || row.kind === 'note') {
    return (
      <div className={`diff-row diff-row--${row.kind}`}>
        <span className="diff-row__text">{row.text}</span>
      </div>
    );
  }
  return (
    <div className={`diff-row diff-row--${row.kind}`}>
      {row.nos.map((no, i) => (
        <span key={i} className="diff-row__no">
          {no}
        </span>
      ))}
      <span className="diff-row__sign">{row.sign}</span>
      <span className="diff-row__text">{row.spans.length > 0 ? <IntralineText text={row.text} spans={row.spans} /> : row.text}</span>
    </div>
  );
}

// diff-navigator FR-24: background-colour and colour only — no padding, border, margin,
// font-size or font-family change, so the row height stays exact.
function IntralineText({ text, spans }: { text: string; spans: IntralineSpan[] }) {
  return (
    <>
      {spans.map((span, i) => (
        <span key={i} className={span.emphasis ? 'diff-row__em' : undefined}>
          {text.slice(span.start, span.end)}
        </span>
      ))}
    </>
  );
}
