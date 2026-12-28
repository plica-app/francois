---
feature_id: take-pause-or-stop-a-ticket-from-the-view
title: Take, pause or stop a ticket from the view
status: shipped
branch: feat/take-pause-or-stop-a-ticket-from-the-view
created: 2026-12-26
migrations: false
reviewed_base: 180f24df9067660b2358df8db13eea8a2de0eb06
reviewed_digest: f7d839ebfbb60643
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=508-64581
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65270
---

# Take, pause or stop a ticket from the view

Ticket: FRAN-137 (epic FRAN-132). Follows `specs/see-where-a-ticket-stands-and-what-it-asks-of-me.md` ("the ticket
spec") and `specs/say-clearly-why-the-cohorte-view-is-empty-or-stu.md`.

## 1. Goal & user story

A developer who follows a Cohorte ticket in Francois must go to a terminal to start it, or to hold it when it goes
wrong. From the ticket panel they can now take a backlog ticket, pause a running one after its stage, or stop it at
once, and then see the state Cohorte reports. This limits what is spent on a ticket that is going wrong.

## 2. Scope

**In**

- *Take* on a backlog ticket, in one click, with its unfinished dependencies named.
- *Pause after this stage* and *Stop now* (two clicks) on a ticket whose autopilot runs.
- *Keep going*, which withdraws a pause that is still pending.
- The reason when a running or backlog ticket cannot be acted on, and Cohorte's own words when it refuses.

**Out (non-goals)**

- Answering a checkpoint, a question or the lead, continuing after a pause or a stop (FRAN-136).
- Approving, shipping, merging, abandoning, taking over a ticket, granting a permission.
- Epic runs (FRAN-140). Actions from the list rows, the palette or a shortcut.
- The live log and *Open log* that frame 86 draws.

**Effect on the product**

- added: Take a Cohorte ticket from the backlog, and see which tickets it depends on are not finished.
- added: Pause a running Cohorte ticket when its current stage ends, and change your mind while the pause is pending.
- added: Stop a running Cohorte ticket at once, after a confirmation.
- added: Read why a Cohorte ticket cannot be taken, paused or stopped.

## 4. Data model

Nothing is stored. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended (standing decision 2026-08-04 · api).

```ts
/** What the user can ask of a ticket. `resume` only withdraws a pause that is still pending. */
export type CohorteAction = 'take' | 'pause' | 'resume' | 'stop';

export interface CohorteTicketDetail {
  // …existing fields, unchanged
  /** What Cohorte's answer allows now, in the order of CohorteAction. [] when nothing. Decided by the core. */
  actions: CohorteAction[];
  /** Asked of Cohorte, not applied yet. */
  pending?: 'pause' | 'stop';
}

// francois:cohorte:act — runs one action. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_act', payload) → Promise<Result<null>>
export interface CohorteActRequest {
  projectId: ProjectId;
  id: string;
  action: CohorteAction;
}

/**
 * ok: Cohorte accepted; the new state is read from Cohorte, never from this answer. ok:false codes:
 * 'INVALID_INPUT' (no such ticket in the last known state) ·
 * 'COHORTE_REFUSED' (Cohorte said no; message: its words, sanitized, line breaks kept, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (not possible any more, already acting on it, did not start, no answer in time,
 * unreadable; message: one plain sentence, §8) ·
 * 'COHORTE_READ_FAILED' (the read before the action failed, nothing was asked) · 'INTERNAL'.
 */
export type CohorteActResponse = Result<null>;
```

`COHORTE_REFUSED` and `COHORTE_ACTION_FAILED` are added to `contract/error-code.ts` and
`src-tauri/src/ipc/error_code.rs`. `cohorte_ticket`, `cohorte_tickets`, `cohorte_check` and the event keep their shape.

## 6. Functional requirements & surface tasks

- **FR-1 What is offered.** Computed in the core from one `cohorte` answer, first match wins:

  | Answer | `actions` |
  |---|---|
  | an epic, or the ticket waits for the user, failed or is lost (`ask` present) | none |
  | no feature, ticket status `backlog` | `take` |
  | phase `autopilot`, no `control` key in the answer (a Cohorte that has no such action) | none |
  | phase `autopilot`, `control: null` | `pause`, `stop` |
  | phase `autopilot`, `control.action` = `pause` | `resume`, `stop`, and `pending: 'pause'` |
  | phase `autopilot`, `control.action` = `cancel` | none, and `pending: 'stop'` |
  | anything else, an unknown `control.action` included | none |

- **FR-2 Checked again before acting.** The core finds the ticket in the last known state (`locate`, `valid_id`),
  reads it again as `cohorte_ticket` does, and goes on only if the action is in that answer's `actions`. A click on
  an old screen therefore runs nothing. Two actions never run at once on one ticket.
- **FR-3 The commands.** These four, and no other verb or flag:

  | Action | argv |
  |---|---|
  | take | `take <ticket> --detach --json --no-interactive --project <root>` |
  | pause | `autopilot <feature> --pause --json --no-interactive --project <root>` |
  | resume | `autopilot <feature> --resume --json --no-interactive --project <root>` |
  | stop | `autopilot <feature> --cancel --json --no-interactive --project <root>` |

  `--note` is never passed. `--resume` has two meanings in Cohorte: it withdraws a pause not applied yet, or, once the
  ticket rests at checkpoint 2, it is *continue*, which is an answer. *Keep going* only ever does the first: it runs
  only when the read of FR-2, made just before, still says `pending: 'pause'`; and should the pause land in between,
  Cohorte refuses a *continue* that has no note.
- **FR-4 The action outlives Francois's interest in it (C4).** An action never runs through `start_owned`, whose end
  kills the tree, nor through `WSL_EXEC_UNTIL_EOF`: the process Cohorte leaves behind is the ticket's work.
  - Not in a job object or a group that Francois kills; stdin is null; in WSL the script is `WSL_EXEC`.
  - Nothing kills it: not the panel closing, another ticket being chosen, the time limit, `stop_all` or app exit.
  - The run is over when the command itself exits. Its output is then read for 1 s at most, because the process left
    behind may hold the pipe. 1 MiB is kept, the rest is drained.
  - Past 60 s the answer is `COHORTE_ACTION_FAILED`; the command is left alone and reaped when it ends.
- **FR-5 Reading the answer.** By its content, not by the command's exit code, since a stop that worked can exit 2.
  Shapes checked in Cohorte 1.10.0 at CP1; first match wins:

  | Answer | Result |
  |---|---|
  | `cohorte.error/1` `{ error: { kind, message }, exit }` | `COHORTE_REFUSED` with `error.message` |
  | take: `cohorte.detached/1` `{ detached: { pid, log } \| null, exitCode?, feature, next? }`, `detached` an object | ok |
  | take: the same with `detached: null` (the drive already ended), `exitCode` 0 or 2 | ok |
  | take: the same with `detached: null`, any other `exitCode`, or none | `COHORTE_ACTION_FAILED` |
  | pause, stop: `cohorte.autopilot-control/1` `{ action, state, feature, rest }`, `state` `requested` or `applied` | ok |
  | resume: the same, `state` `withdrawn` | ok |
  | anything else | `COHORTE_ACTION_FAILED` |

- **FR-10 Keep going came too late.** A refusal of `resume`, or a `resume` no longer possible in FR-2, is the normal end
  of a race, not an error. Once the ticket is read again, the panel says: at checkpoint 2, the quiet line *The ticket has
  already paused.*; pause gone otherwise, nothing; pause still pending, the failure as for any action.
- **FR-6 The state shown is Cohorte's.** A click changes only the button (busy). When the answer lands, whatever it
  is, the ticket is read again; the list moves with the feed. No row, lane or count is changed by a click.
- **FR-7 Stop takes two clicks.** The first replaces the buttons, in place, with the confirmation of §8; the second
  stops. *Cancel*, Escape, another ticket, or *stop* leaving `actions` closes it.
- **FR-8 Dependencies.** Under *Take*, the tickets of `dependsOn` that the snapshot lists in this project in a lane
  other than `done` and `unknown` are named by key, else by title. *Take* stays available. One the snapshot does not
  list is not called unfinished.
- **FR-9 A failure stays with its ticket.** It shows in the panel under the buttons, until the next action on that
  ticket or until another ticket is chosen. Coming back to a ticket whose action still runs shows it busy.

**Security** — these are the first actions Francois runs on Cohorte.

- **SEC-1** Only the documented commands of FR-3, as argv. No shell string built from data; ids pass `valid_id` and
  come from the current snapshot, never from the payload alone.
- **SEC-2** The project's own folder and account, through the same `GroupKey` as the reads. Never another account's.
- **SEC-3** This ticket answers no checkpoint, question or lead, and approves, merges, takes over or permits nothing.
- **SEC-4** Never a way around a decision Cohorte keeps for a person at a terminal: no pseudo-terminal, no retry in
  another form. When Cohorte refuses, the view shows its words. An action keeps an inherited `COHORTE_RUN_ID`
  (the reads remove it), so a Francois started by a Cohorte agent is refused like that agent.
- **SEC-5** Every action follows one click. None starts by itself or is repeated after a failure.
- **SEC-6** Cohorte's words go through `sanitize_lines` and are rendered as plain text.

### core

- `src-tauri/src/cohorte/act.rs` (new): `CohorteAction`, FR-2, FR-3, FR-5, the FR-4 runner and the tickets being
  acted on. `mod.rs` only declares it (897 lines, cap 1000).
- `command.rs`: the WSL script and the `COHORTE_RUN_ID` rule depend on whether the run is a read or an action.
- `detail.rs`: `actions` and `pending` (FR-1), pure and tested there. If the file nears 1000 lines, FR-1 goes to `act.rs`.
- `commands.rs`: `cohorte_act`, async over `ipc::blocking`; registered in `main.rs`. The two error codes.
- Tests: every row of FR-1; the argv of each action, native and WSL, with no `--note`; an action absent from the fresh
  answer runs no command, `resume` with the pause already applied first; a bad id; a second action on a busy ticket;
  each row of FR-5, `detached: null` with `exitCode` 0, 1, 2, 3 and none, exit 2 with a control answer, a person-only
  refusal, an answer that is not JSON; the environment of SEC-2 and SEC-4; serde.
- Process tests, on the three systems through `FakeCohorte`: a stand-in that leaves a child behind is answered at once
  although the child holds the pipe, and the child is still alive after the answer and after `stop_all`; the time
  limit answers and kills nothing.
- Fixtures: the captures of commit `14fbd0ae`, `src-tauri/src/cohorte/fixtures/v1.0.1/` (`take-detached`,
  `control-pause-requested`, `control-resume-withdrawn`, `control-cancel`, `control-not-running`, `error-person-only`,
  `status-pause-pending`, `status-no-control`), read with `git show`.

### frontend

- `src/lib/api.ts`: `cohorteAct`. `src/lib/cohorteStore.ts`: the actions in flight and the last failure, per ticket;
  the forced read after an answer, also when a read was already under way.
- `src/features/cohorte/`: `CohorteActions.tsx` (buttons, confirmation, pending, failure), `cohorte-actions.ts` (pure:
  which block, the words of §8, FR-8), `cohorte-actions.css`. `CohorteFlow` draws it under the line in hand.
- `src/demo/`: the demo fleet answers the four actions, so that they can be tried without Cohorte.
- Tests: each case of §8's table; the confirmation opening and closing on each cause of FR-7; no optimistic change;
  the read after success, refusal and failure; the three ends of FR-10; a failure kept on its ticket; busy kept across a change of ticket; a
  second click sends nothing; dependencies done, unfinished, unknown and unlisted.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row. No step of the build commits, pushes, or touches a workflow or CI.

## 8. Design brief

Frames 86 and L86 (`design_files`) win on layout and spacing: the controls sit under the running line, 26px high, 8px
apart. **No frame draws *Take***: it is the plain outlined button of the existing cards (`secondary`, `sm`), under the
*Plan* line, which is the line in hand of a backlog ticket. No frame draws the confirmation or the pending pause either.

| Case | Shown under the line in hand |
|---|---|
| `take` | **Take**, then *Cohorte writes a plan, then waits for your approval.* |
| `take`, unfinished dependencies | the same, and *Not finished yet: `FRAN-133`, `<title>`* |
| `pause`, `stop` | **Pause after this stage** (secondary) · **Stop now** (danger), then *Runs in the background. Closing this view stops nothing.* |
| confirming | *Stop now? The work of this stage is lost.* · **Cancel** (ghost) · **Stop now** (danger) |
| pending pause | *Pauses when this stage ends.* · **Keep going** (secondary) · **Stop now** (danger) |
| pending stop | *Stopping…* and no button |
| running, in plan, ship or merge | *A ticket can be paused or stopped only during build, review and verify.* |
| running in build, review or verify, no action, nothing pending | *Cohorte does not offer to pause or stop this ticket.* |
| `discussion` | *Still in discussion. It can be taken once it is in the backlog.* (under *Ticket*) |
| waits for the user, ready to merge, done, unknown | nothing new |

- **Failures**, under the buttons, `role="alert"`, danger text, no fill. Refused: *Cohorte refused:* then its words.
  Not possible any more: *The ticket has moved on. Nothing was done.* Already acting: *Another action is running on
  this ticket.* Not started: *Cohorte did not start. Nothing was done.* No answer in time or unreadable: *Cohorte did
  not confirm. The ticket shows what it reports.* Take that ended at once (`detached: null`): *Cohorte stopped right
  after it started. The ticket shows what it reports.* Read failed: *Could not read this ticket. Nothing was done.*
- **Keep going too late** (FR-10): *The ticket has already paused.* just under the checkpoint 2 block, `role="status"`,
  quiet text, never danger.
- The confirmation follows the pattern of `src/ui/RemoveControl.tsx` (message, cancel, act, in place), with real
  `Button`s: that component's label is fixed and its controls cannot be reached by keyboard.
- Opening the confirmation focuses *Cancel*; closing it gives the focus back to *Stop now*.
- Busy: the clicked button shows the shared delayed loader and the others are disabled.
- No ivory and no new colour. Both themes; at 720px the buttons wrap and no text is cut.

## 9. Acceptance criteria / DoD

- [ ] C1 — *Take* on a backlog ticket starts it in Cohorte, and the panel and the list then show the state Cohorte reports · runtime
- [x] C1 — *Take* is offered with unfinished dependencies, and names them
- [ ] C2 — *Pause after this stage* and *Stop now* reach Cohorte, and the panel shows the pending pause, then checkpoint 2 · runtime
- [x] C2 — *Stop now* sends nothing before the second click; *Keep going* withdraws a pending pause
- [x] C2 — *Keep going* on a ticket that has just paused does not continue it, and says that it has already paused
- [x] C2 — No click changes the state shown before Cohorte reports it
- [x] C3 — Every row of FR-1 offers exactly its actions, and a running or `discussion` ticket without one says why
- [x] C3 — When Cohorte refuses, its own words show and the ticket is not shown as moved
- [x] C4 — The process a stand-in leaves behind is alive after the action's answer and after every stream is stopped
- [ ] C4 — A ticket taken from the view goes on after the view is closed · runtime
- [x] Only the four commands of FR-3 can be run, never with `--note`; an action the fresh read does not allow runs none
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] Frames 86 and L86 match, apart from what §2 and §8 change; 720px wide, both themes · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided for the developer, 2026-12-26** (by the session they delegated this epic's decisions to)

- *Take* is in the ticket panel, one click: checkpoint 1 holds the work before any build.
- *Stop now* takes two clicks, confirmed in place; at rest it is the button of frame 86.
- *Keep going* is included, while the pause is pending.
- Unfinished dependencies are named and do not block. No dependency check was seen in Cohorte's `take`; if a refusal
  comes anyway, its reason shows.

**Assumptions**

- The two success shapes of FR-5 and the two meanings of `--resume` were checked in Cohorte 1.10.0 by the approver at
  CP1. The other shapes (`cohorte.error/1`, the status `control`) come from captures of 1.0.1. Only the fields FR-1 and
  FR-5 name are read, so a new field is harmless.
- The agents of the build may not run a moving `cohorte` verb: the actions are proven on stand-ins, and against the
  real Cohorte by the two · runtime lines of C1 and C2.
- Inside WSL, a ticket goes on when the view closes. Windows may end an idle distribution once Francois itself has
  quit; the words of §8 therefore promise the view only, not the app as frame 86 does.
- Windows is proven by the pull request's checks, which run the core tests there.
- FRAN-142 (notifications) is merged and already in this branch. A ticket paused or stopped from the view then waits at
  checkpoint 2, so it notifies like any ticket that starts waiting; this ticket adds no exception.
- FRAN-141 is built at the same time in the same folders; whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version. Tickets already taken go on in Cohorte.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-26 · #1 — correction at CP3 (the four deferred LOW findings, each with its test)

- 2026-12-26 — 4 findings, all fixed (focus after *Stop now*, confirmation closed by `backToTickets`, late *Keep going* failure forgotten, contract header comment)
