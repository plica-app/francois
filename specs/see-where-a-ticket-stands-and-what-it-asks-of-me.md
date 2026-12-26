---
feature_id: see-where-a-ticket-stands-and-what-it-asks-of-me
title: See where a ticket stands and what it asks of me
status: shipped
branch: feat/see-where-a-ticket-stands-and-what-it-asks-of-me
created: 2026-12-25
migrations: false
reviewed_base: f7a67a8c8175b088ac76a3fd34e859c6b069776f
reviewed_digest: 6cfb5ea27f293f3f
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=505-64440
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65022
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=508-64581
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65270
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=508-64829
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65512
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=513-46794
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-53741
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=513-47298
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-53975
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=514-47066
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-54226
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=514-47548
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-54440
---

# See where a ticket stands and what it asks of me

Ticket: FRAN-134 (epic FRAN-132). Follows FRAN-133, whose spec is
`specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list spec" below).

## 1. Goal & user story

A developer who sees that a Cohorte ticket waits must open a terminal to learn where it is and why it
stopped. They choose the ticket in the list and read its flow on the right, from Ticket to Merge, with what
it asks, the reason Cohorte gives and the plan to approve.

## 2. Scope

**In**

- Choosing a ticket in the Cohorte list; its flow, and its need, criteria and facts beside it.
- One read-only `cohorte` command for the chosen ticket, repeated when the live feed reports a change.
- The plan, readable while it waits for approval.

**Out (non-goals)**

- Any action: approve, reply, answer, validate, ship, merge, pause, stop, open a terminal, the spec or the
  pull request (FRAN-136…139). No button or field of the frames that does one is drawn, even disabled.
- What Cohorte does not publish, and `cohorte run --status`: no live log, no text of the lead's message.
- The words and figures of the list rows (FRAN-143), and the header's cost and *New ticket*.
- Naming why a read fails, or that the process driving a ticket is gone (FRAN-135). Epics (FRAN-140).

**Effect on the product**

- added: Choose a Cohorte ticket to see its flow from Ticket to Merge, with the current step.
- added: Read what a waiting ticket asks and the reason Cohorte gives, without opening a terminal.
- added: Read the plan of a ticket that waits for your approval, and any ticket's need and acceptance criteria.

## 4. Data model

No persistence, no migration. The chosen ticket is kept in memory while the app stays open.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended (standing decision 2026-08-04 · api).

```ts
export interface CohorteProjectState {
  projectId: ProjectId;
  read: CohorteProjectRead;
  /** Goes up each time the core has read this project's state again. Only its change has a meaning. */
  revision: number;
}

/** The seven steps, always present and in this order, plus the checkpoints that have something to show. */
export type CohorteLineId =
  | 'ticket' | 'plan' | 'checkpoint1' | 'build' | 'review' | 'checkpoint2' | 'verify' | 'ship' | 'merge';

/** `unknown`: Cohorte publishes nothing that says how this step went. Never a guess. */
export type CohorteLineState = 'done' | 'running' | 'waiting' | 'failed' | 'todo' | 'unknown';

export interface CohorteFlowLine {
  id: CohorteLineId;
  state: CohorteLineState;
  /** The fields below are absent when Cohorte does not publish them. */
  model?: string;        // of the last run of the step, ≤ 40 chars
  verdict?: string;      // review only, Cohorte's own word (SHIP, REVISE, BLOCK…), ≤ 40
  round?: number;        // review only, when > 0
  startedAt?: number;    // epoch ms, of the last run
  endedAt?: number;      // epoch ms, of the last run; checkpoint1: when it was approved
  durationMs?: number;   // sum of the finished runs of the step
  costUsd?: number;      // sum of the runs of the step
  note?: string;         // ≤ 300; checkpoint1: the recorded rationale; steps: the note of the last run
}

export interface CohorteQuestion {
  question: string;      // ≤ 1000
  options: string[];     // labels, ≤ 20 × 300
}

/** What the ticket asks. Present iff it waits for the user or failed. */
export interface CohorteTicketAsk {
  kind: CohorteAsk;
  /** The line it belongs to. Absent when Cohorte does not say: shown above the flow. */
  line?: CohorteLineId;
  checkpoint?: 1 | 2 | 3;
  reason?: string;       // Cohorte's words, ≤ 2000, line breaks kept
  since?: number;        // epoch ms
  questions: CohorteQuestion[];   // [] when none is published
}

/** The published plan. Every text is sanitized plain text, line breaks kept, ≤ 4000 chars; lists ≤ 100. */
export interface CohortePlan {
  summary: string;
  criteria: { id: string; text: string }[];
  contract?: string;
  surfaces: { key: string; tasks: string[] }[];
  risks: string[];
  assumptions: string[];
  coherence: string[];
  questions: string[];
  size?: string;
}

export interface CohortePullRequest {
  number: number;
  state?: string;        // Cohorte's word, ≤ 40
  checks?: string;       // Cohorte's word, ≤ 40
}

export interface CohorteTicketDetail {
  id: string;
  projectId: ProjectId;
  title: string;
  /** Cohorte's phase, else its status. */
  state: string;
  kind?: string; priority?: string; size?: string; key?: string; requester?: string;   // ≤ 200 each
  need?: string; value?: string;                                                         // ≤ 4000 each
  criteria: string[];
  dependsOn: string[];
  createdAt?: number; updatedAt?: number;   // epoch ms
  /** The five below need a taken ticket. */
  branch?: string; worktree?: string; costUsd?: number; rounds?: number; pr?: CohortePullRequest;
  flow: CohorteFlowLine[];
  /** The line in hand. Absent when the ticket is over, or Cohorte does not say. */
  current?: CohorteLineId;
  ask?: CohorteTicketAsk;
  plan?: CohortePlan;
}

// francois:cohorte:ticket — reads one ticket now (one short process, ≤ 10 s).
//   invoke('cohorte_ticket', payload) → Promise<Result<CohorteTicketDetail>>
export interface CohorteTicketRequest { projectId: ProjectId; id: string }
export type CohorteTicketResponse = Result<CohorteTicketDetail>;
// errors: INVALID_INPUT (no such ticket in the last known state) · COHORTE_READ_FAILED (did not start,
// timed out, exited non-zero, too large, unreadable, or another schema major) · INTERNAL
```

`COHORTE_READ_FAILED` is added to `contract/error-code.ts` and to its Rust mirror.
`cohorte_tickets` and the event keep their shape, apart from `revision`.

## 6. Functional requirements & surface tasks

- **FR-1 Which command.** The ticket must be in the last known state of a `ready` project, else
  `INVALID_INPUT` and nothing runs. If that state holds a feature for it:
  `cohorte autopilot <feature id> --status --json --project <root>`, schema `cohorte.autopilot-status/1`.
  Otherwise `cohorte ticket show <id> --json --project <root>`, schema `cohorte.ticket-show/1`.
- **FR-2 How it runs.** Same folder, environment, program lookup and WSL route as the project's stream (list
  spec FR-2, FR-3); inside WSL the root is given in its Linux form. Argv only, never a shell string built from
  the id. An id that does not match `^[A-Za-z0-9][A-Za-z0-9._-]*$` is `INVALID_INPUT`. Stdin closed (in WSL, as
  the stream does), 10 s and 8 MiB; past either, the whole process tree is killed.
- **FR-3 When.** On choosing a ticket, then each time its project's `revision` changes while the Cohorte screen
  is visible, and on returning to it if the revision moved. Never two reads at once: changes during a read cause
  one more. An answer for a ticket no longer chosen is dropped. No timer.
- **FR-4 Position.** `current`, from Cohorte's phase, or its status when there is no feature:

  | Cohorte says | Line in hand |
  |---|---|
  | status `discussion` `validate` `rejected` | `ticket` |
  | status `backlog` `framing` · phase `provisioning` `framing` `freezing` | `plan` |
  | phase `cp1` | `checkpoint1` |
  | phase `autopilot` | the step of the last entry of `stages`; no entry ⇒ `build` |
  | phase `cp2` | `checkpoint2` |
  | phase `failed` | the step of the last entry of `stages`; no entry ⇒ none |
  | phase `cp3` `shipping` | `ship` |
  | phase `pr` `merging` `closing` · status `pr` | `merge` |
  | anything else, `done` and `abandoned` included | none |

  Stage → step: `build` → build; `review` `fix` `sync` → review; `verify` → verify; `ship` → ship; `learn`
  `reconcile` → merge; any other name → no step (as the last entry: no line in hand).
- **FR-5 State of the line in hand.** Built by `lane::classify` from **this** answer: `waiting[].kind`, plus
  `lead` when `rest.waiting` is `lead`. `needsYou` ⇒ `waiting` (`failed` when it failed); `running` ⇒ `running`;
  phase or status `pr` ⇒ `waiting`; `rejected` ⇒ `failed`; `backlog` `discussion` ⇒ `todo`; `unknown` lane ⇒
  `unknown`.
- **FR-6 State of the other lines.** After the line in hand: `todo`. Before it, or with no line in hand: `done`
  only with a published trace, else `unknown`. The traces:
  - *ticket*: a feature exists, or the status is neither `discussion`, `validate` nor `rejected`;
  - *plan*: `plan` is published; *merge*: `pr.state` is `MERGED`;
  - *build, review, verify, ship*: the last run of the step has status `done`. *ship* also counts a published `pr`.

  With checkpoint 2 open, the step of the last stage is `failed` if that run did not finish or its verdict is
  not `SHIP`.
- **FR-7 Checkpoint lines.** `checkpoint1` follows *plan* while open, or once a `cp1` decision `approve` is
  published (last one wins). `checkpoint2` exists only while open: it follows the step of the last stage, else
  the last line before *build*. Checkpoint 3 is the *ship* line itself.
- **FR-8 Ask.** `kind` follows FR-5. `reason`: `checkpoint.reason`, else `rest.reason`, else `error` when it is a
  text. `since`: `checkpoint.openedAt`, else absent. `questions`: from the `waiting[]` entries of kind `question`.
- **FR-9 Tolerance and safety.** Unknown fields are ignored and one bad entry is skipped. Every string is
  stripped of control and bidirectional characters and cut in the core, then rendered as plain text, never as
  Markdown or a link.
- **FR-10 Choosing.** A click or Enter on a row. Nothing chosen, or a chosen ticket no longer in the list in
  view: *Choose a ticket to see where it stands*. The choice returns with its row.
- **FR-11 First thing seen.** When a ticket that asks something is chosen, its ask is scrolled into view. A
  refresh never moves the scroll or the focus.
- **FR-12 Not available.** An `unknown` line reads *Not available*. A `done` line with neither time nor cost
  reads *Not available* on its right. An ask with no reason reads *Cohorte gives no reason*; one by the lead adds
  *The lead's message is not available here*. A `todo` line shows `–`.

### core

- `src-tauri/src/cohorte/`: `detail.rs` (contract types, answer → detail: FR-8, FR-9), `flow.rs` (FR-4…FR-7,
  pure), `read.rs` (FR-1, FR-2). The command goes in `commands.rs`, async, its body in `ipc::blocking`.
- Share the environment and WSL code of `stream.rs` instead of copying it. `Member` keeps the root as written.
  The hub lock is not held while the command runs.
- `revision` per group, raised at each `Ready` report, so that a change with no effect on the rows is still sent.
- Fixtures from `git show 14fbd0ae:src-tauri/src/cohorte/fixtures/v1.0.1/`: `status-cp1.json`,
  `status-cp2-answer-at-terminal.json`, `status-framing.json`, `status-question.synthetic.json`; hand-written
  variants for the rest, named `*.synthetic.json`. No real path, name or ticket text in a fixture.
- Tests: each row of FR-4, each trace of FR-6 present and absent, an unknown phase and stage, a merged pull
  request with no stages, a busy and a waiting lead, both commands' argv (WSL included), a refused id, timeout,
  oversize, non-zero exit, wrong schema, serde shape.

### frontend

- `src/features/cohorte/`: `CohorteDetail.tsx` (states, header), `CohorteFlow.tsx`, `CohorteAskBlock.tsx`,
  `CohortePlanView.tsx`, `CohorteFacts.tsx`, `cohorte-detail.css`, and `cohorte-flow.ts` (pure: titles, words,
  figures, FR-12). `CohorteRow` becomes selectable; its words stay as they are.
- `src/lib/cohorteStore.ts`: the chosen ticket, its detail, FR-3. `src/lib/api.ts`: `cohorteTicket`.
- Reuse `StateIcon`, `LoaderPane`, `EmptyPane`, and `AttentionBlock` of `src/ui/StepRow.tsx` if it fits the frames.
- Demo: one detail per ticket of `src/demo/cohorte-fixtures.ts`, `revision`, and one ticket whose read fails.
- Tests: FR-3 (coalescing, late answer, hidden screen), FR-10, the words of each line, ask and missing fact.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

Frames: 85, 86, 87, 89, 90, 91, 92 and their light twins (`design_files`). The lead opened the seven dark ones
and L85; the build opens the other light twins, in the same file. Frames win on layout, spacing and glyphs;
this spec wins on content and scope.

- **Columns:** list 400px, flow (fluid), facts 320px. By the width of the area right of the roster: under 1060px
  the facts go under the flow; under 760px the list and the ticket replace each other, with *Back to tickets*.
- **Head:** id, type · priority · size tags, branch and cost on the right; then the title.
- **Flow:** one line per step on a 1px spine: glyph, name, quiet mono words, figure on the right. The line in
  hand is violet when it waits, cyan when it runs, red when it failed. Only that line opens.
- **Ask block:** the frames' violet fill and left rule, or danger for a failure. In order: what it asks, the
  reason, then the questions and their options, or the plan. Titles: *Validate this ticket · The plan is ready ·
  Cohorte stopped and needs you · Ready to ship · The lead waits for your reply · A question for you · This
  ticket failed*. No text says how to act.
- **Plan** (checkpoint 1): summary, points that clash, criteria, contract, tasks per surface, risks,
  assumptions, open questions. An empty part is not drawn; no plan published reads *The plan is not available*.
  It replaces the frame's *What the lead decided* table.
- **Merge in hand:** the neutral block of frame 92 with the pull request's number, state and checks, as text.
- **Facts:** need, value, numbered criteria, then requester, tracker key, depends on, worktree, rounds, cost,
  created, updated. A fact Cohorte does not publish is not drawn; no need or no criteria reads *Not available*.
- **States:** loading uses the delayed loader. First read failed: *Could not read this ticket* with *Try again*.
  A failed refresh keeps the last detail under the quiet line *Could not refresh this ticket*.
- **Keyboard:** rows are buttons with `aria-current`; the flow is an ordered list, the line in hand has
  `aria-current="step"`. After *Back*, focus returns to the row.

## 9. Acceptance criteria / DoD

- [x] C1 — Choosing a ticket shows Ticket, Plan, Build, Review, Verify, Ship and Merge in order, with the line in hand marked
- [ ] C2 — A waiting ticket opens with its ask and Cohorte's reason in view, for each kind of ask · runtime
- [x] C2 — When the lead waits, the reason shows and the view says the lead's message is not available
- [x] C3 — A ticket at checkpoint 1 shows its whole published plan
- [x] C4 — A step with no published trace reads *Not available*, never done; so do a missing time, plan or need
- [ ] C5 — Frames 85–87 and 89–92 and their light twins match, without the parts §2 leaves out · runtime
- [ ] The open ticket follows a change in Cohorte without reopening it, and keeps its scroll · runtime
- [x] Nothing chosen shows the prompt and starts no read
- [ ] Against the installed Cohorte (1.8.2): a backlog ticket, a running one, one at checkpoint 1, one merged · runtime
- [x] No action control, link or terminal in the panel
- [x] The list, its groups and its count are unchanged; `removed-integration-state.test.ts` passes unchanged
- [ ] Holds at 720px wide, in both themes · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-25**

- One read on demand for the chosen ticket. The list, count and groups still come only from `cohorte watch`.
- A waiting lead shows Cohorte's reason only; its message comes with FRAN-136.
- Nothing chosen shows a prompt; no ticket opens by itself.

**Assumptions**

- "Visible first" (C2) is met by scrolling to the ask in its place in the flow, as the frames draw it.
- Both answers, and `--project` on both commands, were read on the installed version for backlog, framing and
  done tickets. The checkpoint and question shapes come from 1.0.1 captures.
- The panel trusts its own read: for a moment, or if the feed omits a waiting lead, it can differ from the row.
- FRAN-143 edits the same contract file and row; whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-26 · merge of origin/main

- 2026-12-26 — 1 finding (merge conflicts, and demo ticket details still keyed by the old sample ids), all fixed

### 2026-12-26 — PR #330 checks

- 2026-12-26 — 1 finding, all fixed (two Unix-only test imports in `cohorte/read.rs` moved into `mod processes`; fixed from the CI log, not reproduced here: the job runs on Windows).
