---
feature_id: read-a-ticket-in-tabs-its-steps-on-one-line-and
title: Read a ticket in tabs, its steps on one line and its buttons always in view
status: shipped
branch: feat/read-a-ticket-in-tabs-its-steps-on-one-line-and
created: 2026-12-29
migrations: false
reviewed_base: 20b88579bb398833b0338afd8a1bd0152628c016
reviewed_digest: 7dd0a20e251107a7
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-49349
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48382
---

# Read a ticket in tabs, its steps on one line and its buttons always in view

Ticket: FRAN-192 (epic FRAN-191). Amends the page of `see-where-a-ticket-stands-and-what-it-asks-of-me` ("the ticket
spec"), `approve-a-plan-reply-to-the-lead-and-answer-chec` ("the answer spec"), `take-pause-or-stop-a-ticket-from-the-view`
("the act spec") and `type-my-own-decisions-in-a-terminal-inside-the-v` ("the decision spec"). What those specs send to
Cohorte, and when, does not change.

## 1. Goal & user story

A developer opens a Cohorte ticket and sees, without scrolling, where it stands, what it asks and what they can do. The
steps take one line at the top, the rest is in two tabs, and the buttons stay at the bottom. Today the steps, the ask
and the plan share one long column, with the need and the criteria squeezed on the right.

## 2. Scope

**In**

- The ticket page only: head, steps on one line, tabs *Plan* and *Ticket*, bottom bar.
- Two texts Cohorte publishes and Francois drops today: the ticket's notes and the developer's feedback.
- The pull request written on the ticket itself, when Cohorte has no record of one.

**Out (non-goals)**

- The tabs Decide (FRAN-198), Activity (FRAN-197), Changes (FRAN-199) and Question (FRAN-194).
- Deciding with a button instead of a terminal, and approving with nothing typed (FRAN-193).
- *Sync* (FRAN-196) and the day's spend, which the frames draw in the screen's header.
- The list, the epic page, the conversation page and the new ticket form: they do not change.

**Effect on the product**

- changed: See a Cohorte ticket's seven steps on one line, with the current one and its state.
- added: Read a Cohorte ticket in tabs, its plan and the ticket itself; the tab that holds what it asks opens first.
- added: Read a Cohorte ticket's notes, laid out, and the feedback you gave on it.
- changed: The buttons of a Cohorte ticket stay in view at the bottom of its page, whatever you are reading.

## 4. Data model

Nothing is stored. The chosen tab lives in memory. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended. No new command, event or error code.

```ts
export interface CohorteTicketDetail {
  // …existing fields, unchanged
  /**
   * The ticket's notes: Markdown source, sanitized, line breaks kept, ≤ 20000 chars. Drawn as Markdown, never as HTML.
   * Absent when there are none.
   */
  notes?: string;
  /** `notes` was shortened to fit. */
  notesCut?: true;
  /** What the user answered about this ticket, in Cohorte's order. Sanitized plain text, ≤ 100 × 4000. [] when none. */
  feedback: string[];
  /** Cohorte's record of it, else the number written on the ticket, then without `state` or `checks`. */
  pr?: CohortePullRequest;
}
```

Rust mirror: `notes: Option<String>`, `notes_cut: bool` (`notesCut`, left out when false), `feedback: Vec<String>`.

## 6. Functional requirements & surface tasks

**Steps**

- **FR-1 Seven steps, one line (C1).** Ticket · Plan · Build · Review · Verify · Ship · Merge, always all seven, never
  wrapped. `flow` keeps its checkpoint lines; the page folds each one into the step just before it in `flow`:
  a `waiting` checkpoint makes that step `waiting`; a `done` one changes nothing. When `current` is a checkpoint, the
  current step is the one it is folded into.
- **FR-2 The current step says its state (C1).** Name, then these words; the first row that matches wins:

  | Current step | Words |
  |---|---|
  | the ask is `lost` | *lost* |
  | `failed` · the Ticket step `failed` | *failed* · *rejected* |
  | the ask is a checkpoint with a number | *checkpoint N* |
  | the ask is `question` · `permission` · `lead` · `validate` | *question* · *permission* · *your reply* · *to validate* |
  | Merge, `waiting` | *to merge* |
  | `waiting` · `done` · `todo` · `unknown` | *waiting* · *done* · *to do* · *Not available* |
  | `running` | *running 6:42*, or *running* with no start time |

  No `current`: no step is marked, no state is made up.
- **FR-3 The details of a step.** Its state, words and figure of today (`lineWords`, `lineFigure`: model, verdict, round,
  duration, cost, note) are the step's tooltip, and the same text is there for a screen reader. A folded checkpoint adds
  its own (*approved “…”*).

**Tabs**

- **FR-4 Which tabs (C2).** In this order: **Plan**, present when a plan is published or the ask is checkpoint 1 or
  `lead`; **Ticket**, always present.
- **FR-5 Where the ask is (C3).** Checkpoint 1 and `lead`: the Plan tab. Any other ask: the top of the Ticket tab. That
  tab carries the count *1*, read out as *1 waiting for you*. No other tab has a count.
- **FR-6 Which tab is selected (C3).** Pure function, first match wins:
  1. A ticket is chosen (another one, or the same one again): the ask's tab, else Ticket; nothing is *picked*.
  2. A read, and the user picked a tab still present: it stays, even when a new ask appears in the other one.
  3. A read that brings another ask (`askId` differs), nothing picked: the ask's tab.
  4. Any other read: the tab does not move, even when the ask is gone.
  5. The selected tab is no longer present: the ask's tab, else Ticket; nothing is picked any more.
- **FR-7 The keyboard (C7).** One Tab stop for the strip, on the selected tab. ← and → go to the previous and next tab
  and wrap, Home and End to the first and last; the tab reached is selected at once and counts as picked. The focus ring
  shows. The next Tab stop is the content of the tab, which scrolls with the keyboard.
- **FR-8 Scrolling.** Only the content between the tabs and the bar scrolls. A refresh never moves it; a tab that is
  selected opens at its top.

**Bottom bar**

- **FR-9 Always in view (C5).** Every button the ticket takes now, whatever the tab and the scroll: decisions, answers,
  actions. The bar is absent when there is nothing to offer or to say.
- **FR-10 Its order.** Left, quiet: the decisions, except the main one. Right: the answers when there are any; else the
  main decision (the core's first, unless it is *Abandon*); and *Take*, *Pause after this stage*, *Keep going*, *Stop
  now*. At most one filled button, the last on the right. Tab follows the screen. The labels, the confirmation of *Stop
  now*, and what hides or disables a button do not change, apart from FR-11.
- **FR-11 A click on an answer sends only words in view.** *Approve*, *Reply*, *Correct* and *Continue*:
  - the ask's tab is selected and `canSend(words)`: the words are sent, as today;
  - otherwise nothing is sent: the ask's tab is selected, the field is scrolled into view and takes the focus. Blank
    words show *Write your words first.* under the field until it is edited; the other problems keep their sentence.

  So these buttons are no longer disabled by an empty or invalid field; they still are while an answer or an action runs, and once
  sent. ⌘⏎ is unchanged: only in the field, only where there is one answer.
- **FR-12 What is said above the buttons.** The terminal hint, *Sent…*, a failure or refusal, a decision that opened
  nothing, the notes of the actions. They are in view whatever the tab.
- **FR-13 The terminal.** A decision's terminal opens in the bar, just above the buttons. Changing tab never remounts,
  resizes or closes it, and it keeps the focus rules of the decision spec.
- **FR-14 A short window.** The content keeps at least 96px. When the bar would need more, its terminal and messages
  scroll inside it; the row of buttons never does.
- **FR-15 Words left on a ticket that moved on.** A refused answer's words and reason stay in reach: the field sits at
  the top of the Ticket tab, its reason in the bar.

**Content**

- **FR-16 The Ticket tab (C4).** What is published, and nothing in place of what is not: need, value, criteria
  (numbered, with their count), notes (Markdown), *Your feedback* (with its count); then the record: Tracker, Asked by,
  Priority, Size, Written, Updated, Pull request (number, state, checks), Depends on, Worktree, Rounds, Cost. Written and
  Updated show a day, never an hour: Cohorte dates a ticket by the day. `notesCut`: *Shortened. The rest is in Cohorte.*
- **FR-17 The Plan tab.** At checkpoint 1: *The plan is ready*, the sentence of the answer spec, the summary; the
  criteria, the tasks per surface, the contract and the points that clash; *Your words*; then open questions, risks and
  what is taken for granted. Cohorte's reason shows only when it differs from the title. A `lead` ask puts what the lead
  asks first, then the field, then the plan if there is one. No ask: the plan alone, no field.
- **FR-18 The page keeps its states.** Loading, *Could not read this ticket*, and *Could not refresh this ticket*, which
  sits above the tabs so that it shows whatever the tab.

**Security**

- **SEC-1** Nothing is sent without a click or a chord, and never words the user does not have in view (FR-11). Selecting
  a tab, a refresh or a new ask sends nothing.
- **SEC-2** Notes come from a tracker, so they are untrusted. They go through `sanitize_lines` in the core and the
  existing `Markdown` component, which builds React nodes: no raw HTML, no image, no request. A link opens only on
  Ctrl/⌘-click, in the browser. Need, value, criteria, feedback and plan stay plain text.
- **SEC-3** No text of the ticket is put in the field or in a command.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- `detail.rs` (942 lines): its `mod tests` moves to `detail_tests.rs`, as `decide_tests.rs` did. Then `notes` through
  `lead_ask::prose` (it reports the cut), `feedback` through `texts`, and `pr`: `feature.pr`, else `ticket.pr` when it is
  exactly `#N` or `N`. Anything else in it is left out.
- The fallback is for display only: `Published.has_pr`, `merged`, the flow and `decide.rs` keep reading `feature.pr`.
- Tests: notes with headings, a list and a code block come back line for line; blank and missing are absent; 20000 has no
  `notesCut`, 20001 has it; control and bidi characters are removed; feedback in order, capped, a non-text entry skipped;
  `pr` from the feature wins, `#349` and `349` read, a URL or a word does not, and a ticket-only `pr` neither offers
  *Merge* nor changes a step; serde of the three fields.

### frontend

- `src/ui/TabStrip.tsx` with a pure `tab-strip.ts` (`nextTab(key, ids, selected)`): `role="tablist"`, roving `tabindex`,
  `aria-selected`, `aria-controls`, count with its accessible words, horizontal scroll that brings the selected tab into view. Built
  on the look of `Tab`; its current users do not change. The coming tabs of the epic reuse it.
- `src/lib/cohorte-tabs.ts` (pure): `CohorteTab`, `askTab`, `ticketTabs`, FR-6. `src/lib/cohorteStore.ts` (528 lines):
  the selected tab and whether it was picked, `pickTab`, and the request to focus the field; no other rule in it.
- `src/features/cohorte/`: `cohorte-steps.ts` (FR-1 to FR-3, pure) and `CohorteSteps.tsx`; `CohortePlanTab.tsx`;
  `CohorteTicketTab.tsx`; `CohorteBar.tsx` with a pure `cohorte-bar.ts` (FR-10, and FR-11 as *send* or *go to the
  field*); `cohorte-ticket.css`. `CohorteDetail.tsx` becomes the frame. `CohorteAnswer` splits into its field (in the
  tab) and its buttons and messages (in the bar). `answerView` drops the disabling of FR-11.
- `CohorteFlow.tsx`, and what only it used, is removed. `cohorte-detail.css` is shared with the epic, conversation and
  new ticket pages: only rules nothing uses any more leave it.
- `refocus`, `reveal` and `focusPanel` aim at the bar's first button and at the content of the selected tab.
- `src/demo/cohorte-fixtures.ts`: notes in Markdown, feedback, a pull request known only by the ticket, a long plan.
- Tests: each row of FR-2, with folded checkpoints, including checkpoint 2 after each step, and no `current`; FR-4, FR-5
  and each case of FR-6; `nextTab` with one, two and five tabs; FR-10 for every kind of ask and every action; FR-11: blank,
  too long or in the other tab sends nothing and asks for the field, in view and valid sends the words unchanged; days of
  FR-16. Render tests (`renderToStaticMarkup`): a tab with nothing is absent, one tab stop, notes hold no HTML from the source,
  an unpublished fact is absent. The checks of `cohorte-decisions-render.test.ts` move to the new components, none is lost.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI.**

## 8. Design brief

Frames 108 (Ticket) and 109 (Plan), with their light twins L108 and L109, win on layout. This section says what they do
not draw, and where the page departs from them. Standalone brief:
`specs/design/read-a-ticket-in-tabs-its-steps-on-one-line-and.md`.

- **Top**: padding 24/32/12, bottom rule. Ids row, title, steps, tabs. A step is a 16px state glyph and a 13px name, joined by 1px
  rules that fill the width; steps to do are muted; the current one is medium, in its state's colour, its words in mono 12px.
- **Tabs**: a plain strip with no track, the selected one on `--bg-selected`.
- **Content**: padding 24/32, two columns with a 32px gap, the right one 280px: the record in the Ticket tab; open
  questions, risks and what is taken for granted in the Plan tab.
- **Bar**: top rule, padding 12/32, 26px buttons, 8px gaps, messages above the row.
- **Narrow (C6)**, measured on the panel, not the window. The right column goes under the left one, the padding is 20px, the buttons wrap. When seven
  names do not fit, each step but the current one keeps only its glyph, its name in the tooltip and for a screen reader; the
  current name and words end in an ellipsis. The panel can be 360px wide: nothing overflows sideways.
- **Departures from the frames**: an ask that is not about the plan is drawn at the top of the Ticket tab, in its block of today without its
  buttons; the contract and the points that clash stay in the plan; *from Jira* beside the notes is not drawn, because Cohorte does
  not publish where they come from; *optional to approve* is not either, because words are required until FRAN-193.
- **States**: loading · read failed · refresh failed · nothing asked · asked · sending · sent · refused · terminal open.
- Both themes. Colour only for state: violet waits on the user, cyan runs, red failed or lost.

## 9. Acceptance criteria / DoD

- [x] C1 — Any ticket: its seven steps are on one line, the current one named with its state, checkpoints included
- [x] C2 — Under the steps, the tabs Plan and Ticket; no Plan tab when there is no plan and the lead asks nothing
- [x] C3 — A ticket that waits for me opens on the tab that holds what it asks; a tab I choose stays selected when the
  ticket is read again, even if it asks something new
- [x] C4 — The Ticket tab shows need, value, criteria, notes with their Markdown drawn, my feedback, who asked, priority,
  pull request and date; what is not published is absent
- [ ] C5 — In any tab, scrolled to any point, the buttons the ticket takes now are at the bottom · runtime
- [ ] C6 — At 720px wide, with the list beside it or not, every step, tab and button can be reached, in both themes · runtime
- [ ] C7 — With the keyboard alone: arrows, Home and End change tab, the focus is visible, and the content and every
  button can be reached · runtime
- [x] An answer is sent only from the tab that shows its words; otherwise the click leads to the field and sends nothing
- [ ] A decision's terminal opens above the buttons and survives a change of tab with what was typed in it · runtime
- [x] Notes that hold HTML, an image or a `javascript:` link run nothing and load nothing
- [ ] The epic page, the conversations and the new ticket form look and work as before · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] Frames 108, L108, 109 and L109 match, apart from the departures of §8 · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-29**

- Until the Decide and Question tabs exist, an ask that is not about the plan sits at the top of the Ticket tab.
- Until the Activity tab exists, the duration, cost, model and verdict of a step are in its tooltip.
- A click on an answer whose field is empty or in another tab leads to the field and sends nothing.
- Until FRAN-193, a decision's terminal opens just above the buttons, whatever the tab.

**Assumptions**

- Choosing the same ticket again in the list counts as opening it: the tab returns to what it asks.
- Notes are cut at 20000 characters: real ones pass 4000, the limit of the other texts.
- `Markdown` is imported from `features/conversation`, as the GitHub page does. It adds one import between features, a
  warning and not an error; moving the component to `src/ui` is another change.
- FRAN-196 (Sync) is framed in parallel and edits the same contract file. Whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-29 · review 1

- [x] HIGH · src/features/cohorte/CohorteActions.tsx:119 · quality · Keep the `ref`/`tabIndex={-1}` `.cohorte-actions` div mounted whenever `block` or `shown` exists, even with no buttons, so focus does not drop to `body` when a confirmed *Stop now* turns the block `stopping` (C7); `CohorteBar` still draws the row for it (hidden visually if empty). Test: with a `stopping` block the focus holder is still rendered. — fixed: holder stays mounted, empty row clipped (`CohorteBar.tsx`, `cohorte-ticket.css`), render test added
- [x] LOW · src/features/cohorte/cohorte-ticket.css:45 · quality · Inside the `max-width: 719px` container query, set `flex-shrink: 0` on `.cohorte-step:not(.cohorte-step--current)` so only the current step shrinks and ellipsizes. — fixed: as described, not seen on screen
- [x] LOW · src/ui/TabStrip.tsx:30 · quality · Query inside the effect (`list.current?.querySelector(...)?.scrollIntoView(...)`) instead of calling `button`, which adds a `react-hooks/exhaustive-deps` warning. — fixed: effect queries `list.current`
- [x] LOW · src/lib/cohorteStore.ts:556 · quality · Write `backToTickets = (): void`. — fixed: spacing
- [x] LOW · src-tauri/src/cohorte/detail.rs:534 · quality · Expand `\t` to four spaces in the notes string before passing it to `prose_cut`, leaving the other sanitized texts as they are. Test: notes with a tab-indented line in a fenced block and a tab-nested list item keep four spaces of indentation. — fixed: `detail.rs:536`, test `a_tab_in_the_notes_keeps_four_spaces_of_indentation`
- [ ] LOW · src/features/cohorte/CohorteFlow.tsx:1 · spec · Delete this unused stub and `src/features/cohorte/CohorteFacts.tsx` (spec §6 removes both; nothing imports them). — out of reach: the run's gate refuses deletion in a background run (`git rm` earlier; plain `rm` on 2026-12-29, after the developer allowed it) · needs: the developer to run `git rm -f src/features/cohorte/CohorteFlow.tsx src/features/cohorte/CohorteFacts.tsx` in the feature's worktree
- [ ] LOW · src-tauri/src/cohorte/detail.rs:561 · verification · Check non-empty `feedback` against what Cohorte publishes (`notes` is checked: a Markdown string in both `ticket show` and `autopilot --status`, read on real tickets 2026-12-29). — out of reach: no ticket of this project has any feedback, so the shape of an entry cannot be seen · needs: the `cohorte ticket show <id> --json` answer of a ticket that has feedback
