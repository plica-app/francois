---
feature_id: see-what-there-is-to-decide-in-a-decide-tab
title: See what there is to decide in a Decide tab
status: shipped
branch: feat/see-what-there-is-to-decide-in-a-decide-tab
created: 2026-12-30
migrations: false
reviewed_base: ffff75f9b8f3593ad3ec44fc872c4a802ea0e4f6
reviewed_digest: 935a4484a8190b9b
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-47766
---

# See what there is to decide in a Decide tab

Ticket: FRAN-198 (epic FRAN-191). Amends the ticket page of `read-a-ticket-in-tabs-its-steps-on-one-line-and` ("the
tabs spec") and `approve-a-plan-reply-to-the-lead-and-answer-chec` ("the answer spec"). Uses the detailed read of
`read-what-a-ticket-changed-in-a-changes-tab` (FRAN-199, "the Changes spec") and is built after it.

## 1. Goal & user story

Before a ship, a stop or a red pull request, a developer opens a Cohorte ticket and reads what is proven, what is not,
what was decided for them and what failed, then decides from the same page. Today Francois only gives Cohorte's reason.

## 2. Scope

**In**

- A *Decide* tab on the ticket page, fed by what Cohorte 1.16.0 publishes in `ticket show <id> --detail`.
- *Repair*, a button on a pull request whose checks are red, confirmed in place.
- *Correct…* at checkpoint 3, typed in the ticket's terminal (Cohorte takes it from a person only).

**Out (non-goals)**

- *Ship*, *Merge* and the other decisions without a terminal, and approving with nothing typed (FRAN-193).
- Questions and permission requests: they stay in the Ticket tab (FRAN-194).
- The list of files and their diff (FRAN-199), the stages and the review's findings one by one (FRAN-197).
- The list, the counts, the notifications and the epic page: a red pull request stays in *Ready to merge*.

**Effect on the product**

- added: Before shipping a Cohorte ticket, read which criteria are not proven and why, which are proven, what was decided
  for you, what the review left aside, the size of the changes, the cost and the time.
- added: When a Cohorte ticket stops on open points or on items no stage can do, read what each one is and what it needs
  from you.
- added: When the checks of a Cohorte ticket's pull request fail, read which jobs failed and their first errors, and let
  Cohorte repair them, or read why it cannot.
- added: At checkpoint 3, tell a Cohorte ticket what to correct, in its terminal.

## 4. Data model

Nothing is stored. No migration.

## 5. CONTRACT

Same domain, same file: `contract/cohorte-tickets.ts` is extended. `CohorteTicketMore` is the answer of
`francois:cohorte:ticketMore` (Changes spec); this ticket adds two fields to it and one command.

```ts
export interface CohorteTicketMore {
  // …`changes`, from the Changes spec, unchanged
  /** Present when Cohorte publishes something to decide. */
  decide?: CohorteDecide;
  /** Present when Cohorte says the checks of the pull request are red. */
  red?: CohorteRedChecks;
}

/** Texts are sanitized plain text, line breaks kept, ≤ 4000; lists ≤ 100, unless said otherwise. */
export interface CohorteDecide {
  /** When the checkpoint it is about was opened (epoch ms), read in the same answer. Compared with `ask.since`. */
  since?: number;
  /** Cohorte says the ticket is ready to ship: shipping confirms `choices`. */
  ready?: true;
  /** Something Cohorte could not read, in its words. The figures below are then not the whole truth. */
  unread?: string;
  /** Open points of a stop. */
  points: { kind?: string; where?: string; what: string; needs?: string }[];
  /** Items no stage can do. */
  items: { item: string; why?: string; needs?: string }[];
  criteria: CohorteProof;
  choices: { question: string; chosen: string; why?: string }[];
  /** Small choices made without a question, when > 0. Only counted. */
  smallChoices?: number;
  /** What the review left aside. Absent: Cohorte does not say, never "nothing". */
  leftAside?: { counts: { severity: string; n: number }[]; first?: string };
  costUsd?: number;
  /** Absent: not published, never 0. */
  workMs?: number;
  waitedMs?: number;
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

/** `total` = notProven + proven + unknown. Worked out by the core; what does not add up goes to `unknown`. */
export interface CohorteProof {
  total: number;
  notProven: number;
  proven: number;
  /** Neither said proven nor said not proven. */
  unknown: number;
  /** Those of `notProven` that Cohorte describes; the others are only counted. */
  open: { text: string; why?: string; deferred?: true }[];
  /** Cohorte names the proven ones by id. `text`: from the plan, absent when the plan has no such id. */
  provenIds: { id: string; text?: string }[];
  /** What proved them, all together ("tests", "review"). Cohorte does not say it for each one. */
  provenBy: string[];
}

/** What Cohorte can do about red checks. `unknown`: a word this build does not know. */
export type CohorteRepair =
  | 'start' // *Repair* is offered
  | 'ask' // the ticket waits at checkpoint 2: *Continue* repairs
  | 'off' | 'other' | 'gone' | 'unpushed' | 'late' | 'elsewhere' | 'unknown'; // it cannot, and why

export interface CohorteRedChecks {
  pr: number;
  /** `errors`: the first lines of each, ≤ 20 × 1000. `why`: Cohorte's words when it has no error to show. */
  failed: { name: string; tookMs?: number; errors: string[]; why?: string }[];
  /** Jobs that neither passed nor failed, with Cohorte's word. */
  other: { name: string; conclusion: string }[];
  /** Absent: not known. */
  passed?: number;
  repair: CohorteRepair;
  /** Cohorte's own words, ≤ 1000. */
  note?: string;
  cut?: true;
}

// francois:cohorte:repair — lets Cohorte repair the red checks. invoke('cohorte_repair', payload), ≤ 90 s (30 s read, 60 s run)
export interface CohorteRepairRequest {
  projectId: ProjectId;
  id: string;
  /** `red.pr` on screen. Another one in the fresh read: nothing is started. */
  pr: number;
}
/** ok: Cohorte accepted; the state is read from Cohorte, never from this answer. Codes as for CohorteActResponse. */
export type CohorteRepairResponse = Result<null>;
```

`CohorteTicketAsk.answers` is `[]` at checkpoint 3. `CohorteDecision` gains `'correct'`, offered there between `ship` and
`abandon`. `repair` is `start` only in the phase `pr`. No new event or error code.

## 6. Functional requirements & surface tasks

**The tab**

- **FR-1 When it is there (C5).** *Decide* is the first tab, present when `more.decide` or `more.red` is. An older
  Cohorte, a failed detailed read or a schema of another major: no tab, and the page is exactly today's.
- **FR-2 Where the ask is.** With the tab present, a `checkpoint` ask other than 1 and a `failed` ask are drawn in
  *Decide*, with their count *1*, no longer in *Ticket*. Every other ask keeps its tab.
- **FR-3 Which tab opens.** The rules of the tabs spec (FR-6), with *Decide* as the ask's tab under FR-2, and as the tab of
  a ticket that asks nothing but has red checks. Such a ticket has no count.
- **FR-4 No jump.** On the first read of a ticket at checkpoint 2 or 3, failed, or with a pull request, the tabs and the
  content wait for the detailed read (≤ 10 s) behind the page's loader; the head, the steps and the bar do not. If it
  brings nothing by then, today's page shows, and *Decide* may still appear later without being selected. A later read
  that fails never empties the tab.
- **FR-5 Never an old account.** `decide` is drawn only when `decide.since` equals `ask.since`. Otherwise the tab shows
  Cohorte's reason and *Reading what there is to decide…*, until the next detailed read lands; if that one fails, *Could not
  read what there is to decide.*

**What it says**

- **FR-6 Order.** Left: title and Cohorte's reason; `unread`; the red checks; open points; items no stage can do; not
  proven; not known; decided for you; proven; the field for the user's words. Right: changes, left aside by the review,
  cost and time. A section with nothing is absent, except FR-7.
- **FR-7 Unknown is said (C4).** `unread` shows first, as *Cohorte could not read everything* and its words. `unknown` > 0 has its own section,
  *Not known*, *n of N criteria*, never under *Proven*. With `total` 0: *What is proven is not known* when `unread` or `ready`;
  otherwise nothing, because a stop can come before anything was checked.
- **FR-8 Criteria (C1).** *Not proven* · *n of N criteria*: text, then why, then *you deferred it* when `deferred`; the ones
  only counted read *and N more*. *Proven* · *n of N criteria*: the plan's text, else the id; under the heading, *Proven by
  tests, review* once for all.
- **FR-9 Decided for you (C1).** Question and chosen answer on one line, why under it; the heading adds *shipping
  confirms them* only when `ready`. `smallChoices` closes the section: *and N small choices made without a question*.
- **FR-10 A stop (C2).** Each point: what it is, where, and *Needs from you:* with Cohorte's words. Each item: the item, why no
  stage can do it, and the same line. No `needs`: *Cohorte does not say what it needs.*
- **FR-11 Beside (C1).** Changes: files, then each part with its lines added and removed, from `more.changes`; its `error`:
  *The changes could not be read.* Left aside: counts by severity and the first one. Cost, work, waiting for you; one not published is absent.
- **FR-12 Red checks (C3).** *#352: 2 jobs failed*, or *#352: the checks did not pass* with no failed job; *n passed* when known. Each failed job: name, duration, its first errors in the
  code face, else `why`, else *Cohorte could not read its errors.* Then the jobs that did not finish, with Cohorte's word.
  Under them, how it can be repaired (FR-13, §8).

**Acting**

- **FR-13 Repair (C3).** Offered only for `repair: 'start'`, which the core gives only when the ticket's phase is `pr` and
  `red.next` is `start`. At checkpoint 2 `red.next` `start` reads as `ask`: `cohorte autopilot` there only asks the
  question again, so there is *Continue*, never *Repair*, and the core refuses a repair. The first click asks in place, *Repair the pull request? Cohorte starts agents, which
  costs money, and may push to it.*, with *Cancel* focused; the second sends one `cohorte_repair`. Escape and a
  click elsewhere cancel, as for *Stop now*. For `ask` there is no such button: *Continue lets Cohorte repair it*, and *Continue* works as
  at any checkpoint 2, with the user's words. For any other value the reason of §8, no button. *Repair* is never the
  filled button when *Merge* is offered: it sits just before it.
- **FR-14 What a repair runs.** The core makes a fresh detailed read; it must still say `start` for the same `pr`, else *The ticket has
  moved on. Nothing was done.* Then `cohorte autopilot <feature> --detach --json --no-interactive --project <root>`,
  through the runner of `act.rs`: one run at a time per ticket, never killed, its answer read as a *Take*'s. It never carries a note.
- **FR-15 Correct at checkpoint 3.** `checkpoint <id> correct` is refused there without a terminal (exit 5, kind
  `person`), like approve. So there is no answer, no words field and no ⌘⏎: *Correct…* is a decision that opens the
  ticket's terminal as *Ship…* does (`checkpoint <feature> correct --detach`). *Ship…* stays the filled button, last on
  the right, *Correct…* just before it. Checkpoint 2 does not change.
- **FR-16 The state on screen** changes only when Cohorte reports it. After a repair both reads run again.

**Security**

- **SEC-1** Job names, errors and points come from a CI or an agent: untrusted. They are sanitized in the core
  (`sanitize`, `sanitize_lines`), drawn as plain text, never as Markdown, HTML or links.
- **SEC-2** A repair needs two clicks on a visible button. No key chord, refresh or event starts one. No text of the ticket goes into its argv.
- **SEC-3** Francois never sends a note the user did not type (standing decision): that is why FR-13 has no button for `ask`.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- New `decide_detail.rs`, pure: `detail.decide` and `detail.red` into the contract. Criteria: `notProven` = `criteria.open`, `proven` =
  `proven.n`, each cut to what is left of `total`, the rest `unknown`; `unread` never adds to `proven`. A `next` it does
  not know, or none: `unknown`. A part of the wrong type is left out; `decide` or `red` that is not an object is absent.
- `ticketMore`'s reader (Changes spec) calls it. New `repair.rs`: a `Request` whose check is the detailed read. `act_with`
  takes the read as a parameter instead of a second runner.
- `answer.rs`: nothing is answered at checkpoint 3. `decide.rs`: the decision `correct` there.
- Fixtures under `fixtures/v1.16.0/`: `ticket-detail-reservations.json` is a real stop on an open point, shortened. The others are
  named `.synthetic` and written from `ticket-detail.schema.json`, which stays beside them.
- Tests: each field present, missing, null, of the wrong type, too long; counts that do not add up; each `next` and a new one; an answer of 1.15 and
  of another major; a repair for each `next`, another `pr`, a busy ticket, a refusal; its argv, WSL included; serde of every shape.

### frontend

- `src/lib/cohorte-tabs.ts`: `'decide'`, FR-1 to FR-4, pure. `askTab` and `ticketTabs` take the detailed read, which stays in the
  store of the Changes ticket. Their callers follow.
- `src/lib/cohorteStore.ts` (583 lines): the repair and its confirmation, no other rule. `cohorteRepair` in `src/lib/api.ts` (949 lines: if
  the Changes ticket brought it near 1000, the Cohorte wrappers move to `src/lib/cohorte-api.ts`).
- `src/features/cohorte/`: `cohorte-decide.ts` (pure: sections, words, FR-5 to FR-13), `CohorteDecideTab.tsx`,
  `CohorteRedChecks.tsx`, `cohorte-decide.css`. The ask block and the answer field are reused as they are. `cohorte-bar.ts`: *Repair*, FR-15.
- `src/demo/`: tickets ready to ship, stopped on points, stopped on items, red with a repair, red without one, with
  something unread.
- Tests: each case of FR-1 to FR-5; every section with nothing, one and many; FR-7 in each combination; each `repair` value; one send for two clicks, none for one;
  *Ship* still last at checkpoint 3. Render tests: no HTML from an error or a job name, *Proven* absent when nothing is.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI.**

## 8. Design brief

Frame `L105 · Cohorte / Ticket — tabs, Decide` (`534:47766`, light) wins on layout. Standalone brief:
`specs/design/see-what-there-is-to-decide-in-a-decide-tab.md`.

- **Layout**: the columns of the Ticket tab (left flexible, right 280px, 32px gap; one column on a narrow panel). Section heading: 11px
  uppercase label, its figure at the right end. An item: 16px state glyph, 13px text, 12px muted line under it.
- **Colour, for state only**: violet for what waits on the user (*not proven* figure, points, items), green for proven, red for
  failed jobs and removed lines, a neutral dashed glyph for *not known*, never green.
- **Departures from the frame**: *Proven by* is said once, because Cohorte does not say it per criterion; the field for *Correct* is drawn; the
  stop and the red pull request, which the frame does not draw, follow the same sections. At checkpoint 3 there is no
  field: *Correct…* opens the terminal (FR-15).
- **How it can be repaired**, one sentence under the jobs, then `note` when there is one and it does not say the same:

  | `repair` | Sentence |
  |---|---|
  | `start` | *Cohorte can repair it.* |
  | `ask` | *Continue lets Cohorte repair it.* |
  | `off` | *Cohorte cannot repair it: automatic repair is turned off in its settings.* |
  | `other` | *Nothing to repair: no job failed.* |
  | `gone` | *Cohorte cannot repair it: the ticket's worktree is gone.* |
  | `unpushed` | *Cohorte cannot repair it: the worktree holds commits that are not pushed.* |
  | `late` | *GitHub still shows the commit before the last push. The new checks will appear by themselves.* |
  | `elsewhere` | *The checks are of a commit this worktree does not have.*, then `note` |
  | `unknown` | *Cohorte cannot repair it from here.* |
- **States**: reading · nothing to decide (no tab) · ready · stopped · red · unread · repair to confirm · starting · refused.
- Both themes; keyboard: the tab strip, then the content, then the bar, as today.

## 9. Acceptance criteria / DoD

- [x] C1 — A ticket ready to ship: Decide shows the criteria not proven with their reason, what was decided for me, the
  criteria proven and by what, what the review left aside, the size of the changes, the cost and the time
- [x] C2 — A stop on open points or on items no stage can do: each says what it is and what it needs from me
- [x] C3 — A pull request with red checks: the failed jobs with their first errors, and *Repair* when Cohorte can, else why it cannot
- [x] C4 — What Cohorte could not read is said to be unknown, never shown as proven
- [x] C5 — With an older Cohorte the tab is absent and the reason shows as today
- [x] *Repair* starts nothing before the second click, and nothing when the ticket moved on
- [ ] At checkpoint 3, *Correct…* opens the terminal as *Ship…* does, with no words field, and *Ship* stays the main button
- [x] The page does not change tab by itself when the detailed read lands
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] The tab holds at 720px wide and in both themes, and matches the frame apart from the departures of §8 · runtime
- [ ] A real ticket at checkpoint 2 or 3 shows in the tab what `cohorte ticket show --detail` says · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-30**

- One detailed read shared with the Changes tab, added by FRAN-199; this ticket adds its fields to it.
- *Repair* is confirmed in place. It runs `cohorte autopilot <ticket>` when the ticket is at its pull request, and `cohorte
  checkpoint <ticket> continue` when it waits at checkpoint 2 for its checks.
- *Correct…* is offered at checkpoint 3, in the terminal.

- The meaning of each word of `red.next` is the one of the table of §8; `red.note` is a sentence fit to show;
  `decided.steps` counts the small choices made without a question.
- Checked on Cohorte 1.16.0: `correct` at checkpoint 3 is refused without a terminal.
- At checkpoint 2 for red checks, the button is *Continue*, with the user's words and no extra confirmation.

**Assumptions**

- A stop on an open point was checked on a real answer (FRAN-199, 2026-12-30). A ticket ready to ship, a stop on items and
  red checks were built from Cohorte's schema, then checked against real 1.16.0 answers in the core tests (2026-12-30).
- FRAN-199 is merged before the build starts: `ticketMore`, its store (`cohorteChangesStore.ts`) and the *Changes* tab exist.
- When Cohorte says a ticket is red and mergeable at once, *Merge* stays the filled button and *Repair* sits before it.
- `kind: 'held'` and any other kind than `ready` change nothing on screen: Cohorte's reason says what it is.

## Remediation

### 2026-12-30 · round 1

- 2026-12-30 — 8 findings, all fixed (the three real Cohorte 1.16.0 answers are now read in the core tests)

### 2026-12-30 · round 2

- 2026-12-30 — 3 findings, all fixed

### 2026-12-30 · round 3 (developer's check on Cohorte 1.16.0)

- 2026-12-30 — 5 findings, all fixed (checkpoint 3 *Correct…* opens the terminal; *Repair* only in the phase `pr`; `late` and `elsewhere` wording)

### 2026-12-30 · round 4 (merge of origin/main: resolve conflicts, keep both sides)

"Upstream" = origin/main (the *Question* tab, `answer-a-question-or-a-permission-request-with-a`); "Stashed" = this branch (the *Decide* tab).

- 2026-12-30 — 11 conflicted files (and `CONVENTIONS.md`) resolved, both sides kept; tab order *Decide*, *Question*, *Plan*, *Changes*, *Ticket* (developer's choice)

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.
