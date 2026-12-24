# DESIGN BRIEF — See my Cohorte tickets and how many wait for me (FRAN-133)

**Goal:** one glance says how many Cohorte tickets wait for the developer; one click shows which ones and what
each asks. Read-only.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`, section *C2 · Cohorte, rebuilt on
--json · 85–96*: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=505-64439

The lead could not open the frames. Start with `get_metadata` on the section to find the app bar and ticket
list frames and their light twins, then read them one by one. The frames win on layout, spacing and glyphs;
`specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` wins on behaviour and scope. Ticket flow, answers,
terminal and "why is it empty" frames belong to later tickets: do not build them.

## App bar

- *Cohorte* after *Code*: icon, label, count badge in the style of *Overview*'s. No badge at zero, `99+` above 99.
- Badge title: *N Cohorte tickets waiting on you*.
- At 840px and below every nav item shows its icon only, with its name as `title` and `aria-label`. The badge stays.

## Screen

- The roster stays on the left, as on the GitHub screen. No session panel.
- Header: *Cohorte*, then *N waiting on you*, or nothing at zero.
- Lanes in order: *Needs you · Running · Ready to merge · Backlog · Done · Unknown*, each with its number of
  rows. Empty lanes are not drawn. *Done* starts folded.

## Row

| Part | Content |
|---|---|
| Ask or state | *To validate · Checkpoint · Question · Lead waits for your reply · Failed*, else Cohorte's word |
| Title | one line, truncated, full text on hover |
| Detail | the reason Cohorte gives, one quiet line, *Needs you* only |
| Project tag | only when all projects are in view |
| Right | waiting time (*2h*), or `#123` when ready to merge |

Rows are not clickable and have no hover fill. Colour is state only: violet for *Needs you*, danger for
*Failed*, cyan for *Running*, neutral for the rest, *Unknown* included.

## States

- **Loading:** the shared delayed loader, never a flash.
- **No ticket:** *No Cohorte tickets*.
- **A project cannot be read:** *Could not read Cohorte for `<project>`*, one quiet line above the lanes. The
  other projects' lanes stay.

## Settings › project

*Cohorte folder*: path field with a folder picker and a clear button. Placeholder: the account's folder.
Help: *Only needed when this project's tickets are not in its account's folder.* A wrong path shows an inline
error and keeps what was typed.

## Both themes, keyboard, width

- Every frame has a light twin; use tokens only.
- Lane headings are buttons with `aria-expanded`; the focus ring is visible; the list scrolls with the keyboard.
- Must hold at 720px: the detail line goes first, then the project tag truncates; the ask and the time stay.
