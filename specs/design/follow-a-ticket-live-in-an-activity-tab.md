# Design brief: follow a ticket live in an Activity tab

Standalone. Spec: `specs/follow-a-ticket-live-in-an-activity-tab.md` (it wins on behaviour and words).
Frame: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48293 (L106, light, 1440px; the ticket panel is
`534:48652`, the tab's body `534:48711`). It wins on layout. The dark theme is the same frame with the dark tokens.

## What it is for

A developer whose ticket is running reads what the stage does now, what each run before it took and concluded, and what the
review found. They only read here: the buttons stay in the bar at the bottom of the page.

## Where it sits

Tab order: Decide · Question · Activity · Plan · Changes · Ticket. No count on it. Head, steps, tab strip and bar are those of today.

## Layout (from the frame)

- Content padding 24/32. Left column flexible, right column 280px, 32px gap. Sections 24px apart.
- Left: heading (11px uppercase label *Now · review*, 12px figure at the right end, *6:42*), then 12px below it the log block.
- Log block: `--bg-card`, 1px `--line-subtle`, 15/17px padding. It fills the height left and scrolls inside itself.
- Log line: the kind in a 48px column, Geist Mono 11px; the text 13px, Geist Mono 12px for `tool` and `error`; lines 10px apart, wrapped, line
  breaks kept. `text` has no kind word. Never a sideways scroll.
- Right, *Stages*: heading with the total cost. One row per run, 10px apart: 16px state glyph, stage 13px, model 12px muted, duration and
  cost in Geist Mono 11px at the right end. Under it, 12px muted: the verdict, and the note of a failed or stopped run.
- Right, *Findings* then *Left aside*: heading with its figure (*1 medium, 2 low*). Each: the problem 13px, then severity and place under it,
  the place in Geist Mono 11px, breaking anywhere.

## Not drawn in the frame

- **Scrolled up**: *Newest*, a small button at the foot of the log, over its last line. The lines and the heading do not move.
- **Reading the log**: a muted line in the block. **Nothing ran yet**: the same, with no heading figure.
- **Could not follow the log**: under the lines, muted, with *Try again*.
- **Stopped or finished**: *Last · review*, its duration and cost, no cyan anywhere.
- **Nothing left open**: a muted line under *Findings*, no figure.
- **Many runs** (24 on a real ticket): the page scrolls, not the column; the log keeps its place at the top.

## Rules

- Colour only for state: cyan for what runs; red for a failed run and for the word `error`, not its text; `tool` and `info` muted.
- A state is never said by its glyph alone.
- Narrow panel (down to 360px): one column, the log first with a height of its own, then the runs and the findings. Padding 20px.
- Keyboard: the strip, the log (arrows scroll it), *Newest* or *Try again*, then the bar. New lines are not announced one by one.
- Reduced motion: no smooth scroll, the running glyph does not turn.

## Departures from the frame

- No time on a line, and no *reviewer* or *finding* word: Cohorte publishes neither.
- One row per run, not per step, and no step to come: the steps line above shows them.
- No live cost, unless Cohorte publishes it.
- *$6.20 today*, *Reading Jira…* and the sidebar belong to other tickets.
