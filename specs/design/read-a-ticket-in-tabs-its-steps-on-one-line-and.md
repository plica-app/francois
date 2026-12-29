# Design brief — Read a ticket in tabs, its steps on one line and its buttons always in view

Spec: `specs/read-a-ticket-in-tabs-its-steps-on-one-line-and.md` (its §6 and §8 win if this brief disagrees).

## Goal

A developer opens a Cohorte ticket and sees, without scrolling, where it stands, what it asks and what they can do.

## Design system

- Figma file `YEY4c6AiWq1bKYuaju9qdV`, "Graphite & Signal". Geist for the interface, Geist Mono for ids, figures, paths.
- Frame 108, Ticket: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-49349 (light twin L108)
- Frame 109, Plan: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48382 (light twin L109)
- Tokens from `src/styles.css`, components from `src/ui`. Colour only for state: violet waits on the user, cyan runs,
  red failed or lost. At most one filled button.

## Screens / views

One page, beside the ticket list: a fixed top, content that scrolls, a fixed bar.

- **Top**: padding 24/32/12, 16px between blocks, a `--line-subtle` rule under it.
  - Ids row: id in mono, tags (kind, priority, size), then branch · cost on the right. The title under it.
  - Steps: Ticket · Plan · Build · Review · Verify · Ship · Merge. 16px state glyph, 13px name, 1px `--line-default` rules
    between them that fill the width. Steps to do are muted. The current one is medium, in its state's colour, followed by its
    state in mono 12px (*checkpoint 1*, *running 6:42*).
  - Tabs: a plain strip, 2px gap, no track; the selected one on `--bg-selected`; a count *1* on the tab that holds the ask.
- **Ticket tab**: padding 24/32, two columns, 32px gap, 280px on the right.
  - Left: the ask when it is not about the plan (its block of today, without its buttons), need, value, acceptance criteria
    (numbered, count on the right), notes, your feedback (count on the right).
  - Right, the record: Tracker, Asked by, Priority, Size, Written, Updated, Pull request, Depends on, Worktree, Rounds, Cost.
- **Plan tab**: same columns.
  - Left: *The plan is ready* and its summary, with no violet block; criteria (C1…), tasks per surface, contract, points that
    clash, then *Your words*, a field from 64px high. When the lead waits: what it asks and the field first, the plan after.
  - Right: open questions, risks, taken for granted.
- **Bar**: `--line-subtle` rule on top, padding 12/32, 26px buttons, 8px gaps. Quiet decisions on the left; answers, or the main
  decision, or *Take*, *Pause*, *Stop*, on the right. Messages, then the terminal, sit above the row of buttons.

## Flows

- Open a ticket: the tab that holds its ask is selected, else Ticket.
- Pick a tab, by click or with ← → Home End: it stays while the ticket refreshes. Choosing the ticket again goes back to its ask.
- Answer: type, then click. Field empty or in another tab: the click selects the tab and focuses the field, nothing is sent;
  when it is empty, *Write your words first.* shows under it.
- Decide: the terminal opens above the buttons and stays there when the tab changes.

## Responsive

It is a desktop app: it holds at 720px wide, and the panel itself can be 360px. Measured on the panel.

- The right column goes under the left one, the side padding is 20px, the buttons wrap.
- When seven names do not fit, each step but the current one keeps only its glyph, its name in the tooltip. The current name
  and words end in an ellipsis. Nothing overflows sideways.
- Short window: the content keeps at least 96px; the terminal and messages scroll inside the bar, never the buttons.

## Data shown

Everything comes from Cohorte's answer on the ticket. What is not published is left out, never replaced by a dash or a guess.
Dates show a day, without an hour. Notes are drawn as Markdown, every other text is plain. Notes that were cut say
*Shortened. The rest is in Cohorte.*

## Notes

- States to draw: loading, read failed, refresh failed, nothing asked, asked, sending, sent, refused, terminal open.
- Not drawn, though the frames show them: *Sync* and the day's spend, *from Jira* beside the notes, *optional to approve*.
- Keyboard: one Tab stop for the strip, then the content, then the bar from left to right. The focus ring always shows.
- The epic page, the conversations and the new ticket form do not change.
