# DESIGN BRIEF — Decide with a button, not a terminal (`decide-with-a-button-not-a-terminal`)

**Goal:** take a Cohorte decision from the ticket's bar in one or two clicks, with no terminal.

**Design system:** the kit in `src/ui`, tokens in `src/styles.css`, identity "Graphite & Signal". A desktop app: it must
hold at 720px wide, in both themes.

**Frames** (dark; the frames win on layout and spacing, the spec on content and scope):

- Ship, to confirm: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-49349
- Plan: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48382

Not to build from them: the *Decide* tab, the side column, the header figures, and the counts of files, criteria and
choices in the confirmation.

## Screens / views

One place: the bar at the foot of the Cohorte ticket page.

- **Decisions** — as today: quiet ones left, the main one right. A `…` says that a step follows: *Reject… · Ship… ·
  Merge… · Abandon… · Take over… · Reframe… · Defer…*; *Validate* has none. The line *Opens a terminal, where you type
  the decision* goes.
- **To confirm** (ship, merge, abandon, reject, take over) — the bar is filled with `--tint-attention`.
  - Left: the sentence (*Ship this ticket?*, *Merge this ticket?*, *Abandon this ticket?*, *Reject this ticket?*, *Take
    over this ticket?*), then Cohorte's own words. When they do not fit on one line they sit above the row, line breaks
    kept, 8 lines at most, then they scroll.
  - Right: *Cancel* (outlined), then the verb (filled violet), where the first button was.
- **Words** (reframe, defer; no frame) — the field of the *Plan* tab, above the row, with *Cancel* and the verb. The verb
  is disabled while a reframe has no words; a defer needs none.
- **Plan, to approve** — *Your words*, with *optional to approve* on the right; placeholder *Say what to change, or what you
  agree to*. *Abandon…* left; *Reply to the lead*, then *Approve* (filled), right. *Reply to the lead* needs words.
- **Unexpected** — *Cohorte asked something Francois does not answer*, Cohorte's words in the code face, then *Nothing was
  done* or *Your confirmation was sent. The ticket shows what Cohorte reports*; *Dismiss* and *Open the terminal*.
- **States:** starting (first button busy) · to confirm · sending (verb busy, *Cancel* disabled) · unexpected · refused
  (Cohorte's words, the text kept) · expired (*This confirmation has expired. Nothing was done.*). No success message: the
  page shows what Cohorte reports.

## Flows

1. *Ship…* → busy → the confirmation with Cohorte's words → *Ship* → busy → the page shows what Cohorte reports.
2. The same, then *Cancel* or Escape → the bar as before, nothing changed.
3. *Reframe…* → the field → *Reframe* → sent as typed.
4. *Validate*, or *Approve* on the plan with a blank field → done in one click.
5. Any of them, when Cohorte asks something else → its words → *Open the terminal* or *Dismiss*.

## Responsive

- 720px: the row wraps, Cohorte's words take the full width, no word is cut, nothing scrolls sideways.
- Wider: sentence and words on one line when they fit, as drawn.

## Data shown

`asks` and `says` of `CohorteDecisionStep` (plain text, ≤ 4000), and the message of an error. Nothing else is computed.

## Notes / constraints

- *Cancel* takes the focus and Escape cancels; Tab goes to the verb. After a cancel the focus returns to the button that
  opened the step.
- The verb ignores clicks and keys for 0.8 s after it appears, without looking disabled.
- `role="alertdialog"`, labelled by the sentence and described by Cohorte's words.
- One filled button per view. *Abandon…* is filled only as the verb of its own confirmation.
- Copy in English.
