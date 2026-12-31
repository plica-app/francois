# Design brief: see the backlog under its epics, and an epic in tabs

Standalone. Spec: `specs/see-the-backlog-under-its-epics-and-an-epic-in-t.md` (it wins on behaviour and words).
Frames, in the file `YEY4c6AiWq1bKYuaju9qdV`, 1440px. They win on layout.

- 112, the list and the *Tickets* tab: [dark](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-49892) ·
  [light](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-50840)
- 113, the *Goal* tab of an epic not started: [dark](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-50402) ·
  [light](https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-51089)

## What it is for

A developer with several epics sees how far each one is and what is left in it, folds those they do not follow, and opens one to
read its order or its goal, and to start, pause or stop its run.

## The list (400px column)

- Only *Backlog* changes. *Needs you*, *Running*, *Ready to merge*, *Done* and *Unknown* keep their two-line rows.
- **Epic line**, 34px: caret 8px at 12px, title 13px medium at 28px, on the right in Geist Mono 11px the name then `3/6`. The one whose page is
  open is on `--bg-selected`. Two buttons: the caret folds, the rest of the line opens the page. Each shows its own focus ring.
- **Ticket line**, 32px: state glyph 16px at 44px, title 13px at 68px, the name on the right.
- **A ticket that waits for another**: title muted, tooltip *Waits for AGD-44*.
- **A ticket with words of its own**: muted, 11px, before the name: *discussion*, *in tracker* (tooltip *In progress in the tracker*).
- ***Without an epic***: last, as an epic's line but muted, with its ticket count. A single button, which folds.
- The figure beside *Backlog* counts tickets, folded ones included, and not the grouped epics.

## The epic page

- The frame of the ticket page: head and strip at the top, the tab scrolls, the bar stays at the bottom.
- Head, padding 24/32/12: name, tags `epic` and `6 tickets`, at the right end `2 at a time · $14.20`; title; strip *Tickets 6* · *Goal*.
- Body: left column flexible, right column 280px, 32px gap.
- ***Tickets***: the card of figures, then *Order* and its hint, one row per ticket as today, with names in place of ids. Right, *Run*: Started,
  Permissions asked, Review rounds, Cost.
- ***Goal***: *Goal* then *Value*. Right, *Record*: Tracker, Asked by, Priority, Tickets (*0 of 5 merged*), Written.
- Bar: its line on the left, its buttons on the right. The confirmation of a start or a stop takes the place of both.
- Buttons: *Pause* and *Keep going* secondary; *Stop…* danger; *Start the run* primary, with ⌘⏎ when it is alone.

## Not drawn in the frames

- **All projects**: the project's tile on an epic's line and on the tickets under *Without an epic*, not on those under an epic. The rows of a
  project with an older Cohorte come first in *Backlog*, in today's two lines.
- **An epic with nothing left in *Backlog***: its line alone. **No epic in view**: the tickets alone, without *Without an epic*.
- **A name with no key**: the id, cut with an ellipsis before it pushes the title out; whole in the tooltip.
- **No run yet**: *Tickets* has the order alone. **Nothing written**: *Nothing is written for this epic yet* on *Goal*.
- **Reading, could not read, could not refresh, no ticket yet**, and every reason why a button is missing: the words of today.

## Rules

- Colour only for state. Ivory is the one strong action of the page; violet stays for a ticket that waits for the user.
- Narrow (down to 720px wide): the page replaces the list; one column, the right one under. The bar's buttons wrap and stay on screen.
- A title is cut with an ellipsis; a key and a progress never are.
- Keyboard: caret, line, next line; in the page: strip, tab, bar. A confirmation opens with the focus on *Cancel*.
- A state is never said by its glyph alone.

## Departures from the frames

- *Start the run* is ivory, not violet.
- Decisions asked is a total, not *per ticket*. No *Run by*, no *$6.20 today*: Cohorte does not publish them.
- *discussion* and *in tracker* on a ticket's line.
