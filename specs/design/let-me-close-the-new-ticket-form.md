# DESIGN BRIEF — Let me close the New ticket form

**Goal:** opening *New ticket* by mistake costs one key. Closing puts the user back where they were and loses nothing.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. No frame draws the form: this brief is the source.

## The title line

```
New ticket                                             Close  Esc
```

- *New ticket* keeps its heading style. *Close* is the shared `Button`, ghost, 26px, at the right end of the same line.
- The `Esc` keycap is the button's own `shortcut` hint. It shows only while Escape closes the form.
- It replaces *Back to tickets* in the form. The ticket, conversation and epic pages keep theirs.

## States

| State | Button | Escape |
|---|---|---|
| Nothing typed, project chosen or not | *Close* `Esc` | closes |
| The selected project cannot be used, no field | *Close* `Esc` | closes |
| Something typed | *Close* | nothing |
| Sending, or waiting for Cohorte to report it | *Close*, enabled | nothing |

## After closing

- **760px and wider:** the panel shows the ticket, conversation or epic of before, or *Choose a ticket to see where it
  stands*. The focus is on its row, or on the list when it has no row on screen.
- **Under 760px:** the list, with that row marked and focused.

## Rules

- No new colour, no confirmation, no icon-only button. *Send to the product owner* stays the one filled button.
- Tab order: *Close*, project, field, *Send*. Opening the form still focuses the project list or the field.
- Tokens only, both themes. At 720px the line holds without wrapping.
