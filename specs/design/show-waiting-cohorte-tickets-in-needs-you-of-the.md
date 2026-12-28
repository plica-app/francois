# DESIGN BRIEF — Show waiting Cohorte tickets in Needs you of the sessions list

**Goal:** one list says everything that waits for the developer, sessions and tickets alike. A ticket is read as a
ticket at a glance, and one click opens it in the Cohorte view. No answer is given from the list.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Both frames were opened at framing.

| Frame | Node | Read it for |
|---|---|---|
| 96 | `516:47688` | the group with one session and two tickets, dark |
| L96 | `516:55139` | the same, light |

The sentence under the rows in the frame is a note for the reader, not copy. Do not build it.

## Row

The existing *Needs you* card (`Roster Live / Row`), with the existing `roster-row` classes.

| Part | Content | Style |
|---|---|---|
| Tile | the project's two letters and hue, state glyph of the ask on the corner | `ProjectTile` |
| Title | the ticket's title, one line | `--text-primary`, medium |
| Time | how long it has waited; nothing when unknown | mono small, `--text-faint` |
| Line | `Cohorte · <what it asks>`, two lines at most | small, `--text-secondary`, behind the 2px violet rule |

- Fill: `--tint-attention`. The chosen ticket, while the Cohorte view is up, lays that tint over `--bg-selected`.
- *Failed* and *lost* (not drawn in the frame): `--tint-danger`, a one-line `--state-danger-text` line, no violet rule.
- Tooltip: title, tracker key or name, project.
- No button, no context menu, no entry animation.

The wording of every ask is in FR-6 of the spec. The frame's *the build asks a question* reads *asks a question*.

## Place and counts

- After the sessions of *Needs you*, longest wait first; inside its project's group when the list shows groups.
- The group's figure and the *needs you* figure of the bar under *Sessions* include the tickets.
- The folded rail does not change.

## States

- **No ticket waiting:** the list is exactly today's.
- **Tickets only, no session:** the group alone, without *no sessions yet*.
- **Filter with no result:** *no matches · esc to clear*.
- **Cohorte loading or unreadable:** nothing here; the Cohorte view says it.

## Both themes, keyboard, width

- Tokens only; the light twin is a theme switch.
- The arrow keys walk ticket rows like session rows; the cursor is the 1px `--line-strong` ring; Enter opens.
- Holds at 720px wide and at the list's 180px minimum: the title is cut first, the time stays whole.
