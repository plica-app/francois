---
feature_id: show-under-running-only-what-cohorte-is-working
title: Show under Running only what Cohorte is working on
status: shipped
branch: feat/show-under-running-only-what-cohorte-is-working
created: 2026-12-29
migrations: false
reviewed_base: 0a1bd77811a7a8f65e21355f9a09d03798d32160
reviewed_digest: 467127f48f011536
design_files: []
---

# Show under Running only what Cohorte is working on

Ticket: FRAN-190. Amends `specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list spec"), FR-7 rule 13 and
FR-11, and `specs/read-at-a-glance-what-each-cohorte-ticket-asks-o.md` ("the row spec"), FR-6.

## 1. Goal & user story

In the Cohorte view, *Running* lists only what Cohorte is working on, so a user can trust its count. A ticket that is in
progress in the tracker but that Cohorte never took sits in *Backlog* and says so. Titles read as plain text.

**Cause.** With no record of the ticket in Cohorte (`features[]` of the feed), the core falls back to the ticket's status
alone, and rule 13 sends `building` to *Running*. A pull from Jira gives that status to every issue in progress. Cohorte's
own screen lists such a ticket under *To do*.

## 2. Scope

**In**

- The lane of a ticket Cohorte has no record of, when its status is `building` or `framing`.
- The words on its row, on its epic's page and on its own page.
- Markdown marks taken out of ticket, epic and conversation titles.

**Out (non-goals)**

- A ticket with no record whose status is `checkpoint` or `pr`: its lane does not change.
- Offering *Take* on such a ticket: Cohorte refuses to take one that is `building`.
- Drawing Markdown (bold, code, links) anywhere, and marks in any text other than a title.
- Epics' lanes, the order inside a lane, what counts or notifies as waiting.

**Effect on the product**

- changed: Running lists only the tickets Cohorte is working on, or that are being framed in your own Claude Code session; its count leaves out the others.
- changed: A ticket in progress in the tracker that Cohorte never took is in the backlog, and says it is in progress in the tracker.
- changed: The titles of Cohorte tickets, epics and conversations are shown without their Markdown marks.

## 4. Data model & migrations

None.

## 5. CONTRACT

No shape changes in `contract/`: no channel, field or value. The lead updates two comments in
`contract/cohorte-tickets.ts`:

- `CohorteTicketRow.title`: "Sanitized by the core, without Markdown marks, ≤ 200 chars."
- `CohorteTicketRow.state`: add "`building` or `framing` on a `backlog` row: in progress in the tracker, never taken by
  Cohorte."

That second line is what the frontend relies on: the core sends such a pair in no other case.

## 6. Functional requirements & surface tasks

- **FR-1 Lane (C1, C3).** Rule 13 of the list spec becomes, for a ticket with **no record** in the feed:

  | status | lane |
  |---|---|
  | `discussion` `backlog` `framing` `building` | `backlog` |
  | `checkpoint` / `pr` / `done` `rejected` | unchanged: `needsYou` · `checkpoint` / `readyToMerge` / `done` |

  Rules 1 to 12 do not change and still come first. A ticket with a record goes by its phase as today, so one being framed
  in the user's own Claude Code session (record with phase `framing`) stays in *Running*. A record that carries no phase
  is still a record: its ticket keeps today's lane.
- **FR-2 Row (C2).** Such a row reads `<key or name> · in progress in the tracker`, in the neutral tone, with the static
  glyph of *Backlog*. The words come from `lane === 'backlog'` and `state` `building` or `framing`.
- **FR-3 Epic page.** The same ticket in its epic's list says *in progress in the tracker*, in place of *to do* or *waits
  for …*, so that it agrees with the list.
- **FR-4 Ticket page.** Where the page says why a ticket has no action, it says: *In progress in the tracker. Cohorte can
  take it once it is back in the backlog.* No step of its flow is shown as running.
- **FR-5 Titles (C4).** Marks are removed in the core, everywhere a `title` of the contract is filled: ticket rows and
  detail, epic rows and detail, the tickets of an epic, conversations. The rules are those of Cohorte's own screen:

  | Written | Shown |
  |---|---|
  | `` `code` ``, any number of backquotes on each side | the code, exactly as written: marks inside it stay |
  | `**bold**` | `bold`, its own inner marks removed |
  | `*word*`, `_word_` | `word` |
  | `[label](url)`, `![label](url)` | `label (url)`; only `label` when both are equal |
  | `<https://…>` | the address |
  | a backslash before one of `* _ ` [ ] \| #` | that character alone |

  Everything else is left as it is: `**/*.ts`, `2 * 3 * 4`, `snake_case_name`, `__init__`, `<id>`, `#12`, a mark with no
  partner. `*` and `_` are marks only when they do not touch a letter, digit, `/` or `*` on their outer side, and touch
  no space on their inner side.

  Order: control characters out, then the marks, then the cut at 200 characters, so that a mark is never cut in half. The
  text read is bounded first (2,000 characters). A title left blank falls back to the id, as today. Ids and keys are never
  passed through it.

### core

- `src-tauri/src/cohorte/lane.rs`: FR-1. `Facts` says whether the ticket has a record, set by `ranked` and by
  `detail::read_detail`; `classify` stays the one table for the lane, the ask and the flow.
- `flow.rs`: a ticket with no record and status `framing` has its *Plan* line `todo`, as `backlog` has. `building` still
  names no line.
- New `src-tauri/src/cohorte/title.rs`: the one function of FR-5 and its tests, a single bounded pass, no new dependency.
  Used by `lane.rs`, `detail.rs`, `epic.rs` (three places) and `talk.rs` (the title only, `need` stays as typed).
- Tests first: each status with and without a record; a record without a phase; a record in `framing` with no driver (own
  session); a question and a `lost` wait still win; the detail of a `building` ticket with no record has no action and no
  running line; every row of FR-5, each text left alone, the ticket's own example (``CLI: `francois sessions --parent <id>`
  always returns an empty list``), nested marks, a mark across the 200th character, a hostile long title.
- `hub_tests.rs`, `a_hello_read_through_the_launcher_fills_the_lanes`: `run-1` gets a record in `autopilot`, and a second
  `building` ticket without one lands in *Backlog*. Do not only change the expected lane.

### frontend

- `src/features/cohorte/cohorte-list.ts`: FR-2 in `askLabel`, with the test for "in progress in the tracker" exported once
  and reused by `cohorte-epic.ts` (FR-3) and `cohorte-actions.ts` (FR-4, words in `WORDS`).
- `src/demo/cohorte-fixtures.ts`: one `backlog` ticket in state `building`.
- Tests first: the words for `building` and `framing` in *Backlog*; `framing` in *Running* still says *framing*; tone and
  glyph; the running count; the epic page with and without a blocker; the reason on the ticket page.
- No component, no CSS.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

> full brief: specs/design/show-under-running-only-what-cohorte-is-working.md

No new frame: the row, its second line and its glyphs are those already built. Only words change.

- **Backlog row:** *FRAN-12 · in progress in the tracker*, neutral text, the pending glyph, no pulse.
- **Ticket page:** the reason line keeps the place and the style it has for a ticket in discussion.
- **States and width:** as in the row spec. The name is cut first; the words stay readable at 720px. Both themes.

## 9. Acceptance criteria / DoD

- [x] C1 — A `building` ticket with no record in Cohorte is in *Backlog*, not in *Running*, and the running count leaves it out
- [x] C1 — So is a `framing` one with no record
- [x] C2 — Its row says *in progress in the tracker*, with the static glyph of *Backlog* and the neutral tone
- [x] C3 — A ticket with a record in a working phase is still in *Running*
- [x] C3 — So is a ticket being framed in the user's own Claude Code session
- [x] C4 — A title with backquotes, bold, italics or a link shows its whole text without the marks, in the list and in the detail
- [x] C4 — `**/*.ts`, `snake_case_name` and `<id>` are left as written
- [x] The epic page and the ticket page say the same thing as the row
- [x] No payload shape changes; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] The row holds at 720px wide, in both themes · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Approved by the developer with the plan at CP1 (2026-12-29)**

- `framing` with no record goes to *Backlog* too. Cohorte writes its record before it sets that status, so such a ticket
  is not being framed; its own screen lists it under *To do*.
- `checkpoint` and `pr` with no record keep their lanes. The ticket is about *Running*, and a Jira issue in review is
  shown under *Ready to merge* today.
- The ticket page gets a sentence (FR-4). Without it, a ticket that leaves *Running* would show nothing where it says today
  that Cohorte does not offer to pause it.
- A link in a title keeps its address, as in Cohorte's screen: "the text is whole".

Read in Cohorte 1.15.3 as installed: `take` accepts `backlog` and `framing` only, and its screen groups every ticket without
a record that is not to validate, done or rejected under *To do*.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation
