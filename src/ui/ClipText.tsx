// PLIC-31 V9-1 — text someone is asked to approve, where no letter draws outside its own place. A
// pile of accents, an enclosing mark or a letter several lines tall would otherwise paint over the
// line next to it, wrapped lines of one same command included, and no measure of boxes sees that.
//
// Plain ASCII stays as it is. Everything else goes by a few letters at a time into a box one line
// high, which cuts what spills out of it. It never wraps inside, so it never hides a second line.

import { memo } from 'react';
import './ui.css';

/** A letter and its marks; a line break alone. */
const LETTERS = /[^\p{M}\n]\p{M}*|\p{M}+|\n/gu;
/** Letters the app's own fonts draw inside their line, and the brackets of `⟨U+202E⟩`. */
const PLAIN = /^[\x20-\x7E\n\t⟨⟩…“”’—·]$/;
/** Short enough to stay narrower than the narrowest card. */
const PER_BOX = 6;

export interface TextPart {
  text: string;
  /** Goes in a box of its own. */
  boxed: boolean;
}

export function textParts(text: string): TextPart[] {
  if (/^[\x20-\x7E\n\t]*$/.test(text)) return text === '' ? [] : [{ text, boxed: false }];
  const parts: TextPart[] = [];
  let held = 0;
  for (const letter of text.match(LETTERS) ?? []) {
    const boxed = !PLAIN.test(letter);
    const last = parts[parts.length - 1];
    if (last && last.boxed === boxed && (!boxed || held < PER_BOX)) {
      last.text += letter;
      held += 1;
    } else {
      parts.push({ text: letter, boxed });
      held = 1;
    }
  }
  return parts;
}

/** `text` is already without hidden characters (`revealHidden`). */
export const ClipText = memo(function ClipText({ text }: { text: string }): JSX.Element {
  return (
    <>
      {textParts(text).map((p, i) => (p.boxed ? <span key={i} className="clip-text">{p.text}</span> : p.text))}
    </>
  );
});
