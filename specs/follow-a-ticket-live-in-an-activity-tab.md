---
feature_id: follow-a-ticket-live-in-an-activity-tab
title: Follow a ticket live in an Activity tab
status: shipped
branch: feat/follow-a-ticket-live-in-an-activity-tab
created: 2026-12-30
migrations: false
reviewed_base: bc76b0a0e91320a96e94fcaf92499be9b3d3c803
reviewed_digest: b3e5a49e2c09eedd
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48293
---

# Follow a ticket live in an Activity tab

Ticket: FRAN-197 (epic FRAN-191). Amends the ticket page of `read-a-ticket-in-tabs-its-steps-on-one-line-and` ("the
tabs spec"). Uses the detailed read of `read-what-a-ticket-changed-in-a-changes-tab` ("the Changes spec") and the waiting
rule of `see-what-there-is-to-decide-in-a-decide-tab` ("the Decide spec").

## 1. Goal & user story

A developer whose Cohorte ticket is running opens it and sees what the stage is doing, line by line, what each run before
it took and concluded, and what the review found. Today only Cohorte's own screen says it.

## 2. Scope

**In**

- An *Activity* tab on the ticket page: the live log of the stage, the runs already made, the review's findings.
- It needs Cohorte 1.16.0 (`ticket show --detail`, `ticket log --follow`).

**Out (non-goals)**

- Acting from the log, answering in it, opening a file from a finding or a line.
- Searching, filtering, copying or saving the log; the log of an earlier run; the full log beyond what Cohorte publishes.
- Epics, the tickets list, counts and notifications.
- *$6.20 today* and *Reading Jira…* of the frame: other tickets.

**Effect on the product**

- added: Follow what a running Cohorte ticket is doing, line by line, from its page.
- added: Read, for each run a Cohorte ticket made, its model, how long it took, what it cost and what it concluded.
- added: Read what the review of a Cohorte ticket found, and what it left aside: how serious, where, and the problem.
- changed: A running Cohorte ticket that asks nothing opens on its activity.

## 4. Data model

Nothing is stored. No migration.

## 5. CONTRACT

Same domain, same file: `contract/cohorte-tickets.ts` is extended. Texts are sanitized plain text.

```ts
export interface CohorteTicketMore {
  // …`changes`, `decide`, `red`, unchanged
  /** Present when this Cohorte publishes it (1.16) and has taken the ticket, even before any run. */
  activity?: CohorteActivity;
}

export interface CohorteActivity {
  /** Oldest first, the 200 newest. The merges of the default branch (`sync`) are left out. */
  runs: CohorteRun[];
  /** Of the last review, as Cohorte publishes them. ≤ 100 each. */
  findings: CohorteFinding[];
  leftAside: CohorteFinding[];
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

/** `unknown`: a word this build does not know. */
export type CohorteRunState = 'running' | 'done' | 'failed' | 'stopped' | 'unknown';

/** A figure Cohorte does not publish is absent, never 0. */
export interface CohorteRun {
  id: string; // Cohorte's, opaque, ≤ 200
  stage: string; // Cohorte's word (build, review, fix, verify, ship…), ≤ 40
  state: CohorteRunState;
  model?: string; // ≤ 40
  verdict?: string; // Cohorte's word, ≤ 40
  startedAt?: number; // epoch ms
  endedAt?: number;
  costUsd?: number;
  note?: string; // one line, ≤ 300
}

export interface CohorteFinding {
  severity: string; // Cohorte's word (MEDIUM, LOW…), ≤ 40
  where?: string; // ≤ 1000
  problem: string; // ≤ 4000, line breaks kept
}

/** The end of the log, whole each time: a sliding window that replaces the one before. */
export interface CohorteLog {
  /** The run it is about; the same `id` as in `runs`. Absent: nothing ran yet. */
  run?: { id: string; stage?: string; running: boolean };
  lines: CohorteLogLine[]; // Cohorte's order, oldest first: its 80 newest, ≤ 200 here
}

export interface CohorteLogLine {
  /** `text`: the agent's words. `you`: the user's. `unknown`: a word this build does not know. */
  kind: 'text' | 'tool' | 'info' | 'error' | 'you' | 'unknown';
  text: string; // ≤ 8000, line breaks kept
  /** `text` was shortened to fit. */
  cut?: true;
}

export type CohorteEvent =
  | { type: 'cohorte.snapshot'; snapshot: CohorteSnapshot }
  | { type: 'cohorte.log'; followId: string; log: CohorteLog }
  /** It did not start, ended though nobody asked, or could not be read. Nothing more comes for this follow. */
  | { type: 'cohorte.logFailed'; followId: string };

// francois:cohorte:followLog — follows the ticket's log. invoke('cohorte_follow_log', payload). Returns at once.
export interface CohorteFollowLogRequest {
  projectId: ProjectId;
  id: string;
  followId: string; // uuid-v4, made by the frontend
}
/** Ends the follow before it, if any. ok:false codes: 'INVALID_INPUT' (no such ticket, not a uuid) · 'INTERNAL'. */
export type CohorteFollowLogResponse = Result<null>;

// francois:cohorte:unfollowLog — ends it. invoke('cohorte_unfollow_log', payload)
export interface CohorteUnfollowLogRequest {
  followId: string;
}
/** ok also when that follow is over or was replaced: only the one named is ended. ok:false codes: 'INTERNAL'. */
export type CohorteUnfollowLogResponse = Result<null>;
```

What Cohorte publishes (`fixtures/v1.16.0/ticket-log*`): `{ schema, ticket, run, lines }`, `run` null or `{ id, stage, running }` with `stage`
possibly null, a line `{ kind, text }` with no time. With `--follow`, one document per line at each change, at most one a second.
It never ends by itself: silent on a finished ticket, and it goes on with another `run.id` when the next stage starts.

## 6. Functional requirements & surface tasks

**The tab**

- **FR-1 When it is there (C5).** *Activity* is present when `more.activity` is. An older Cohorte, or a ticket it has not
  taken: no tab, no follow, and the page is exactly today's. A later read that fails never removes it.
- **FR-2 Order.** Decide · Question · Activity · Plan · Changes · Ticket. No count on it.
- **FR-3 Which tab opens.** The rules of today, with one more: a ticket that asks nothing, has no red checks, has a step
  `running` and at least one run opens on *Activity*. A ticket that starts running while its page is open changes no tab, and
  one that stops keeps *Activity* unless it asks something new and the user picked no tab (tabs spec, unchanged).
- **FR-4 The first read** of a ticket with a step `running` waits for the detailed read, as the Decide spec's FR-4 does: the
  tabs and the content only, 10 s at most, then today's page.

**The log (C1, C4)**

- **FR-5 One follow, only while it is seen.** It starts when the tab is on screen and ends when the tab, the ticket or the
  view is left. Never two at once, nothing in the background, no timer.
- **FR-6 Each answer is whole.** It replaces the lines on screen. A line already there does not flash or move.
- **FR-7 Newest in view.** While the end of the log is in view, it stays in view as lines come. Once the user scrolls up,
  the lines and the heading on screen stop changing, even when another run starts, and *Newest* shows at the foot of the log.
  *Newest*, or scrolling back to the end, shows the last answer and follows again.
- **FR-8 Heading.** `run.running`: *Now · review* and its elapsed time, each second. Else *Last · review* and its
  duration and cost. The figures are those of the run of `runs` with the log's `run.id`; with none yet, the stage alone. No
  `stage`: *Now* or *Last* alone. No run: *Nothing ran yet* in place of the log. Before the first answer: *Reading the log*.
- **FR-9 A follow that fails.** The lines stay, with *Could not follow the log* and *Try again*. A new follow starts on *Try again*,
  or when the ticket is read again because its project's `revision` moved; never on a timer.
- **FR-10 A stopped or finished ticket** shows the last lines Cohorte publishes and its runs, by the same command. Its silence is
  normal: nothing on screen says it is live.

**The runs (C2) and the findings (C3)**

- **FR-11 Runs.** One row per run, oldest first: state glyph, stage, model, then duration and cost at the right end; under it
  the verdict, when there is one, and the note of a run that is `failed` or `stopped`. A run in progress shows its elapsed time, and
  its cost only when published. A figure Cohorte does not give is left out. The heading has the ticket's total cost (`detail.costUsd`).
- **FR-12 Findings.** *Findings* then *Left aside*, each with its figure (*1 medium, 2 low*, in Cohorte's order of
  appearance) and its items: the problem, then severity and place under it. Nothing in either: *Nothing left open* when a review
  ended with a verdict (Cohorte empties both lists once they are fixed or merged), else the section is absent.
- **FR-13** `cut`: *Shortened. Cohorte has the rest.* closes the right column.

**Security**

- **SEC-1** The log holds what an agent read or ran, so anything a repository contains: untrusted. Terminal escapes (the whole
  sequence), control and bidirectional characters are removed in the core. Drawn as plain text, never as Markdown, HTML or links.
- **SEC-2** The log is never written to disk, to Francois's own logs, or to an error message.
- **SEC-3** The follow is a read (`Kind::Read`): the id is checked (`valid_id`), nothing else of the ticket goes into its argv.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- New `activity.rs`, pure: `feature.stages`, `detail.findings` and `detail.deferred` of the detailed answer into
  `CohorteActivity` (`feature.stages` has the model and the run's id; `detail.stages` does not). A part of the wrong type is left
  out; `activity` is absent when `detail` or `feature` is not an object. `changes.rs` calls it in `more_of`.
- New `log.rs`: parses one `cohorte.ticket-log/1` document, and the follow: `ticket log <id> --follow --json --project <root>`
  through `command::command(Kind::Read, …)`, `start_owned`, `FrameReader` and `stream::Running`, one worker thread. One event per
  document. Failed: it did not start, no first document within 10 s, a line that is not such a document, or any end that was not asked
  for, exit 0 included. Silence after the first document is not a failure.
- The escape stripping of `github/actions_log.rs` (`ansi_re`) moves to a small top-level `ansi.rs`, used by both: `cohorte` must not depend
  on `github`. Each log text goes through it, then `lead_ask::prose`.
- One `Follow` slot in `CohorteState`: a new one or `unfollowLog` ends the old one, its whole process tree included, before anything
  else is sent. No event of an ended follow goes out. `stop_all` ends it too. The hub is not held while it runs.
- The two commands in `commands.rs` and `main.rs`: `async fn` with the body in `ipc::blocking`. `mod.rs` stays under 1000 lines.
- Fixtures, already in `fixtures/v1.16.0/`: `ticket-log.json` (a finished ticket) and `ticket-log-follow.ndjson` (a running fix) are real,
  `ticket-log.schema.json` stays beside them. All three are read by the tests and never edited.
- Tests: each field present, missing, null, wrong type, too long; `sync` left out; 201 runs; an unknown state and kind; an answer of
  1.15 and of another major; `run` null, `stage` null; escapes and bidirectional characters in a line. On the fake `cohorte`: documents in
  order, another `run.id` in the same follow, silence after the first one, replacing, ending by id, an old id ends nothing, no failure sent for
  an end that was asked for, exit 0, exit 1, no first document, noise, a missing program, the tree killed on stop and on app exit; argv, WSL
  included; serde of every shape.

### frontend

- `src/lib/api.ts` is at 987 lines: the Cohorte wrappers move to a new `src/lib/cohorte-api.ts`, with the two new ones. Callers
  and test mocks follow; no re-export.
- `src/lib/cohorte-tabs.ts`: `'activity'`, FR-1 to FR-4, pure. `cohorteChangesStore.ts` keeps `more.activity` with `decide` and `red`.
- New `src/lib/cohorteLogStore.ts`: the follow of FR-5 to FR-9. It subscribes once to `francois://cohorte/event` and drops an event
  whose `followId` is not the current one. `initCohorteFeed` reads `snapshot` only from `cohorte.snapshot`.
- `src/features/cohorte/`: `cohorte-activity.ts` (pure: headings, rows, figures, words, FR-7), `CohorteActivityTab.tsx`,
  `CohorteLog.tsx`, `cohorte-activity.css`. `costText`, `durationText`, `formatStepElapsed`, `StateIcon`, `useElapsedClock` are reused.
- `src/demo/`: `demo.ts` is at 984 lines: its Cohorte cases move to `src/demo/cohorte-demo.ts` first. Demo tickets: one running, its log
  growing; one stopped; one finished with findings left aside; one with no run yet.
- Tests: each case of FR-1 to FR-4 beside today's; follow started once, ended on each way out, not restarted by itself, late events
  dropped; FR-7 in each state; every `CohorteRunState`; a run with no figure; findings none, one, many. Render tests: no HTML from a line or a finding.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI. No stage can run `cohorte ticket log`: the gate refuses it.
The fixtures are the only source of its shape.**

## 8. Design brief

Frame `L106 · Cohorte / Ticket — tabs, Activity, and a sync` (`534:48293`, light) wins on layout; its ticket panel is `534:48652`.
Standalone brief: `specs/design/follow-a-ticket-live-in-an-activity-tab.md`.

- **Layout**: the columns of the other tabs (left flexible, right 280px, 32px gap; one column on a narrow panel, the log first).
- **Log**: a block on `--bg-card` with a 1px `--line-subtle` rule, 15/17px padding. A line: its kind in a 48px column, Geist Mono 11px, then its
  text, 13px (Geist Mono 12px for `tool` and `error`), 10px apart, wrapped, line breaks kept, never scrolling sideways. The block fills
  the height left and scrolls inside it.
- **Colour, for state only**: cyan for what runs, red for a failed run and for the word `error` (not its text: a tool's error is
  ordinary work), muted for `tool` and `info`. A `cut` line ends with a muted *shortened*.
- **Departures from the frame**: no time on a line, Cohorte gives none; the kinds are Cohorte's (`text` has no label, `tool`, `info`, `error`, `you`),
  not *reviewer* or *finding*; one row per run, not per step, and no step to come (the steps line shows them); no live cost unless Cohorte
  publishes it.
- **States**: waiting for the first lines · running · scrolled up · nothing ran yet · stopped or finished · could not follow.
- Both themes. Keyboard: the strip, then the log (it scrolls with the arrows), *Newest*, then the bar. New lines are not announced one
  by one to a screen reader. Reduced motion: no smooth scroll.

## 9. Acceptance criteria / DoD

- [x] C1 — With a stage running, Activity shows its log growing line by line, the newest in view unless I scrolled up
- [x] C2 — Beside the log, each run already made has its model, its duration, its cost and its verdict
- [x] C3 — Each finding of the review shows its severity, its place and its problem
- [x] C4 — On a stopped or finished ticket, Activity still shows its last log and its runs
- [x] C5 — With an older Cohorte the tab is absent and the rest of the page is as today
- [x] Leaving the tab, the ticket, the view or the app leaves no `cohorte ticket log` process behind
- [x] A running ticket that asks nothing opens on Activity; the page never changes tab by itself when a read lands
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green; no file added to the oversized baseline
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] The tab holds at 720px wide and in both themes, and matches the frame apart from the departures of §8 · runtime
- [ ] A real running ticket shows in the tab what `cohorte ticket log --follow` says, as it says it · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-30**

- A running ticket opens on *Activity*, after the detailed read (10 s at most).
- One row per run, the `sync` ones left out.
- One followed process, only while the tab is on screen.

**Assumptions**

- What the review left aside is shown too: on FRAN-198 Cohorte's `findings` is empty and its two open points are in `deferred`.
- The log is the 80 newest lines Cohorte publishes, not the whole run: older ones leave the top as new ones come.
- The agent's words are Markdown source and are drawn as they are, marks included: the log is a trace, not a document.
- The lead's own work has no run in `stages` and no cost there: it has no row, and a ticket being framed opens on *Ticket* or *Plan* as today.
- The runs Cohorte makes after the merge (*learn*, *reconcile*) are rows like the others.

**Checked by the developer on Cohorte 1.16.0 (same in 1.17.0)**

- The shape and the limits of `cohorte.ticket-log/1`, and that a follow never ends by itself: any end nobody asked for is a failure.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

- 2026-12-30 — 1 finding (preflight: a load-dependent Codex catalogue test), all fixed
