# DESIGN BRIEF — See where a ticket stands and what it asks of me (FRAN-134)

**Goal:** the developer understands a stopped ticket without a terminal, and is ready to decide. Read-only.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`, section *C2 · Cohorte, rebuilt on
--json · 85–96*. Open frames one by one, never the section or the page.

| Situation | Dark | Light |
|---|---|---|
| Checkpoint 1, the plan is ready | 85 `505:64440` | L85 `509:65022` |
| A stage runs | 86 `508:64581` | L86 `509:65270` |
| Checkpoint 3, ready to ship | 87 `508:64829` | L87 `509:65512` |
| A stage asks a question | 89 `513:46794` | L89 `516:53741` |
| Checkpoint 2 | 90 `513:47298` | L90 `516:53975` |
| To validate | 91 `514:47066` | L91 `516:54226` |
| Pull request open | 92 `514:47548` | L92 `516:54440` |

Frames win on layout, spacing, glyphs and colours. The spec wins on content and scope.

## Drawn in the frames, not built

Buttons, text fields, terminals, the relayed command, the live log, *Open the spec*, *Open on GitHub*, the pull
request's link, *New ticket*, the header's cost, *What the lead decided*, *Still open*, *Decided for you*, files
changed, checks and screenshots counts, *validated by you*, the lead's time, model and cost. The list rows keep
their present words (FRAN-143).

## Columns

- List 400px · flow, fluid · facts 320px, separated by 1px `--line-subtle` rules.
- By the width right of the roster: under 1060px the facts go under the flow; under 760px the list and the ticket
  replace each other, with *Back to tickets* above the ticket.
- The chosen row takes `--bg-selected`; hover `--bg-card`.

## Flow

- Head: mono id, type · priority · size tags, then branch and cost on the right; title below.
- One line per step on a 1px spine: state glyph, name, quiet mono words, mono figure on the right.
- Words: *Plan* framed by the lead; *Checkpoint 1* approved, with the recorded reason; *Build* the plan's
  surfaces; *Review* verdict and round; *Ship* checkpoint 3; *Merge* pull request number and checks.
- State: done green check · running cyan · waiting violet · failed red · to do empty circle and `–` · unknown
  neutral circle and *Not available*. A done line with no time and no cost reads *Not available* on its right.
- Only the line in hand opens.

## Ask block

Violet tint and 2px violet left rule; danger tint and rule for a failure. Title, Cohorte's reason, then the
questions with their options as a plain list, or the plan.

| Ask | Title |
|---|---|
| validate | Validate this ticket |
| checkpoint 1 / 2 / 3 | The plan is ready / Cohorte stopped and needs you / Ready to ship |
| lead | The lead waits for your reply, then *The lead's message is not available here* |
| question | A question for you |
| failed | This ticket failed |

No reason: *Cohorte gives no reason*. Nothing says how to act.

**Plan:** summary, points that clash, criteria, contract, tasks per surface, risks, assumptions, open questions,
with the uppercase labels of the frames. Empty parts are not drawn.

**Merge in hand:** the neutral block of frame 92 with number, state and checks as text.

## Facts

Need, value, numbered acceptance criteria, a rule, then label / value lines: requester, tracker, depends on,
worktree, rounds, cost, created, updated. Unpublished facts are left out; no need or no criteria reads *Not
available*.

## States

- Nothing chosen: *Choose a ticket to see where it stands*.
- Loading: the shared delayed loader. First read failed: *Could not read this ticket* and *Try again*.
- Failed refresh: the last detail stays, under the quiet line *Could not refresh this ticket*.

## Keyboard and themes

- Rows are buttons with `aria-current`; the flow is an ordered list, the line in hand has `aria-current="step"`.
- Choosing a ticket scrolls its ask into view; a refresh moves neither scroll nor focus. After *Back*, focus
  returns to the row.
- Tokens only; must hold in both themes and in a 720px window.
