---
feature_id: start-pause-or-stop-an-epic-run-from-the-view
title: Start, pause or stop an epic run from the view
status: shipped
branch: feat/start-pause-or-stop-an-epic-run-from-the-view
created: 2026-12-26
migrations: false
reviewed_base: 3ef27f5d3443f8a98517ae0265dd5809c80b4760
reviewed_digest: f5ac9a1dcf66efb3
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=515-47336
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-54690
---

# Start, pause or stop an epic run from the view

Ticket: FRAN-140 (epic FRAN-132). Builds on `specs/take-pause-or-stop-a-ticket-from-the-view.md` ("the act spec"),
`specs/see-where-a-ticket-stands-and-what-it-asks-of-me.md` and
`specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list spec").

## 1. Goal & user story

A developer hands whole epics to Cohorte, which works through their tickets in dependency order. Today they start and
hold such a run in a terminal, and Francois does not show epics at all. From the Cohorte view they can now open an epic,
start its run after a confirmation, follow its tickets, and pause or stop it at once if it goes wrong or costs too much.

## 2. Scope

**In**

- Epics in the Cohorte list, and an epic page: figures, tickets in order with their states, goal.
- *Start the run* and *Stop* (both confirmed in place), *Pause*, *Keep going*, and the reason when one is not offered.

**Out (non-goals)**

- Approving, shipping, merging or answering anything for the user.
- Francois's own orchestrator. A run of hand-picked tickets, or over several projects.
- Choosing the order. Choosing how many tickets go at once: 2, shown.
- Epics in the sessions list, the app-bar count, the notifications or the palette. A notification when a run ends.
- Of frame 93: *Run by* and *$ today*, which `cohorte run --status --json` does not publish; *New ticket* (FRAN-139).
- A cost on the epic's list row. A cost limit, or a warning at an amount.

**Effect on the product**

- added: See the epics Cohorte handles, each with its progress and its tickets in order.
- added: See what an epic's run has cost, the decisions and permissions it asked, and how long it waited for you.
- added: Start the run of a whole Cohorte epic after a confirmation; its plans, ships and merges still wait for you.
- added: Pause or stop the run of a Cohorte epic: no other ticket of it starts.
- added: Take a paused or stopped epic run up again; a ticket that waits for a decision keeps waiting for you.

## 4. Data model

Nothing is stored. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended (standing decision 2026-08-04 · api).

```ts
/** Counted on the states Cohorte's run gives its tickets, never worked out another way. */
export interface CohorteEpicFigures {
  total: number;
  merged: number; // state `done`
  active: number; // state `running`
  waiting: number; // state `you`
}

/** An epic of the list. Never in `CohorteSnapshot.tickets`: it is not counted, notified or listed with the sessions. */
export interface CohorteEpicRow {
  id: string;
  projectId: ProjectId;
  title: string; // sanitized, ≤ 200
  key?: string; // ≤ 40
  lane: 'running' | 'backlog' | 'done' | 'unknown';
  state: string; // Cohorte's status word, ≤ 40
  /** The run of the epic that the feed names. */
  run?: { running: boolean } & CohorteEpicFigures;
}

export interface CohorteSnapshot {
  // …existing fields, unchanged
  epics: CohorteEpicRow[]; // sorted: lane order, then Cohorte's order
}

/** `resume` lifts a pause or a stop. It answers no checkpoint: it is only offered with Cohorte ≥ 1.12. */
export type CohorteEpicAction = 'start' | 'pause' | 'resume' | 'stop';

/** Why an action one could expect is not offered. */
export type CohorteEpicHold =
  | 'nothingLeft' // no ticket, or every ticket is over
  | 'notValidated' // every ticket left still waits for its validation
  | 'resumeNeeds112' // paused or stopped, and this Cohorte is older than 1.12
  | 'noControl'; // this Cohorte does not say whether its run is paused: too old to hold it

export interface CohorteEpicTicket {
  id: string;
  title: string; // ≤ 200
  state: string; // the phase, else the status, ≤ 40; shown only for a ticket the snapshot does not list
  dependsOn: string[]; // ticket ids
  /** Part of the run. False: added to the epic since. True everywhere when there is no run. */
  inRun: boolean;
  error?: string; // the run's own words about this ticket, ≤ 300
}

/** What the run has used so far, over its tickets. A figure Cohorte does not publish is absent, never 0. */
export interface CohorteEpicTotals {
  decisions?: number;
  permissions?: number;
  reviewRounds?: number;
  costUsd?: number;
  durationMs?: number;
  waitedMs?: number; // the part of durationMs spent waiting for the user
}

export interface CohorteEpicDetail {
  id: string;
  projectId: ProjectId;
  title: string;
  state: string;
  key?: string;
  goal?: string; // the epic's need, ≤ 4000
  /** In the run's order, then the others in Cohorte's. A rejected ticket outside the run is left out. */
  tickets: CohorteEpicTicket[];
  run?: { running: boolean; paused: boolean; startedAt?: number; totals: CohorteEpicTotals } & CohorteEpicFigures;
  /** Tickets not over yet, and those of them still to validate. */
  left: number;
  notValidated: number;
  /** Tickets at a time: the run's own number, else 2. */
  parallel: number;
  actions: CohorteEpicAction[]; // in the order of CohorteEpicAction; [] when nothing. Decided by the core.
  hold?: CohorteEpicHold;
}

// francois:cohorte:epic — reads one epic now (two short processes, ≤ 10 s each).
//   invoke('cohorte_epic', payload) → Promise<Result<CohorteEpicDetail>>
export interface CohorteEpicRequest {
  projectId: ProjectId;
  id: string;
}
/** ok:false codes: 'INVALID_INPUT' (no such epic in the last known state) · 'COHORTE_READ_FAILED' · 'INTERNAL'. */
export type CohorteEpicResponse = Result<CohorteEpicDetail>;

// francois:cohorte:epicAct — runs one action. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_epic_act', payload) → Promise<Result<null>>
export interface CohorteEpicActRequest {
  projectId: ProjectId;
  id: string;
  action: CohorteEpicAction;
}
/** ok: Cohorte accepted; the state is read from Cohorte, never from this answer. Codes as for CohorteActResponse. */
export type CohorteEpicActResponse = Result<null>;
```

No new error code. The other verbs and the event keep their shape.

## 6. Functional requirements & surface tasks

- **FR-1 The rows.** From the feed's `hello` alone: `tickets[]` of type `epic`, `runs[]` matched by project root and
  `epic.id` (the first named when several). `runs` absent or an ill-typed entry drops nothing else. Lane, first match
  wins: run state `done`, or status `done` / `rejected` → `done`; run `running` → `running`; a status the list spec
  names → `backlog`; else `unknown`. An epic never enters *Needs you*.
- **FR-2 The read.** The epic is found in the last known state (as `locate` does for tickets, `valid_id` included), then:
  1. `ticket list --json --project <root>`, exit 0, `cohorte.ticket-list/1`: the epic, and the tickets whose `parent` is it.
  2. `run <epic> --status --json --project <root>`, read by its content, not its exit code: `cohorte.run/1` whose
     `run.epic.id` is the epic → the run; `cohorte.error/1` → no run, unless the feed names one, then the read failed;
     anything else → the read failed.
- **FR-3 What is offered.** *Left*: a ticket whose status is not `done` or `rejected`. *1.12*: the answer of FR-2.1
  carries a `talks` array (its content is not read here). First match wins:

  | Read | `actions` | `hold` |
  |---|---|---|
  | run live, no `paused` key | none | `noControl` |
  | run live, `paused: false` | `pause`, `stop` | |
  | run live, `paused: true`, 1.12 | `resume`, `stop` | |
  | run live, `paused: true`, older | `stop` | `resumeNeeds112` |
  | no live run, no ticket left | none | `nothingLeft` |
  | no live run, `paused: true` (stopped, or gone while paused), 1.12 | `resume` | |
  | the same, older | `start` | `resumeNeeds112` |
  | no live run, every ticket left is `validate` or `discussion` | none | `notValidated` |
  | a run gone by itself, 1.12, with a ticket at `cp2` whose `checkpoint.cause` is `paused`, `cancelled` or `interrupted` | `start`, `resume` | |
  | no live run otherwise | `start` | |

- **FR-4 Checked again before acting.** As FR-2 of the act spec: a fresh read, then the action only if it is still in
  `actions`. One action at a time per epic, through the same `Acting` set and the same runner, which kills nothing.
- **FR-5 The commands.** These four, and no other verb or flag:

  | Action | argv |
  |---|---|
  | start | `run <epic> --parallel <n> --detach --json --no-interactive --project <root>` |
  | pause | `run <epic> --pause --json --no-interactive --project <root>` |
  | resume | `run <epic> --resume --json --no-interactive --project <root>` |
  | stop | `run <epic> --cancel --json --no-interactive --project <root>` |

  `n` is `parallel` of the fresh read: 2, or the number of an earlier run started elsewhere with another one (1 to 8).
- **FR-6 Reading the answer.** `cohorte.error/1` → `COHORTE_REFUSED` with its words. start: `cohorte.run/1` with
  `detached` an object, or `run.running` true → ok; `cohorte.run/1` otherwise → `COHORTE_ACTION_FAILED`, *ended at once*.
  pause, stop, resume: `cohorte.run/1` → ok, whatever `applied[]` says: a ticket that keeps waiting is on the page.
  Anything else → `COHORTE_ACTION_FAILED`, *not confirmed*.
- **FR-7 Nothing starts without a yes (C1).** *Start the run* opens the confirmation of §8 and sends nothing; the second
  click starts. *Cancel*, Escape, leaving the epic, or *start* leaving `actions` closes it. *Stop* does the same.
  *Pause* and *Keep going* take one click. No keyboard shortcut sends any of them, and *Cancel* has the focus when a
  confirmation opens.
- **FR-8 The state shown is Cohorte's (C3).** A click changes only its button. The epic is read again after every
  answer, whatever it is, and each time its project's `revision` moves while the page is on screen.
- **FR-9 Where the states come from (C2, C4).** A row of the epic page draws the snapshot's own row of that ticket
  (lane, ask, checkpoint, PR), so it always agrees with the list beside it. The figures are the run's own: from the
  feed on the list row, from the read on the page. No run, no figures. `shipped` is a state of the run too: a ticket in
  it, or in a state not listed in `CohorteEpicFigures`, counts in `total` only.
- **FR-11 What the run has used.** From the read of FR-2.2, while the run is live and after it: `run.autonomy.totals`
  gives `decisions`, `permissions`, `costUsd`, `durationMs` and `waitingOnHumanMs` (→ `waitedMs`). `reviewRounds` is the
  sum of `run.tickets[].autonomy.rounds.review` over the tickets that have it, absent when none has. Read loosely, each
  on its own: missing, not a number, negative or not finite → that figure is absent and not drawn; nothing else fails.
  A published 0 is drawn.
- **FR-10 A decision stays the ticket's (C4).** Clicking a ticket of the epic chooses it, with the same page, asks,
  decisions, count, *Needs you* row and notification as outside a run. The epic page answers nothing.

**Security**

- **SEC-1** Only the commands of FR-2 and FR-5, as argv; the id comes from the last known state and passes `valid_id`.
- **SEC-2** The project's own folder, account and distro, through the same `GroupKey` as the reads.
- **SEC-3** No click here answers, approves, ships, merges, or continues a ticket that waits for a decision. `--resume`
  is never sent without the sign of 1.12: before it, it also continued every ticket at checkpoint 2. `--note` never is.
- **SEC-4** `COHORTE_RUN_ID` is kept on an action, no pseudo-terminal, no retry in another form (act spec, SEC-4).
- **SEC-5** A run never starts by itself, and is never started again after a failure or at launch.
- **SEC-6** Every text of Cohorte goes through `sanitize` / `sanitize_lines` in the core and is rendered as plain text.

### core

- `document.rs`: `runs[]` of the hello. `src-tauri/src/cohorte/epic.rs` (new): rows, read, FR-3, FR-5, FR-6 and their
  types; tests in `epic_tests.rs` if it grows. `mod.rs` (913 lines, cap 1000) only gains the field, the declaration and
  the lookup. `act.rs`: its runner, `Claim` and sentences opened to `epic.rs`, not copied.
- `read.rs`: the bounded run can also return an answer that exited non-zero (FR-2, step 2 only).
- `commands.rs`: `cohorte_epic`, `cohorte_epic_act`, async over `ipc::blocking`; registered in `main.rs`.
- Tests: each lane of FR-1, a hello without `runs`, two runs of one epic; every row of FR-3, each cause and another one
  included; each argv, native and WSL, without `--note`; each row of FR-6; a run of another epic; an error answer with
  and without a run in the feed; an action absent from the fresh read runs nothing, `resume` with a list that has no
  `talks` first; a bad id; a second action on a busy epic; tickets and counts unchanged by an epic; FR-11 with
  `autonomy` whole, absent, `totals` absent, each total missing or ill-typed, a 0, rounds on some tickets only; serde.
- Process test through `FakeCohorte`: the process a start leaves behind is alive after the answer and after `stop_all`.
- Main fixture: `specs/reports/run-status-1.11.1.json` (a real answer, in this worktree, not tracked by git), shortened
  to a few tickets with its totals kept, project root `/sandbox/app`, saved as `v1.11.1/run-status.json`.
- No fixture, this one or another, holds a real path, a person's name or an email; check each one before saving it.
- For the cases it does not show, `git show c025c261:src-tauri/src/cohorte/fixtures/…`: `v1.2.0/run-detached.json`,
  `run-detached-waiting.json`, `run-detached-cancelled.json`; `v1.0.1/run-running.json` (no `paused` key),
  `run-pause-nothing.json`, `error-run-unknown.json`, `watch-hello-runs.json`, `ticket-list-epic.json`. For 1.12, the
  main fixture and the list with `checkpoint.cause` and `talks` added, named `v1.12.0/*.synthetic.json`.

### frontend

- `src/lib/api.ts`: `cohorteEpic`, `cohorteEpicAct`. `src/lib/cohorteEpicStore.ts` (new): the chosen epic, its detail,
  the action in flight and the last failure per epic. Choosing an epic leaves the ticket, and the reverse.
- `src/lib/cohorte-rows.ts`: epics in scope. `src/features/cohorte/`: `cohorte-epic.ts` (pure: the words of §8),
  `CohorteEpicRow.tsx`, `CohorteEpicDetail.tsx`, `CohorteEpicActions.tsx`, `cohorte-epic.css`; `cohorte-list.ts` and
  `CohorteView.tsx` draw epics first in their lane. The header's and the lanes' waiting counts stay tickets only.
- `src/demo/`: one epic never started, one running with a ticket that waits; the four actions answer.
- Tests: rows and figures; each total of §8 present, absent and 0; epics in scope and of an unavailable project; a project with only epics is not *empty*; each
  case of §8; the two confirmations, each cause that closes them, nothing sent before the second click; no optimistic
  change; the read after success and after failure; busy kept across a change of epic; an epic notifies nothing.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

Frames 93 and L93 win on layout, spacing and glyphs; this section wins on content.

- **List row:** state glyph, title, `<key or id> · epic · 3 of 6 merged · 1 waits for you`; without a run, `epic` alone.
- **Head:** id, tags `epic` and `6 tickets`, right `2 at a time · $119.52`, title.
- **Figures**, with a run only: Merged `3 of 6` · Running `1` · Waits for you `1` · Decisions asked of you `108` · You
  were waited for `40h 31m of 131h 16m` (`waitedMs` of `durationMs`; the first alone without the second). The frame
  writes decisions *per ticket*: the page draws the total Cohorte publishes.
- **Side column:** Goal, Started, Permissions asked, Review rounds, Cost. A figure or a line whose value is absent is
  not drawn, and the others close up; without a cost the head says `2 at a time`. `costText` and `durationText` format.
- **Order:** heading *Order*, *a ticket starts when what it depends on is merged*, the actions on its right. A ticket:
  position, glyph, title, id, `after <id>` per dependency. Outside the run: no position, and *not in this run*. The
  run's error on a ticket is its tooltip. On the right of a ticket:

  | Ticket | Right text |
  |---|---|
  | done with a PR / done / abandoned or rejected | *merged · PR #204* / *done* / Cohorte's word |
  | running | Cohorte's word (cyan) |
  | needs you | the list's words for its ask (violet, danger when failed or lost), the row tinted |
  | ready to merge | *PR #212 · ready to merge* |
  | backlog, a dependency not over / otherwise | *waits for `<id>`* / *to do* |

- **Actions** (26px, 8px apart, no ivory), with one line under the list:

  | Case | Buttons | Line |
  |---|---|---|
  | `start` | **Start the run** | *Cohorte takes the tickets in order, 2 at a time.* |
  | confirming start | **Cancel** · **Start the run** | *Start this epic? 5 tickets left, 2 at a time. Plans, ships and merges wait for you.* |
  | running | **Pause** · **Stop** (danger) | *Pause lets the stages in flight finish and starts nothing else. Stop ends them now.* |
  | confirming stop | **Cancel** · **Stop now** (danger) | *Stop now? The work of the stages in flight is lost.* |
  | live and paused | **Keep going** · **Stop** | *Paused. No other ticket starts.* |
  | stopped | **Keep going** | *Stopped. No other ticket starts. A ticket that waits for a decision keeps waiting for you.* |
  | run gone by itself | **Start the run**, **Keep going** when offered | *The run has ended before its last ticket.* |
  | `resumeNeeds112` | those offered | the line of its case, then *Keep going needs Cohorte 1.12.* |
  | `nothingLeft` / `notValidated` | none | *Nothing left to run.* / *Its tickets wait for your validation first.* |
  | `noControl` | none | *This version of Cohorte cannot hold its run. Update Cohorte.* |

- **Difference from frame 93, for the visual check:** the frame says *nothing is lost* when a run is stopped. The page
  keeps the wording of a ticket's *Stop now*, in the plural, and never says that nothing is lost.
- With `notValidated` above 0, the start confirmation adds *2 are not validated: Cohorte will not start them.*
- **Failures:** as §8 of the act spec, with *epic* for *ticket*. Focus, busy state and Escape: same rules as there.
- **States:** *Reading the epic*, *Could not read this epic* + *Try again*, *Could not refresh this epic*, *This epic has
  no ticket yet*. At 720px the page replaces the list, *Back to tickets* returns to it; titles truncate, words do not.

## 9. Acceptance criteria / DoD

- [x] C1 — *Start the run* on an epic with tickets left asks to confirm; declining, in every way of FR-7, sends nothing
- [ ] C1 — Confirming starts the run in Cohorte, and it goes on after the view is closed · runtime
- [x] C2 — The epic shows the run's figures, and each ticket's state, equal to the list's
- [x] C2 — The page shows the run's cost, decisions, permissions, review rounds and waiting time while it runs; one
      Cohorte does not publish is not drawn, never 0
- [ ] C3 — Pause and stop reach Cohorte; the page then shows what Cohorte reports, and no other ticket starts · runtime
- [x] C3 — No click changes the state shown before Cohorte reports it
- [x] C4 — A ticket of a running epic that needs a decision is in *Needs you*, counted and notified as outside a run
- [x] C4 — *Keep going* is not offered, and runs nothing, with a Cohorte older than 1.12, and the page says so
- [ ] C4 — With Cohorte 1.12, *Keep going* takes the run up again and leaves a ticket that waits for a decision · runtime
- [x] Epics change no count, no notification and no row of the sessions list
- [x] Only the commands of FR-2 and FR-5 can be run, never with `--note`; one the fresh read does not allow runs none
- [x] The process a start leaves behind is alive after the answer and after every stream is stopped
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The core tests pass on Windows · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [x] Frames 93 and L93 match, apart from what §2 and §8 change; 720px wide, both themes · runtime — compared in the demo app at 1280 and 720, dark and light, by Enzo's Claude session (2026-12-26); the differences it found were then fixed, not compared again on screen
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided for the developer, 2026-12-26** (by the session they delegated this epic's decisions to)

- *Keep going* is offered when the run is paused or stopped, with Cohorte 1.12 only: from 1.12.0 `run --resume` goes on
  only with tickets that were paused, cancelled or interrupted. **The merge waits for Cohorte 1.12.0.**
- Always 2 at a time, said in the confirmation. A run started elsewhere with another number keeps and shows its own.
- Epics sit in Running, Backlog and Done, first in their group, never in *Needs you*, never counted: their tickets are.
- Frame 93 settles the layout, with the figures `run --status --json` publishes in `run.autonomy` and
  `tickets[].autonomy` (since 1.5) and without *Run by*. No cost on the list row. No send shortcut.
- With 1.12, `run --resume` on a stopped run starts its process again (Cohorte has a test for it).

**Checked against a real 1.11.1 answer** (`specs/reports/run-status-1.11.1.json`)

- `paused`, `parallel`, `startedAt`, `state`, `counts`, `tickets[].checkpoint`, `state`, `error` and `waitingOn` fit §5
  and §6. `checkpoint` has `kind` and `reason`, no `cause`: that comes with 1.12, so FR-3 never offers `resume` there.
- A ticket's `pr` is a URL here; the page takes the PR from the snapshot's row (FR-9). `orchestrator` is not read.

**Assumptions**

- `ticket list` with `parent`, `dependsOn` and each ticket's feature was checked against the installed 1.11.0. The
  `talks` array, `checkpoint.cause` and the new `--resume` are as the approver described them, before 1.12.0 is out.
- FRAN-139 is built beside this one and defines `talks` on the project state. This ticket defines nothing of that name:
  it only tests the key in its own `ticket list` read. Whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version. Runs already started go on in Cohorte, and are paused or
  stopped with `cohorte run <epic> --pause` / `--cancel`. **Data:** none. **Migration down:** none.

## Remediation

### Round 1 — 2026-12-26 (review REVISE + visual comparison with frames 93 / L93)

- 2026-12-26 — 11 findings: 10 fixed; 1 withdrawn by the developer's side (the epic row's line in the ticket list stays cyan while running, as every running row does — frame 93's grey is only its selected row).

- 2026-12-26 — merge of origin/main (conflicts with `write-a-new-ticket-with-the-product-owner-from-t`): 2 findings, all fixed
