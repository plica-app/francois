# DESIGN BRIEF — Take, pause or stop a ticket from the view (FRAN-137)

**Goal:** the developer starts a ticket, or holds one that goes wrong, where they watch it. The view always shows the
state Cohorte reports, never the click.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Open frames one by one, never the section or
the page.

| Situation | Dark | Light |
|---|---|---|
| A stage runs, with its controls | 86 `508:64581` (controls: `508:65386`) | L86 `509:65270` |

Frames win on layout and spacing. The spec wins on words, buttons and scope (§8 holds every text).

## Drawn in the frames, not built

The live log, *Open log*, and the sentence about closing Francois: the view promises only that closing the view stops
nothing.

## Not drawn in any frame

- **Take:** the plain outlined button of the existing cards (`secondary`, `sm`), under the *Plan* line, which is the line
  in hand of a backlog ticket. Its quiet line follows, then the unfinished dependencies when there are some.
- **The confirmation of Stop now**, the pending pause, the pending stop, the failures and the reasons.

## Controls

- Under the line in hand, aligned with its text. Buttons 26px high, 8px apart, then the quiet line below.
- At rest: *Pause after this stage* outlined, *Stop now* in danger, as frame 86.
- Confirming replaces the row in place: message, *Cancel* (ghost), *Stop now* (danger). Same pattern as
  `src/ui/RemoveControl.tsx`, with real buttons.
- Pending pause: its sentence, *Keep going* (outlined), *Stop now* (danger). Pending stop: its sentence alone.
- Busy: the clicked button carries the shared delayed loader, the others are disabled.
- No action possible on a running or discussed ticket: one quiet line says why. No disabled button is drawn.

## Colour

No ivory, no new colour, no filled block. Red only on *Stop now* and on failure text. A pause that landed before *Keep
going* is a quiet line, never red.

## Keyboard and themes

- Every control is a real button. Opening the confirmation focuses *Cancel*; Escape or *Cancel* closes it and gives the
  focus back to *Stop now*.
- Failures are announced (`role="alert"`), the already-paused line politely (`role="status"`).
- Tokens only; must hold in both themes and in a 720px window, where the buttons wrap and no text is cut.
