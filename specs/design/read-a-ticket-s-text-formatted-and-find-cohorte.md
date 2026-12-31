# Design brief: read every text of the Cohorte view formatted, and find Cohorte by its logo

Standalone. Spec: `specs/read-a-ticket-s-text-formatted-and-find-cohorte.md` (it wins on behaviour and words).
Frames, in the file `YEY4c6AiWq1bKYuaju9qdV`, 1440px. They win on the app bar's layout.

- 114, the app bar: [dark](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=556-50436) ·
  [light](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=556-51050)

## What it is for

A developer reads tickets, plans, questions and reports as they were written, without raw Markdown marks, and finds the
Cohorte page at a glance in the app bar.

## The app bar button

- Rows of the frame: *page open*, *another page open*, *narrow window*. The first one, *Today: a list icon*, goes away.
- The mark is 14×14, 11px from the button's left edge, 6px before the label, in place of the list icon.
- One colour, the label's: `--text-primary` when the page is open or the button is hovered, else `--text-muted`.
- Narrow (840px and below): the mark and the count alone. The accessible name does not change.
- The drawing comes from `specs/design/cohorte-mark.svg`, else from the frame's *Icon* node. Never redrawn by eye.

## Formatted texts (no frame)

- The look of a ticket's notes, at the size and in the colour of the text each one replaces.
- A heading: same size as the text around, weight 600. Never above 600.
- Bold 600; code in Geist Mono; links in `--state-info`, underlined, with their address in the tooltip.
- Lists, quotes, rules, tables and code blocks: as in the notes.
- The labels of the sections, the numbers of the criteria, the glyphs and the figures do not move.

## Titles and one-line texts

- Code is in Geist Mono at the size of the title, with no background and no other colour; bold is 600; italic is italic.
- A row keeps its height. A title that is too long is cut with an ellipsis; its tooltip is plain text.
- No link in a title or in a row.

## Choices of a question

- Label on one line of text, description under it as blocks. The whole choice stays one click target.
- The *recommended* word stays after the label.

## What keeps its plain look

Commands, paths, places, diffs, logs, terminals, CI errors, what a permission asks, and the messages of the Cohorte program.

## Rules

- 720px wide, both themes: a wide table and a long line of code scroll inside their own box; the page never does.
- Table columns are never squeezed to a few letters: a cell breaks between words only.
- Colour stays for state: formatting adds none, links apart.
- Not published: not drawn, as today. Loading, error and empty states do not change.
