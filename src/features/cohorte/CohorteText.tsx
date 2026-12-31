// Every text of the Cohorte view that a person or a model wrote, formatted. The only file of the
// feature that imports the Markdown components: React nodes only, HTML shown as text, no image, no
// request, a link opens on Ctrl/⌘-click only.

import { Fragment, type ReactNode } from 'react';
import type { CohorteTextPart } from '../../../contract/cohorte-tickets';
import Markdown, { InlineMarkdown } from '../conversation/MarkdownView';
import './cohorte-text.css';

const classes = (base: string, extra?: string) => (extra ? `${base} ${extra}` : base);

/** Blocks, at the size and in the colour of `className`, the text it replaces. */
export function CohorteText({ text, className, id }: { text: string; className?: string; id?: string }) {
  return (
    <div id={id} className={classes('cohorte-md', className)}>
      <Markdown text={text} />
    </div>
  );
}

/** One line: inline marks only, links as in the notes. */
export function CohorteInline({ text }: { text: string }) {
  return (
    <span className="cohorte-inline">
      <InlineMarkdown text={text} />
    </span>
  );
}

/** A title or a text inside a button, as the core read it: no link. Without parts, the plain string. */
export function CohorteParts({ text, parts }: { text: string; parts?: CohorteTextPart[] }) {
  if (!parts?.length) return <>{text}</>;
  return (
    <>
      {parts.map((part, i) => {
        let node: ReactNode = part.text;
        if (part.code) node = <code className="cohorte-part__code">{node}</code>;
        if (part.em) node = <em>{node}</em>;
        if (part.strong) node = <strong>{node}</strong>;
        return <Fragment key={i}>{node}</Fragment>;
      })}
    </>
  );
}

/** A ticket's notes, with their own look. */
export function CohorteNotes({ text }: { text: string }) {
  return (
    <div className="cohorte-notes">
      <Markdown text={text} />
    </div>
  );
}
