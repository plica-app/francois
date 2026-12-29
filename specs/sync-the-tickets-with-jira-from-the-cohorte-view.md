---
feature_id: sync-the-tickets-with-jira-from-the-cohorte-view
title: Sync the tickets with Jira from the Cohorte view
status: shipped
branch: feat/sync-the-tickets-with-jira-from-the-cohorte-view
created: 2026-12-29
migrations: false
reviewed_base: 20b88579bb398833b0338afd8a1bd0152628c016
reviewed_digest: e897c58539b1c7a5
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-47766
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48293
---

# Sync the tickets with Jira from the Cohorte view

Ticket FRAN-196. Amends `see-my-cohorte-tickets-and-how-many-wait-for-me` (snapshot, header).

## 1. Goal & user story

A developer whose Cohorte tickets live in Jira clicks *Sync* in the Cohorte view's header. Cohorte reads Jira again, the
list follows, and the header says when that was last done, or why it failed. Today only Cohorte's own screen or its command
line can do it.

## 2. Scope

**In**

- *Sync* and the time of the last one in the header, for one project or for all of them, one project after the other.
- The running state, the failure and its reason per project, *Try again*, and a command in the palette.

**Out (non-goals)**

- An automatic sync: each one is a Claude session on the user's quota.
- Stopping a sync, syncing one epic only, sending a ticket to Jira.
- Showing the warnings Cohorte prints for a person on a sync that succeeded (§10).
- The rest of the two frames: "$6.20 today", tabs, steps on one line, footer (other tickets).

**Effect on the product**

- added: Read a project's Cohorte tickets from Jira again with *Sync* in the Cohorte view, and see when Francois last did it; with all projects shown, each Jira project is read, one after the other.
- added: Read why a sync with Jira failed, for which project, and try that project again.

## 4. Data model & migrations

No migration. One new file, `cohorte-syncs.json`, in the app data dir:

```json
{ "version": 1, "syncs": { "<projectId>": { "at": 1798557117000, "folder": null, "distro": null } } }
```

- `at`: when the last sync **started from Francois** that succeeded ended, epoch ms. `folder` and `distro`: the group it ran
  for (`GroupKey`). An entry whose folder or distro is not the project's current one is ignored: those tickets are kept
  elsewhere.
- Written with `fs_util::write_atomic`. Missing, unreadable or of another version: no sync known, never an error. A write
  that fails keeps the time in memory.
- Entries of projects that are no longer registered are dropped when the registries change.

## 5. CONTRACT

Added to `contract/cohorte-tickets.ts` (one file per domain). No new `ErrorCode`.

```ts
/** A remote tracker Francois knows how to name. */
export type CohorteTracker = 'jira';

export interface CohorteSync {
  /** `waiting`: asked, another project is being read first. */
  state: 'idle' | 'waiting' | 'running';
  /** epoch ms: end of the last sync started from Francois that succeeded. Kept over restarts. Absent: none. */
  at?: number;
  /**
   * Why the last one failed: Cohorte's words (sanitized, line breaks kept, ≤ 1000) or a sentence of spec §8. Only with
   * `idle`; gone at the next request for this project, and when the app restarts.
   */
  error?: string;
}

export interface CohorteProjectState {
  // … as today, plus both or neither of:
  /** The project's tickets are in this tracker. Absent: they are not, it is not known yet, or a sync cannot be offered. */
  tracker?: CohorteTracker;
  sync?: CohorteSync;
}

// francois:cohorte:sync — asks Cohorte to read the tracker again. invoke('cohorte_sync', payload)
export interface CohorteSyncRequest {
  /** Absent: every project that has a tracker. */
  projectId?: ProjectId;
}
/**
 * Returns at once; progress and results come as snapshots. A project already `waiting` or `running` is skipped: asking
 * twice starts nothing and is ok. ok:false codes: 'INVALID_INPUT' (no project to sync) · 'INTERNAL'.
 */
export type CohorteSyncResponse = Result<null>;
```

**Offered** (`tracker` and `sync` present) only when the project's `read` is `ready`, it has no `problem`, and its last
answer to FR-1 says `jira`. The `otherAccount` case matters: a sync there would import the tickets into the wrong account.

## 6. Functional requirements & surface tasks

- **FR-1 Who has a tracker (C1).** `cohorte ticket list --json --project <root>`, a `Read` run (10 s, 8 MiB), field
  `provider` of a `cohorte.ticket-list/1` answer. `jira` ⇒ tracker. Any other word, or none ⇒ no tracker. A failed read keeps
  what was known. One project at a time, off the command threads. Read:
  - for every `ready` project at each *check* (the screen opens, or *Look again*), the known value staying meanwhile;
  - once a first *check* happened in this run, for a project that becomes `ready` from a new `source`.

  Before the first *check* nothing is read: starting Francois costs no process more than today. An answer for a `source`
  that was replaced meanwhile is dropped.
- **FR-2 The queue (C2, C5).** One for the whole app, one sync at a time. A request adds the offered projects it names, by
  name (case-insensitive), then id. On its turn, a project that is no longer offered is skipped in silence. Nothing in the
  frontend decides what runs.
- **FR-3 The run.** `cohorte ticket pull --json --no-interactive --project <root>`, `Kind::Action`, with the project's
  folder and distro, through `act::run`. Same rules as every Cohorte action: never killed or supervised, an inherited
  `COHORTE_RUN_ID` kept. Its own limits: **30 minutes** (Cohorte allows itself 15 for the read, then up to 5 for each epic
  it sends back) and 8 MiB of output (the answer holds every ticket read). The claim is `(projectId, ":sync")`, held until
  the process has exited: after a timeout, a new sync of that project says `STILL_RUNNING` until then.
- **FR-4 The answer (C4).** By its content, not the exit code. `cohorte.ticket-list/1` ⇒ success: `at` is now, saved.
  `cohorte.error/1` ⇒ Cohorte's words. Anything else ⇒ `UNCONFIRMED`. The tickets shown always come from the feed, never from
  this answer. The next project starts whatever the result.
- **FR-5 The list follows (C3).** The feed only announces a new title or status, so a changed need, criterion or key would
  not show. After each run that ended, success or not, the project's group reads its state again at once. Its `revision`
  moves, which also reads the open ticket or epic again. A read already in flight is followed by another one.
- **FR-6 Quitting.** A sync in progress goes on without Francois; its time is not recorded. What waited in the queue is
  dropped. Nothing starts after `stop_all`, which does not wait for a sync.
- **FR-7 The header (C1, C2, C5).** Over the projects in view that have a `tracker`; none ⇒ nothing is drawn.

  | Projects in view | Text | Control |
  |---|---|---|
  | one `running` or `waiting` | *Reading Jira…* and the running state icon | none |
  | else, one has an `error` | *Sync failed*, danger text | *Sync* |
  | all have an `at` | *Synced 12 min ago*, from the **oldest** | *Sync* |
  | some have an `at` | *2 of 3 synced* | *Sync* |
  | none has | *Not synced yet* | *Sync* |

  Ages: *just now* under a minute, *12 min ago*, *3 h ago*, *2 d ago*. *Sync* asks for the project in view, or for all.
- **FR-8 Tooltips.** On the text: one line per project (`name · 12 min ago`, `not synced yet`, `reading`, `waiting`,
  `failed: <reason>`), then *Counts the syncs started from Francois.* On *Sync*: *Reads Jira again. Starts one Claude
  session.*, or *Reads Jira again. Starts 3 Claude sessions, one after the other.*
- **FR-9 The failure (C4, C5).** One line per failed project in view, above the lanes, with the other problem lines, in the
  `list` and `empty` statuses: *name · Not synced with Jira*, the reason under it (line breaks kept, plain text), and *Try
  again*, which syncs that project only. It leaves when that project is asked again. If `cohorte_sync` itself is refused or
  the bridge fails, the same line without a name, until the next click.
- **FR-10 One click (C2).** From the click until the answer of `cohorte_sync`, another click sends nothing. The list, the
  open ticket and every other button stay usable during a sync.
- **FR-11 Keyboard.** When *Sync* had the focus and is replaced by *Reading Jira…*, the text takes the focus, and gives it
  back to *Sync* at the end if it still has it. The text is a polite live region.
- **FR-12 Palette.** *Cohorte: Sync with Jira*, hint *starts 3 Claude sessions* (*1 Claude session*), enabled exactly when
  the header draws *Sync*. It opens the Cohorte view and syncs. Before the view was opened once, nothing is known (FR-1) and
  the command is disabled.

### core

- `cohorte/sync.rs` (new): the tracker reads (FR-1), the queue (FR-2), the run and its answer (FR-3, FR-4), the state each
  project shows. `cohorte/synced.rs` (new): the file of §4. Tests in `sync_tests.rs` if the 1000-line cap is near.
- `cohorte/mod.rs`: `CohorteTracker`, `CohorteSync`, the two optional fields of `CohorteProjectState` (skipped when absent),
  filled by `snapshot()`; `check_at` and `record` trigger FR-1; `stop_all` applies FR-6. `Plan` carries the registered
  project ids for the sweep of §4.
- `cohorte/stream.rs`: a message that asks a running stream for one more read, without the debounce; `changed_again` when
  one is in flight; ends the wait before the next try, like `Retry`, when the stream is down.
- `cohorte/act.rs`: `Limits` can be built with another time and size. Nothing else changes for the existing actions.
- `cohorte/commands.rs`, `main.rs`: `cohorte_sync(project_id: Option<String>)`; the store's path from the app data dir.
- Tests first, with `FakeCohorte`:
  - serde of the two fields and of the request, with and without `projectId`;
  - tracker: `jira`, `markdown`, an unknown word, no field, a failed read after a good one, a replaced `source`, nothing
    read before a check, `otherAccount` and `unavailable` not offered;
  - queue: two projects in name order, never two runs at once; a second request starts nothing; a failure lets the next one
    run; a project that lost its tracker while waiting is skipped; `INVALID_INPUT` when nothing can be synced;
  - run: exact argv, folder, distro and kept run id; success, refusal, unreadable, not started, timeout kills nothing and the
    next request says `STILL_RUNNING`; an answer over 1 MiB is read;
  - after a run with no line on the feed, the revision moves; a read in flight is followed by another;
  - file: round trip, unreadable, other version, another folder ignored, sweep, survives a new hub;
  - `stop_all`: the queue is dropped, the running sync is alive.

### frontend

- `src/lib/api.ts`: `cohorteSync(req)`. `src/lib/cohorteStore.ts`: `syncTickets(projectId | null)`, `syncAsking`,
  `syncError` (FR-9, FR-10).
- `src/lib/cohorte-sync.ts` (new, pure): the header of FR-7, the tooltips, the failure lines and the palette's state from
  `(snapshot, activeProjectId, names, now)`. In `lib/` because the palette uses it too. `TRACKER_NAMES` holds *Jira*.
- `src/features/cohorte/CohorteSync.tsx` + `cohorte-sync.css` (new): the text, the icon, the button, FR-11.
  `CohorteView.tsx`: draws it between the counts and *New ticket*.
- `cohorte-problems.ts`, `CohorteProblems.tsx`: a `sync` action (*Try again*) and a line with a reason under its title.
- `src/features/palette/paletteCommands.ts`: FR-12.
- `src/demo/`: one project with a tracker synced 12 minutes ago, one never synced; `cohorte_sync` runs them in turn, a few
  seconds each.
- Tests first (vitest, no DOM): every row of FR-7, for one and all projects; projects without a tracker ignored; the oldest
  time; ages and a clock in the past; tooltips and plurals; failure lines per scope and status; the store: one request per
  click, a second click while asking, a refusal, a rejected call; the palette's enabled state.

### packaging

- Nothing.

## 8. Design brief

Frames (light; dark by the tokens): *Synced* `534:47766`, *Reading Jira* `534:48293`, group `534:48636`. Only their **view
header** belongs to this ticket. Both open. Standalone brief: `specs/design/sync-the-tickets-with-jira-from-the-cohorte-view.md`.

- **Order:** `4 wait for you · 2 running   Synced 12 min ago   Sync   [New ticket N]`, 10px between items.
- **Text:** `--type-small`, `--text-muted`; *Sync failed* in `--state-danger-text`. **Sync:** `Button` ghost `sm`.
- **Reading:** *Reading Jira…*, then 8px, then the 16px running `StateIcon`. It takes the place of the text and the button.
- **Failure line** (in no frame): the existing problem line, danger glyph, reason in `--type-small` `--text-muted`.
- **Narrow:** under 760px of view width the age, *Not synced yet* and *2 of 3 synced* are hidden; *Sync* stays and its
  tooltip then starts with them. *Reading Jira…* and *Sync failed* always stay. The folder's path truncates first.
- **Sentences of the core** (shown as they are):
  - `NOT_STARTED`: *Cohorte did not start. Nothing was read.*
  - `UNCONFIRMED`: *Cohorte did not confirm the sync. The list shows what it reports.*
  - `STILL_RUNNING`: *The last sync of this project is still running. Nothing was started.*

## 9. Acceptance criteria / DoD

- [x] C1 — A project in Jira shows *Sync* and the time of the last one; one without a remote tracker shows neither
- [x] C1 — That time is still there after Francois restarts
- [x] C2 — During a sync the header says *Reading Jira…*, and a second request starts no second process
- [ ] C2 — The list, the open ticket and the other buttons answer during a sync · runtime
- [x] C3 — After a sync, a changed title, status, key, need or criterion shows in the list or the open ticket
- [x] C4 — A refusal shows Cohorte's reason, keeps the last good time and leaves the tickets as Cohorte reports them
- [x] C5 — All projects: each one with a tracker is read, one at a time; a failure names its project and stops no other
- [x] A project whose tickets another account keeps offers no *Sync*
- [x] No sync ever starts without a click or the palette command
- [x] A sync is never killed by Francois, at the time limit or at quit
- [ ] The header holds on one line at 720px, in both themes · runtime
- [x] The demo app starts and serves the view · runtime: smoke
- [x] The contract is implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The core's process tests pass on Windows · pr-checks
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer (2026-12-29)**

- The time is Francois's own: a sync run from Cohorte's screen or a terminal is not counted.
- All projects: no confirmation, the tooltip gives the number of Claude sessions.
- All projects: the header shows the oldest time.

**Approved by the developer with the plan at CP1 (2026-12-29)**

- One click on all projects runs one command per project, without a fresh read before each: an exception to the decision of
  2026-12-26 (`take-pause-or-stop-a-ticket-from-the-view`), which C5 asks for.
- During a sync, Cohorte may send an epic's new status to Jira. Cohorte writes it, not Francois.
- After a failure the header says *Sync failed*, and the last good time moves to the tooltip.
- One ticket, of size M.

**Assumptions**

- *Jira* is the only remote tracker Cohorte has. Another word in `provider` shows no *Sync*.
- A sync may take far more than a minute, and may send an epic's new status to Jira: both are Cohorte's own behaviour.
- On a success, Cohorte may leave a ticket out (its text did not come through) and says so only in its text for people, which
  is not a contract. Francois does not show it.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** `cohorte-syncs.json` stays, unread. Tickets already read from Jira stay in Cohorte.
- **Migration down:** none.

## Remediation

### 1 — review 2026-12-29 (REVISE)

- [x] CRITICAL · src-tauri/src/cohorte/mod.rs:433 · spec-violation · A project kept by another account could be offered *Sync* after a replan. — fixed: `apply_plan` looks at uncovered projects once a check has happened.
- [x] MEDIUM · src-tauri/src/cohorte/sync.rs:250 · quality · The tracker read outlived `stop_all`. — fixed: `tracking` mutex held by each read and taken by `stop_all`.
- [x] LOW · src-tauri/src/cohorte/sync_tests.rs:270 · quality · Dropped-answer rule untested. — fixed: `an_answer_for_a_source_replaced_meanwhile_is_dropped`.
