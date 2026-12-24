// PLIC-31 — the one card that can say yes. Whatever is granted — a tool call, an answer, a plan, a
// mission, an extension — is granted here, in a place the agent can neither move, lengthen nor cover:
// the approval zone at the foot of the app (app/AskZoneHost) or a window over it (the mission card,
// the consent of an extension).
//
//   what would run      one box, of a bounded height, which scrolls when it must
//   the warning         ┐ on screen together with that box,
//   name · who · buttons┘ still, for a moment, or nothing is granted
//   what is missing     a line of its own, so that it moves nothing as it comes and goes
//   the other text      a ticket, the reason of the ask: read as well, but it pushes nothing
//   the agent's words   its own, said to be; they vouch for nothing and are not required
//
// Every hand goes through `answer`, which asks the gate (lib/ask-gate) at that moment.

import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import type { AskBar } from '../lib/ask-gate';
import { registerAskZone } from '../lib/ask-keys';
import { inFront } from '../lib/ask-sight';
import { useAskGate, useSeenRegion } from '../lib/hooks/useAskGate';
import { Button, type ButtonKind } from './Button';
import { ClipText } from './ClipText';
import { Icon } from './Icon';
import { StateIcon } from './StateIcon';
import './ask-frame.css';

export interface AskAction {
  id: string;
  label: string;
  /** It lets something happen: only the gate says when. */
  grants: boolean;
  variant: ButtonKind;
  /** The key that does the same: a digit, or Enter. `chord` is ⌘⏎ / Ctrl+Enter inside the card. */
  hotkey?: string;
  chord?: boolean;
  title?: string;
  busy?: boolean;
  disabled?: boolean;
  autoFocus?: boolean;
  /** A real pointer click only: neither ⏎ nor Space on the button. */
  pointerOnly?: boolean;
  run: () => void;
}

export interface AskFrameProps {
  /** What is asked, by name: another one starts everything again. */
  request: string;
  kind: 'approval' | 'question';
  title: string;
  /** Beside the title: how many wait behind this one, the way to put it off. */
  head?: ReactNode;
  /** What is granted, in a word, beside the buttons: the tool. Then who asks. */
  name: string;
  from: string;
  /** The content as text, to know a new one, and as it is drawn. */
  text: string;
  children: ReactNode;
  /** A field to fill, over the buttons. */
  field?: ReactNode;
  warning?: string | null;
  /** The card does not hold the whole request: why nothing can be granted. */
  cut?: string | null;
  actions: readonly AskAction[];
  /** A choice that goes with the buttons. */
  choices?: ReactNode;
  /** What the line under the buttons says when nothing is missing. */
  hint?: string;
  error?: string | null;
  /** `short`: a line or two, most of the time. */
  after?: { label: string; text: string; short?: boolean } | null;
  said?: string | null;
  /** The zone hears its keys from anywhere in the window; a window over it does not. */
  keys?: boolean;
  /** A key that answers nothing, such as picking an option. */
  onHotkey?: (key: string) => (() => void) | null;
}

/** Past the wait every request has: then something of it is really out of sight. */
const LATE_MS = 1600;

export function AskFrame(p: AskFrameProps): JSX.Element {
  const box = useRef<HTMLDivElement>(null);
  const row = useRef<HTMLDivElement>(null);
  const { reads, report } = useReads();
  const unread = ['content', ...(p.warning ? ['warning'] : []), 'name', ...(p.after ? ['after'] : [])].filter((id) => reads[id]?.seen !== true);
  const gate = useAskGate(p.request, [box, row], { whole: !p.cut, unread: unread.length > 0 });
  const late = useLate(`${p.request}\n${gate.bar}`);

  /** The one way out of the card, for every hand. */
  const answer = (a: AskAction, by: 'click' | 'key') => {
    if (a.disabled || a.busy) return;
    if (a.grants ? !gate.allows('grant') : by === 'key' && !gate.allows('refuse')) return;
    a.run();
  };

  const live = useRef({ answer, inSight: gate.inSight, allows: gate.allows, p });
  live.current = { answer, inSight: gate.inSight, allows: gate.allows, p };
  const { keys = false } = p;
  useEffect(() => {
    if (!keys) return;
    return registerAskZone({
      inSight: () => live.current.inSight(),
      act: (key) => {
        const action = live.current.p.actions.find((a) => a.hotkey === key);
        if (action) return () => live.current.answer(action, 'key');
        const other = live.current.p.onHotkey?.(key) ?? null;
        return other && (() => { if (live.current.allows('refuse')) other(); });
      },
    });
  }, [keys]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'Enter' || e.repeat || e.nativeEvent.isComposing) return;
    const chord = e.metaKey || e.ctrlKey;
    // ⏎ in the card's own field answers it.
    const action = p.actions.find((a) => (chord ? a.chord : a.hotkey === 'Enter' && (e.target as Element).tagName === 'INPUT'));
    if (!action) return;
    e.preventDefault();
    e.stopPropagation();
    answer(action, 'key');
  };

  return (
    <div className="askz" role="group" aria-label={p.title} onKeyDownCapture={noHeldKey} onKeyDown={onKeyDown}>
      <div className="askz__head">
        <StateIcon kind={p.kind} size={14} />
        <span className="askz__title">{p.title}</span>
        <span className="askz__gap" />
        {p.head}
      </div>

      <ReadBox id="content" boxRef={box} text={`${p.request}\n${p.text}`} className="askz__box" report={report}>
        {p.children}
      </ReadBox>

      {p.field}

      <div ref={row} className="askz__decision">
        {p.warning && (
          <div className="askz__warning">
            <Icon name="info" size={13} />
            <ReadBox id="warning" text={p.warning} className="askz__lines" report={report}>
              <ClipText text={p.warning} />
            </ReadBox>
          </div>
        )}
        {p.cut && (
          <div className="askz__cut" role="alert">
            {p.cut}
          </div>
        )}
        <div className="askz__row">
          <ReadBox id="name" text={`${p.name}\n${p.from}`} className="askz__who" report={report}>
            <span className="askz__name">
              <ClipText text={p.name} />
            </span>{' '}
            <span className="askz__from">
              <ClipText text={p.from} />
            </span>
          </ReadBox>
          <div className="askz__actions">
            {p.actions.map((a) => (
              <Button
                key={a.id}
                variant={a.variant}
                shortcut={a.chord ? '⌘⏎' : a.hotkey === 'Enter' ? '⏎' : a.hotkey}
                title={a.title ?? a.label}
                autoFocus={a.autoFocus}
                busy={a.busy}
                disabled={a.disabled || (a.grants && gate.bar !== null)}
                onClick={(e) => {
                  if (!a.pointerOnly || e.detail > 0) answer(a, 'click');
                }}
              >
                {a.label}
              </Button>
            ))}
            {p.choices}
          </div>
        </div>
      </div>

      <div className={p.error ? 'askz__status askz__status--error' : 'askz__status'} role="status">
        {p.error ?? statusLine(gate.bar, unread.map((id) => reads[id]?.note ?? null), late, !late || inFront()) ?? p.hint}
      </div>

      {p.after && (
        <div className={p.after.short ? 'askz__after askz__after--short' : 'askz__after'}>
          <div className="askz__label">{p.after.label}</div>
          <ReadBox id="after" text={p.after.text} className="askz__other" report={report}>
            <ClipText text={p.after.text} />
          </ReadBox>
        </div>
      )}
      {p.said && (
        <div className="askz__said" tabIndex={0} role="note">
          The agent says: “<ClipText text={p.said} />”
        </div>
      )}
    </div>
  );
}

/** ⏎ or Space held down on a button would press it again and again, the next request's included. */
function noHeldKey(e: KeyboardEvent<HTMLDivElement>): void {
  const el = e.target as Element;
  if (!e.repeat || !(e.key === 'Enter' || (e.key === ' ' && el.closest('button')))) return;
  e.preventDefault();
  e.stopPropagation();
}

/** Why the button is off, when it is worth saying. */
export function statusLine(bar: AskBar | null, notes: readonly (string | null)[], late: boolean, front: boolean): string | null {
  if (bar === null || bar === 'cut') return null;
  return notes.find((n) => n !== null) ?? (late ? (front ? 'Not all of this is in sight yet: make the window larger, or uncover it' : 'Francois has to be the active window: click in it') : null);
}

type Read = { seen: boolean; note: string | null };
type Report = (id: string, read: Read | null) => void;

function useReads(): { reads: Readonly<Record<string, Read>>; report: Report } {
  const [reads, setReads] = useState<Readonly<Record<string, Read>>>({});
  const report = useRef<Report>((id, read) =>
    setReads((all) => {
      if (read !== null) return { ...all, [id]: read };
      const { [id]: _gone, ...rest } = all;
      return rest;
    }),
  );
  return { reads, report: report.current };
}

/** True once `what` has lasted. */
function useLate(what: string): boolean {
  const [late, setLate] = useState<string | null>(null);
  useEffect(() => {
    const t = setTimeout(() => setLate(what), LATE_MS);
    return () => clearTimeout(t);
  }, [what]);
  return late === what;
}

/** A part that has to be read: it scrolls when it is taller than its box, and says so to the card. */
function ReadBox({ id, boxRef, text, className, report, children }: { id: string; boxRef?: RefObject<HTMLDivElement>; text: string; className: string; report: Report; children: ReactNode }) {
  const own = useRef<HTMLDivElement>(null);
  const ref = boxRef ?? own;
  const { seen, note, scrolls } = useSeenRegion(ref, text);
  useEffect(() => report(id, { seen, note }), [id, report, seen, note]);
  useEffect(() => () => report(id, null), [id, report]);
  return (
    <div ref={ref} className={`${className} scz`} tabIndex={scrolls ? 0 : undefined} role={scrolls ? 'group' : undefined} aria-label={scrolls ? 'Full text' : undefined}>
      {children}
    </div>
  );
}
