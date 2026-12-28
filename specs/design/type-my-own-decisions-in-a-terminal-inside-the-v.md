# DESIGN BRIEF — Type my own decisions in a terminal inside the view (FRAN-138)

**Goal:** the developer chooses a decision on a Cohorte ticket and types it themselves, without leaving Francois.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Open frames one by one, never the section
or the page. Look in `src/ui/` before writing a component.

| Situation | Dark | Light |
|---|---|---|
| Checkpoint 3, ready to ship | 87 `508:64829` | L87 `509:65512` |
| A stage asks a question | 89 `513:46794` | L89 `516:53741` |
| Checkpoint 2 | 90 `513:47298` | L90 `516:53975` |
| To validate | 91 `514:47066` | L91 `516:54226` |
| Pull request open | 92 `514:47548` | L92 `516:54440` |
| The ticket's terminal | 95 `516:47600` | L95 `516:55080` |

Frames win on layout, spacing, glyphs and colours. The spec wins on content and scope.

## Unlike the frames

- Frames 87, 91 and 92 draw the terminal already open. Here the block first shows its decisions, and the terminal
  opens only when one is chosen: looking at a ticket starts nothing. Once open, it looks as drawn.
- Not built: approve a plan, reply to the lead, continue or correct at checkpoint 2, take, pause, stop, *Open on
  GitHub*, *Ask for a change*, the findings still open, and figures Cohorte does not publish.

## Decisions

A row at the foot of the ask block (frames 90, 91), or of the pull request block for *Merge…* (frame 92).

| Ticket | Buttons, in order |
|---|---|
| To validate | *Validate… · Reject…* |
| Checkpoint 1 | *Abandon…* |
| Checkpoint 2 | *Reframe… · Defer… · Abandon…* (*Defer…* only when the core gives it) |
| Checkpoint 3 | *Ship… · Abandon…* |
| Pull request open | *Merge…* |
| Lost | *Take over…* |
| Question or permission | *Open the terminal*, before the others |

- The first is filled violet, or outlined in the neutral merge block. The others are quiet.
- Under them: *Opens a terminal, where you type the decision*.
- Another terminal runs the ticket: no button, and the line *Answer in the terminal that runs this ticket*.
- While the ticket has a live terminal, the decisions are hidden.

## Permission

Title *An agent asks for a permission*, then what it asks to run, in the code face. No Allow, no Deny.
In the notification: *an agent asks for a permission*.

## Terminal

The frames' recessed block: the command after `$`, then the live terminal. Geist Mono 12.5px on a 22px line, 6
rows, 10 for *Reframe…* (it asks for words), 16 for *Open the terminal*. It sits in the line in hand, else above the flow. *Close* on the right of the
line under it; on the left, one of:

| Situation | Left line |
|---|---|
| Nothing typed | *Esc closes the terminal and changes nothing* |
| Something typed, or the terminal runs the ticket | *What runs here stops if you close this terminal or quit Francois* |
| The command ended | *Cohorte has finished* |

A terminal that only follows a run going on without it never shows the second line.

**Closing question**, in place of that line: *Closing stops what runs here*, with *Close anyway* and *Keep it open*.
A terminal that runs the ticket always asks, even with nothing typed.

## States

Opening (button busy) · refused (Cohorte's or the core's message beside the buttons) · live · closing question ·
ended (output kept until *Close*, another decision or another ticket). No success or failure is drawn from the end
of the command: the ticket itself shows what Cohorte reports.

## Keyboard, width and themes

- Buttons are in tab order. The terminal takes the focus once open.
- Escape closes it while nothing was typed, never when it runs the ticket. Every other key goes to the terminal.
- After closing, the focus returns to the decisions, else to the ticket.
- Tokens only. Holds at 720px wide and in both themes; the terminal takes the block's width and never makes the
  page scroll sideways.
