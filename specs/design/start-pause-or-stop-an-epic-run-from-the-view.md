# DESIGN BRIEF — Start, pause or stop an epic run from the view (FRAN-140)

**Goal:** the developer hands a whole epic to Cohorte, sees how far it is and what it costs, and holds it at once if it
goes wrong. The page always shows what Cohorte reports, never the click.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Open frames one by one, never the section or
the page.

| Situation | Dark | Light |
|---|---|---|
| An epic whose run is live | 93 `515:47336` | L93 `516:54690` |

Frames win on layout, spacing and glyphs. The spec wins on words, buttons and scope (§8 holds every text).

## Differences from the frame, for the visual check

- **Stop:** the frame says *nothing is lost*. The page says *Stop now? The work of the stages in flight is lost.*, the
  wording of a ticket's *Stop now* in the plural.
- **Decisions asked of you:** the frame writes a number per ticket. The page draws the total Cohorte publishes.
- **Not built:** *Run by*, *$ today*, *New ticket*.
- A figure Cohorte does not publish is not drawn, and the others close up. A published 0 is drawn.

## Not drawn in any frame

- **The epic's row in the list:** the ticket row's shape, first in Running, Backlog or Done. No cost, never tinted.
- **The other cases of the actions:** never started, confirming, paused, stopped, run gone by itself, the reasons an
  action is missing, the failures.
- **The page without a run:** no figures, no *Started*; the goal and the order stay.

## Controls

- On the right of the *Order* heading. Buttons 26px high, 8px apart, their quiet line under the list.
- *Start the run*, *Pause* and *Keep going* outlined, *Stop* in danger. No ivory.
- Confirming *Start the run* or *Stop* replaces the row in place: message, *Cancel* (ghost), the action. Same pattern as
  `src/features/cohorte/CohorteActions.tsx`.
- Busy: the clicked button carries the shared delayed loader, the others are disabled.
- An action that is not offered is not drawn disabled: one quiet line says why.

## Colour

Cyan for a running ticket, violet for one that needs you, with its row tinted, danger for one that failed or is lost and
for *Stop*. The cost and the other figures are plain text: no colour, no threshold.

## Keyboard and themes

- Every control and every ticket row is a real button. Opening a confirmation focuses *Cancel*; Escape or *Cancel*
  closes it and gives the focus back to the button that opened it. No shortcut sends an action.
- Failures are announced (`role="alert"`).
- Tokens only; must hold in both themes and in a 720px window, where the page replaces the list, *Back to tickets*
  returns to it, the buttons wrap, titles truncate and words are never cut.
