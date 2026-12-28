# DESIGN BRIEF — Read at a glance what each Cohorte ticket asks of me (FRAN-143)

**Goal:** from the list alone, know which ticket to open first. Read-only; only the second line of a row changes.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. All four frames were opened at framing.

| Frame | Node | Read it for |
|---|---|---|
| 85 / L85 | `505:64440` / `509:65022` | the list, dark and light (column *Tickets* `505:64564`) |
| 87 | `508:64829` | *Checkpoint 3 · ready to ship* |
| 90 | `513:47298` | a checkpoint 2 with its reason |

Only the 400px *Tickets* column is in scope: no detail panel, no brief, no header change.

## Second line of a row

| Part | Content | Style |
|---|---|---|
| Name | tracker key, else the ticket's name; tooltip: the full name | mono small, `--text-muted` |
| Separator | `·`, only when a text follows | `--text-faint` |
| Ask or state | see below | small, the row's state colour |

- *Checkpoint 1 · the plan is ready* / *Checkpoint 3 · ready to ship*: fixed words, Cohorte's reason as tooltip.
- *Checkpoint 2 · `<reason>`*: Cohorte's words, one line, cut with an ellipsis, whole in the tooltip.
- *Checkpoint*, with the reason if any, when the number is unknown.
- *Backlog* and *Done* rows show no word when it is the group's own; the line is then the name alone.
- Violet for every checkpoint, the third included.

## States and width

- No key and a long name: the name is cut first, and the reason stays readable.
- Column under 340px: the reason goes first, as today; the ask and the time stay whole.
- All projects: the project tile stays on the left, with the same rules.
- Both themes through tokens only; holds at 720px wide.

## Deliberate differences from frame 85

- A keyed ticket shows its key where the frame shows a short name.
- *Backlog* starts open (decided on FRAN-133).
- Not drawn: *from Claire*, *review · round 1*, *checks green*, *Build asks a question*, costs, *New ticket*.
