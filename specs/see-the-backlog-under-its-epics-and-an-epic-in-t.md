---
feature_id: see-the-backlog-under-its-epics-and-an-epic-in-t
title: See the backlog under its epics, and an epic in tabs
status: shipped
branch: feat/see-the-backlog-under-its-epics-and-an-epic-in-t
created: 2026-12-31
migrations: false
reviewed_base: 5027413583b95865074d640b650094c7fd4dcc07
reviewed_digest: 5309518b97301399
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-49892
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-50840
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-50402
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=554-51089
---

# See the backlog under its epics, and an epic in tabs

Ticket: FRAN-200 (epic FRAN-191). Amends the epic rows and page of `start-pause-or-stop-an-epic-run-from-the-view` ("the
epic spec") and the Backlog of `see-my-cohorte-tickets-and-how-many-wait-for-me` ("the list spec"). Reuses the page frame
of `read-a-ticket-in-tabs-its-steps-on-one-line-and` ("the tabs spec").

## 1. Goal & user story

A developer with several epics in Cohorte sees today one flat backlog, where nothing says which epic a ticket belongs to
or how far the epic is. They now read the backlog epic by epic, in the order of Cohorte's own screen, and open an epic on
a page made like a ticket's, with its buttons always at the bottom.

## 2. Scope

**In**

- The Backlog grouped under its epics, folded and unfolded, one line per epic and per ticket.
- The tracker key in place of the long id: list, ticket page, epic page, an epic's order.
- The epic page in two tabs, *Tickets* and *Goal*, with a bottom bar.
- The grouping needs Cohorte 1.18.0, whose feed says each ticket's epic, priority and dependencies.

**Out (non-goals)**

- Grouping under *Done*, *Needs you* or *Running*. Changing a ticket's order or epic.
- Epics in the sessions list, the counts, the notifications or the palette (unchanged: never there).
- Of the frames: *Run by* and *$6.20 today* (not published), decisions *per ticket* (Cohorte publishes a total).
- Remembering the folds after the app is closed.

**Effect on the product**

- added: See the backlog of Cohorte under its epics, each with how many of its tickets are done, and fold the ones you do not follow.
- added: See at a glance which tickets of the backlog wait for another one, and which one.
- added: Read an epic's goal, its value and who asked for it on a tab of its page.
- changed: The backlog follows the order of Cohorte's own screen: priority, then what nothing holds back.
- changed: A ticket or an epic with a tracker key shows it in place of its long id everywhere in the Cohorte view.
- changed: The buttons of an epic stay at the bottom of its page.

## 4. Data model

Nothing is stored. No migration.

## 5. CONTRACT

Same domain, same file: `contract/cohorte-tickets.ts` is extended. No new command, event or error code. Texts are sanitized
plain text.

```ts
export interface CohorteTicketRow {
  // …existing fields, unchanged
  /** The epic it belongs to: the `id` of an entry of `epics` in the same project. Absent: none, or not `grouped`. */
  epic?: string;
  /** Ids of the tickets it depends on that are listed and not over, ≤ 50. Absent when there is none, or not `grouped`. */
  waitsFor?: string[];
}

export interface CohorteProjectState {
  // …existing fields, unchanged
  /** Only with read 'ready'. True: this Cohorte (1.18) says which epic each ticket belongs to. */
  grouped?: boolean;
}

export interface CohorteEpicRow {
  // …existing fields, unchanged
  /**
   * In a `grouped` project: 'done' once the epic is over, else 'backlog', its run going or not (`run.running` says it).
   * Elsewhere: as before.
   */
  lane: 'running' | 'backlog' | 'done' | 'unknown';
  /** Of all its tickets, the rejected ones left out. Present iff its project is `grouped`. */
  progress?: CohorteEpicProgress;
}

export interface CohorteEpicProgress {
  done: number;
  total: number;
}

export interface CohorteSnapshot {
  // …existing fields, unchanged. The order inside *Backlog* is FR-4's for `tickets` and FR-3's for `epics`.
}

export interface CohorteEpicTicket {
  // …existing fields, unchanged
  key?: string; // ≤ 40
}

export interface CohorteEpicDetail {
  // …existing fields, unchanged
  value?: string; // why it is worth it, line breaks kept, ≤ 4000
  requester?: string; // ≤ 200
  priority?: string; // Cohorte's word, ≤ 40
  createdAt?: number; // epoch ms, the day it was written
  progress: CohorteEpicProgress; // from the same read as `tickets`
}
```

What Cohorte 1.18 publishes for each ticket of the feed's `hello` (read in its schema and source):
`parent: string | null`, `priority: 'high' | 'medium' | 'low'`, `dependsOn: string[]`, `key: string | null`. The schema is still
`cohorte.watch-event/1`. An older feed has no `parent` property at all, on any ticket.

## 6. Functional requirements & surface tasks

**The groups (C1, C2, C4, C9)**

- **FR-1 Grouped or not.** A project is `grouped` when at least one ticket of its feed's `hello` has the **property** `parent`,
  even null. Decided on the raw JSON: a missing property and a null one must not read the same. Else nothing of FR-2 to
  FR-7 applies to it: its rows, its epics, their lanes and their order are exactly today's.
- **FR-2 Which epic.** A ticket belongs to its `parent` when an epic of the same project has that id. A parent that is not
  listed, or is not an epic: no epic.
- **FR-3 The epics of the Backlog.** Every epic of a grouped project that is not over has its line there, whatever its run or
  its status. *Over*: all its tickets are done; with no ticket, its own status is `done` or `rejected`. The run does not count.
  Sorted by project name, then the number at the end of its key (no key last), then id. An epic over is in *Done*, as today.
- **FR-4 The tickets of the Backlog** keep the lane rules of today: only the order changes, and is Cohorte's own screen's:
  project name; priority (high, medium, low; anything else is medium); those that wait for none before those that do; the
  number of its epic's key; the number of its own key (no key last); id. The same order applies on the epic page to the tickets outside the run.
- **FR-5 Progress** counts the tickets of FR-2, the rejected ones left out. *Done*, for progress, *over* and *waits for* alike, is
  Cohorte's rule: the phase or the status is `done`, or the status is `rejected`. An abandoned ticket is not done.
- **FR-6 How it is drawn.** In *Backlog*: the epics with their tickets under them, then *Without an epic* with the rest. An epic with
  nothing left to do in *Backlog* keeps its line, with nothing under it. With no epic line in view, the tickets are listed
  without the *Without an epic* line. *Needs you*, *Running*, *Ready to merge*, *Done* and *Unknown* are not grouped and
  keep their two-line rows.
- **FR-7 Projects of both kinds in view** (*All projects*): the rows of the projects that are not grouped come first, as today;
  then the epics; then *Without an epic*, which never holds a ticket of theirs.
- **FR-8 The count of the lane** is its tickets, folded or not. A grouped epic is a heading: it is not counted.

**The lines (C1, C3, C5, C6)**

- **FR-9 An epic's line** has two buttons, both Tab stops: the caret, which folds and unfolds (`aria-expanded`), and the rest of
  the line, which opens its page. One never does the other. *Without an epic* is a single button that folds.
- **FR-10 Folds.** All open at first. Kept per project and epic for as long as the app runs, through refreshes, a change of
  project and leaving the view; not on disk. Folding never closes the ticket or the page on the right.
- **FR-11 A ticket's line**: state glyph, title, then its name. Muted when `waitsFor` is present; its tooltip then says *Waits for AGD-44*.
  A backlog ticket that has words of its own today (*discussion*, *in progress in the tracker*) keeps them on its line (§8).
- **FR-12 Names.** `key`, else the id: on every row, in the head of the ticket and epic pages, in an epic's order, in *after …*,
  *waits for …* and *Depends on*. The id stays in the tooltip. A name with no key is cut with an ellipsis.

**The epic page (C7, C8)**

- **FR-13 The frame** is the ticket page's: head and tab strip at the top, the chosen tab scrolling, a bar at the bottom that
  holds every button, its line and its confirmation, on both tabs.
- **FR-14 Tabs.** *Tickets*, with the number of its tickets, then *Goal*. An epic opens on *Tickets*. A tab the user picked
  stays through refreshes; another epic opens on *Tickets* again. Same keys as the ticket's strip (`src/ui/TabStrip.tsx`).
- **FR-15 *Tickets*:** figures, order, and on the right the facts of the run; without a run, the order alone.
- **FR-16 *Goal*:** the goal, the value, and on the right the record: Tracker, Asked by, Priority, Tickets (*0 of 5 merged*),
  Written. What Cohorte does not give is left out. Neither goal nor value: *Nothing is written for this epic yet*.
- **FR-17 The shortcut.** *Start the run*, when it is the only button of the bar, shows ⌘⏎ and takes it (Ctrl+⏎ too). It does what the
  click does: it opens the confirmation, with the focus on *Cancel*. **It never starts a run by itself**, and no shortcut confirms.
  Two buttons, a confirmation open, or an action in flight: no shortcut shown, none taken.
- **FR-18 Where it is heard:** while the epic page is on screen, with the focus in the Cohorte view or nowhere. Never from a
  field, a dialog, the approval zone, with the palette or a modal open, on a repeated key, or while composing a character.

FR-3 to FR-6, FR-8, FR-9 and FR-11 of the epic spec are unchanged (what is offered, the commands, the fresh read, the figures).
FR-17 replaces *No keyboard shortcut sends any of them* of its FR-7: still true, a shortcut only opens the question.

**Security**

- **SEC-1** No new command and no new argument. `parent`, `dependsOn`, `priority` and `key` are read, compared and drawn, never
  put in an argv. Every text goes through `sanitize` and is drawn as plain text.
- **SEC-2** Bounded: a ticket that depends on itself, a cycle, an unknown id or a wrong type changes the order at most.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- `document.rs`: `Ticket` gains `parent`, `priority`, `dependsOn`, read loosely as `key` is; `Document` gains the sign of FR-1.
- New `backlog.rs`, pure: FR-1 to FR-5 (done, over, epic of, waits for, progress, the two orders), on the document. `lane.rs`
  (910 lines) and `epic.rs` only call it: `lane::ordered`, `epic::rows` and `epic::ordered`. Ordering stays total with projects of both kinds.
- `epic.rs`: the new fields of `CohorteEpicDetail` from the `ticket list` it already reads, with `detail.rs`'s readers (`prose`, `day_or_instant`).
- `mod.rs`: `grouped` on the project state, beside `talks`.
- Fixture `fixtures/v1.18.0/hello-epics.synthetic.ndjson`, written from the shape in §5: two epics, one running; a done, a
  rejected and an abandoned ticket; a blocked one; one without an epic; one without a key; one with an unlisted parent. No real path, name or email.
- Tests: `parent` absent, null, a string, a wrong type; a feed of 1.16 whose snapshot is byte for byte today's; each key of
  FR-4 and FR-3 alone; a dependency done, rejected, unlisted, on itself, in a cycle; an epic with every ticket over, with none, with
  only rejected ones, its run `done` with a ticket left; two documents of both kinds; every new field of the detail present, missing, ill-typed; serde.

### frontend

- `src/lib/cohorte-rows.ts`: the name helper of FR-12, used by every place that shows an id. `cohorte-flow.ts` *Depends on* included.
- `src/features/cohorte/cohorte-backlog.ts` (new, pure): FR-6 to FR-8 and FR-11. `cohorte-list.ts` keeps `epics` and `rows` whole in
  each group, so `cohorte-panel.ts` finds a chosen row that is folded; the backlog's tree is beside them.
- `CohorteBacklog.tsx` (new): the epic, ticket and *Without an epic* lines; `CohorteView.tsx` draws it for *Backlog*. `cohorte-backlog.css`.
- `src/lib/cohorteEpicStore.ts`: the folds and the picked tab. `cohorteStore.ts` (967 lines) is not touched.
- `CohorteEpicDetail.tsx` on the frame of `cohorte-ticket.css`; its tabs in `CohorteEpicTickets.tsx` and `CohorteEpicGoal.tsx`;
  `CohorteEpicActions.tsx` becomes the bar. The FR-17 and FR-18 rule is a pure function, reusing `isSendChord`.
- *waits for …* on the epic page follows the row's `waitsFor` in a grouped project, so the page and the list agree.
- `src/demo/`: PROJECT_ORBIT grouped, with a running epic, one never started, one with nothing left in *Backlog*, tickets without an epic, a
  ticket without a key; PROJECT_LEDGER stays an older Cohorte.
- Tests: each rule of FR-6 to FR-8; a project not grouped draws what it draws today; fold, refresh, fold kept; choosing never folds and
  folding never chooses; a chosen ticket under a folded epic keeps its page; names with and without a key, in each place; tabs kept and
  reset; the shortcut in each case of FR-17 and FR-18, and that it calls no action; the record with each line missing. Render tests: no HTML from a title or a goal.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI. No stage can run `cohorte watch`: the gate refuses it. The
fixture is the only source of the feed's shape.**

## 8. Design brief

Frames 112 (`554:49892`, light `554:50840`) and 113 (`554:50402`, light `554:51089`) win on layout; this section wins on content.

- **Epic line**, 34px: caret 8px at 12px, title 13px medium at 28px, then on the right, Geist Mono 11px, the name and `3/6`. The chosen
  one on `--bg-selected`. Its tooltip has the title and, with a run, *Running · 1 waits for you*.
- **Ticket line**, 32px: glyph 16px at 44px, title 13px at 68px, name on the right. Muted title when it waits. Words of its own: muted,
  11px, before the name: *discussion*, *in tracker* (tooltip *In progress in the tracker*).
- ***Without an epic***: as an epic's line, muted, its ticket count on the right.
- **All projects**: the project's tile on an epic's line and on the tickets under *Without an epic*, not on the tickets under an epic.
- **Epic page**: head 24/32/12px: name, tags `epic` and `6 tickets`, right `2 at a time · $14.20`, title, strip. Body: left flexible, right 280px,
  32px gap; one column when narrow, the right column under. Bar: the line on the left, the buttons on the right.
- **Buttons**: *Pause*, *Keep going* secondary; *Stop…* danger; *Start the run* `primary` (ivory).
- **Departures from the frames**: *Start the run* is ivory, not violet (violet is a session or a ticket that waits for you); decisions as a total;
  no *Run by*; the words of FR-11.
- **States**: reading · could not read · could not refresh · no ticket yet · nothing written · every hold and line of the epic spec's §8.
- Both themes, 720px. Titles are cut with an ellipsis, the name and the progress are not (a long id is). Every button of the bar wraps rather than leaves the screen.

## 9. Acceptance criteria / DoD

- [x] C1 — Each epic in Backlog is one line with its name and progress (3/6), its tickets to do under it, one line each
- [x] C2 — A running epic's line is in Backlog with the tickets it has left; its tickets that run or wait for me are in Running and Needs you, which are not grouped
- [x] C3 — Folding an epic's line hides its tickets and stays folded while the list refreshes; opening its page is a separate button; both work with the keyboard
- [x] C4 — Tickets with no epic come last, under *Without an epic*
- [x] C5 — A ticket that waits for another is muted; tickets are in the order of FR-4, epics in that of FR-3
- [x] C6 — A ticket or an epic with a tracker key shows it in place of its id in the list, on its page and in an epic's order; without one, the id
- [x] C7 — The epic page has the tabs *Tickets* (figures, order, facts of the run) and *Goal* (goal, value, record); its buttons stay at the bottom
- [x] C8 — *Start the run* alone shows and takes ⌘⏎, which opens its confirmation and starts nothing; with two buttons no shortcut is shown or taken
- [x] C9 — With a Cohorte older than 1.18.0 the list is as before, and nothing says a ticket is without an epic, also beside a newer one
- [ ] C10 — 720px wide, both themes: no text cut without an ellipsis, every button reachable · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green; no file added to the oversized baseline
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] The frames match, apart from the departures of §8 · runtime
- [ ] On a real project with Cohorte 1.18, the Backlog has the epics, the order and the progress of Cohorte's own screen · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-31**

- The words *discussion* and *in tracker* stay on a Backlog line, muted, before the name; the full words are in the tooltip.
- *Start the run* is ivory, not the frame's violet.
- The 1.18 fixture is synthetic; the list is compared once with Cohorte's own screen before the merge (§9).

**Assumptions**

- Progress is Cohorte's count of the epic's tickets; *Merged 3 of 6* on the page is the run's. They differ when a ticket was added since.
- Cohorte's screen breaks a last tie by the date of the last change, which its feed does not give: here the id does.
- *Without an epic* alone, with no epic in view, would be a heading over everything: it is not drawn (standing decision 2026-08-20 · ui).
- The epic page works with an older Cohorte too: its tabs need nothing of 1.18.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

- 2026-12-31 — 3 findings (1 critical, 2 low), all fixed

### PR checks — round 1 (2026-12-31)

- 2026-12-31 — 1 finding (`ci / rust (windows-latest)`, a test fixture), fixed from the CI log, not reproduced here (Windows only; `cohorte::confirm_tests` passes on macOS): `asking` in `src-tauri/src/cohorte/confirm_tests.rs` now discards `cat`'s stderr
