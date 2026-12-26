# DESIGN BRIEF — Say clearly why the Cohorte view is empty or stuck (FRAN-135)

**Goal:** an empty Cohorte screen says why it is empty, and a ticket nobody drives any more says so.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Both frames were opened by the lead:

- 95 · States, dark: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-47600
- L95 · States, light: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-55080

The frames win on layout, spacing and glyphs. `specs/say-clearly-why-the-cohorte-view-is-empty-or-stu.md` wins on
words, buttons and scope: its §8 table holds the text and the buttons of each card.

## Drawn in the frames, not built here

*Take over…* and its command, the permission card, *Open a session*, *Update Francois*, the Cohorte version number.

## Cards (nothing to list)

- In the list column of the Cohorte screen, stacked, 445px wide at most. The ticket column keeps its prompt.
- Anatomy, from the frame: 16px state glyph and title, a text, a command block in Geist Mono when there is one,
  then the buttons (first one outlined, the next ones quiet).
- Neutral glyph: *No project here uses Cohorte*, *These tickets belong to another account*. Danger glyph: the others.
- Three cards have no frame and reuse the same anatomy: *Cohorte does not answer*, *Cohorte stopped*,
  *Could not read Cohorte's answer*. Cohorte's error lines sit in the command block, wrapped, without Copy.
- All projects in view: one card per different problem, naming its projects under the title.

## Lines (tickets to list)

- Above the lanes, one quiet line per failing project: its name, the reason, then the card's buttons except *Copy*.
- The lanes below do not move when a line's text changes.

## Lost ticket

- Row: in *Needs you*, danger tone and glyph, *Lost · nobody is driving it*, then Cohorte's reason if it gives one.
- Panel: the danger form of the ask block, *The process driving this ticket is gone*, *It stopped during `<step>`*.
  The line in hand is red. No button.

## States

- **Looking:** the shared delayed loader, only while nothing can be listed and no problem is known.
- **Look again:** the card stays in place while Francois looks; no flash back to the loader.
- **Read them with, refused:** the error shows inline on the card, which stays.
- **No ticket anywhere:** *No Cohorte tickets*, as today.

## Both themes, keyboard, width

- Tokens only. Violet and cyan are not used in the cards: nothing there is running or asks for an approval.
- Every button is reachable by keyboard with a visible focus ring; a new problem is announced (`role="status"`).
- At 720px: cards fill the column, commands and long schema names wrap, a line's buttons go under its text.
