# DESIGN BRIEF — Show under Running only what Cohorte is working on (FRAN-190)

**Goal:** *Running* shows only what moves now. A ticket in progress elsewhere is calm, and says where it is.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. No new frame and none to open: every element is
already built. Only words change, no component and no CSS.

## What changes on screen

| Place | Ticket in progress in the tracker, never taken by Cohorte | Style |
|---|---|---|
| Lane | *Backlog*, in Cohorte's order | as today |
| Row glyph | the pending glyph of *Backlog*, static | as today |
| Row, second line | `FRAN-12 · in progress in the tracker` | neutral tone, never cyan |
| Epic page, right of the ticket | *in progress in the tracker*, in place of *to do* or *waits for …* | muted, as a backlog ticket |
| Ticket page, reason line | *In progress in the tracker. Cohorte can take it once it is back in the backlog.* | place and style of the line for a ticket in discussion |

Titles of tickets, epics and conversations read as plain text: no backquotes, stars or underscores used as marks, and no
bold or code look in their place.

## States and width

- The name or key is cut first; *in progress in the tracker* stays readable at 720px wide.
- The header's running count leaves these tickets out. With nothing running, the *Running* group is not drawn.
- Both themes, through the existing tokens only.
