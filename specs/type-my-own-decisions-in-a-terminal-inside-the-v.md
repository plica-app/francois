---
feature_id: type-my-own-decisions-in-a-terminal-inside-the-v
title: Type my own decisions in a terminal inside the view
status: shipped
branch: feat/type-my-own-decisions-in-a-terminal-inside-the-v
created: 2026-12-26
migrations: false
reviewed_base: 4ea9ce2d978699b79d5e4e155c1c3a084439c318
reviewed_digest: a7c7c3c755f14c74
design_files:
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
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-47600
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-55080
---

# Type my own decisions in a terminal inside the view

Ticket: FRAN-138 (epic FRAN-132). Builds on `see-where-a-ticket-stands-and-what-it-asks-of-me` ("the detail
spec") and `see-my-cohorte-tickets-and-how-many-wait-for-me` ("the list spec").

## 1. Goal & user story

Cohorte takes some decisions only from a person at a terminal. Today the developer leaves Francois to type
them. They choose the decision on the ticket, a real terminal opens there on the right command, and they type
the answer themselves.

## 2. Scope

**In**

- Validate, reject, ship, merge, defer, reframe, abandon, take over: each opens a terminal on the ticket.
- Answering a stage's question, or an agent's permission request, in that terminal.
- Seeing that an agent asks for a permission, and where it is answered.

**Out (non-goals)**

- Any decision taken by a click, any text Francois writes in the terminal, any prefilled answer.
- Hosting Cohorte's own full-screen terminal interface (`cohorte` / `cohorte tui`).
- Approve a plan, reply to the lead, continue or correct at checkpoint 2 (FRAN-136). Take, pause, stop (FRAN-137).
- Epic runs (FRAN-140). The frames' figures Cohorte does not publish, *Open on GitHub*, *Ask for a change*,
  *Correct…*, the findings still open.

**Effect on the product**

- added: Validate, reject, ship, merge, defer, reframe, abandon or take over a Cohorte ticket from its page, by typing the decision in a terminal that opens there.
- added: Answer the question a Cohorte step asks in that same terminal.
- added: See that an agent of a Cohorte ticket asks for a permission, and go to the terminal where it is answered.
- added (rule): Francois never confirms a Cohorte decision by itself: nothing is confirmed until the user types it.

## 4. Data model

No persistence, no migration. Terminals live in the core's memory and end with the app.

## 5. CONTRACT

Same domains, so same files (standing decision 2026-08-04 · api).

### `contract/cohorte-tickets.ts`, extended

```ts
import type { ShellId } from './shell-terminal';

/** `permission`: an agent asks to run something. */
export type CohorteAsk = 'validate' | 'checkpoint' | 'question' | 'permission' | 'lead' | 'failed' | 'lost';

/** What only a person decides, at a terminal. `answer`: a stage's question or an agent's permission request. */
export type CohorteDecision =
  | 'validate' | 'reject' | 'ship' | 'merge' | 'defer' | 'reframe' | 'abandon' | 'takeOver' | 'answer';

/** The terminal open on a ticket. Bytes, size, exit and closing go through the `shell` domain. */
export interface CohorteTerminal {
  shellId: ShellId;
  decision: CohorteDecision;
  /** What runs in it, for display: "cohorte checkpoint export-csv approve --detach". */
  command: string;
  /** True: it only follows a run that goes on without it. False: closing it stops what runs in it. */
  follows: boolean;
}

export interface CohorteTicketDetail {
  // …existing fields
  /** What can be decided now, in display order, the main one first. [] when nothing can, or not from here. */
  decisions: CohorteDecision[];
  /** The ticket's terminal, still running or ended but not closed. */
  terminal?: CohorteTerminal;
}

// CohorteTicketAsk, kind 'permission': `reason` is what the agent asks to run, in Cohorte's words.

// francois:cohorte:decide — opens the ticket's terminal on this decision. Decides nothing.
//   invoke('cohorte_decide', payload) → Promise<Result<CohorteTerminal>>
export interface CohorteDecideRequest { projectId: ProjectId; id: string; decision: CohorteDecision }
export type CohorteDecideResponse = Result<CohorteTerminal>;
// errors: INVALID_INPUT (no such ticket, or this decision is not possible now) · COHORTE_READ_FAILED ·
// PTY_ERROR (the terminal or `cohorte` did not start) · INTERNAL
```

### `contract/shell-terminal.ts`, amended

```ts
export type ShellOwner =
  | { kind: 'session'; sessionId: SessionId }
  | { kind: 'project'; projectId: ProjectId }
  /** A Cohorte ticket's terminal. Opened only by `francois:cohorte:decide`. */
  | { kind: 'cohorte'; projectId: ProjectId; ticketId: string };
```

For a `cohorte` owner: `shell_ensure` with a `shellId` attaches, without one it is `SHELL_NOT_FOUND` and starts
nothing; `shell_create`, `shell_restart` and `shell_rename` are `INVALID_INPUT`; `shell_write`, `shell_resize`,
`shell_dispose` and both events are unchanged. No new error code.

For every owner (review 3): `shell.data` gains `end` and `ShellEnsureData` gains `replayEnd`, both the shell's
output position in UTF-16 code units since its PTY started, so an attach can write exactly what its replay does
not cover.

## 6. Functional requirements & surface tasks

No task commits, pushes, or touches a workflow or CI. Windows is proven by the pull request's checks.

- **FR-1 What can be decided.** The core works it out from the answer that builds the detail. First match wins:

  | Cohorte says | `decisions` |
  |---|---|
  | lost | `takeOver` |
  | a live `driver` and no running detached `drive` | none: another terminal drives it |
  | phase `cp1` | `abandon` |
  | phase `cp2`, `checkpoint.cause` is `not-converging` or `out-of-reach` | `reframe` `defer` `abandon` |
  | phase `cp2`, any other cause (`security` included) or none | `reframe` `abandon` |
  | phase `cp3` | `ship` `abandon` |
  | a feature in phase `pr` | `merge` |
  | status `validate`, no feature | `validate` `reject` |
  | anything else | none |

  `answer` is put first when a `waiting[]` entry is a `question` or a `permission`, or when `answerAt` is
  `terminal` on `rest` or on the checkpoint, unless one of the first two rows matched.
- **FR-2 The commands.** Fixed argv, never a shell string. `<t>` is the ticket id, `<f>` the feature id, both
  checked by `valid_id`:

  | Decision | `cohorte …` | `follows` |
  |---|---|---|
  | `validate` · `reject` | `ticket move <t> backlog` · `ticket move <t> rejected` | false |
  | `ship` | `checkpoint <f> approve --detach` | false |
  | `merge` | `merge <f> --detach` | false |
  | `defer` · `reframe` | `checkpoint <f> defer --detach` · `checkpoint <f> reframe --detach` | false |
  | `abandon` | `checkpoint <f> abandon` | false |
  | `takeOver` | `take-over <f>` | false |
  | `answer`, detached drive running | `autopilot <f> --follow` | true |
  | `answer`, otherwise | `autopilot <f>` | false |

  Never `--json`, `--no-interactive` or `--note`. With `--detach`, Cohorte takes the typed yes here, records it,
  then goes on in the background. A Cohorte that cannot detach a reframe says so and runs it in this terminal,
  which is why `follows` stays false. The words of a reframe are typed in the terminal, when Cohorte asks for
  them; an older Cohorte refuses there, in its own words, and nothing changes.
- **FR-3 Opening.** `cohorte_decide` finds the ticket, reads it again (the detail spec's FR-1, FR-2) and refuses
  a decision FR-1 does not give. One terminal per ticket: a live one is returned as it is, whatever was asked;
  an ended one is replaced. Two calls at once open one terminal.
- **FR-4 Where it runs.** Same folder, account and WSL distro as the project's stream.
  - On this host: current folder = the project's root, `PATH` = the login shell's, `CLAUDE_CONFIG_DIR` set or
    removed as for the stream, `TERM=xterm-256color`. No path goes into the argv, because on Windows
    `cohorte.cmd` would have it read again by `cmd.exe`.
  - In WSL: `wsl.exe -d <distro> --cd <Linux root> --exec bash -lc WSL_EXEC _ …`, a script that keeps the
    terminal as stdin, with the stream's rules for the account folder; `TERM` crosses through `WSLENV`.
  - `COHORTE_RUN_ID` is **kept** when Francois inherited it, and crosses into WSL: Cohorte then still refuses an
    agent that drives Francois.
- **FR-5 Nothing is typed for the user.** The core writes nothing to this terminal by itself. `shell_write` is
  called for it from one place, the terminal component, with what its own input gives. No button, shortcut,
  default or paste helper writes in it. While the past output is written back on return, nothing is sent.
- **FR-6 Choosing a decision.** A decision opens its terminal and takes the focus there. While the ticket has a
  live terminal, the other decisions are not shown. Nothing opens by itself when a ticket is chosen.
- **FR-7 The terminal stays.** It keeps running, with its output, when the user chooses another ticket, another
  screen or a narrower window; coming back shows it again. It sits in the line in hand, else above the flow.
- **FR-8 Closing.** *Close*, and Escape as long as nothing was typed (a documented carve-out: every other key goes
  to the terminal, and Escape too once something was typed). When something was typed, it still runs and `follows`
  is false, *Close* asks in place: *Closing stops what runs here*, with *Close anyway* and *Keep it open*. An
  `answer` that `follows` nothing runs the ticket: it counts as typed from its opening, so it always asks and
  Escape never closes it. After a reload of the window, count any terminal as typed. Closing disposes of the shell.
- **FR-9 The end.** When the command ends, its output stays under *Cohorte has finished*, until *Close*, another
  decision, or another ticket is chosen. No verdict is drawn from the exit code.
- **FR-10 What the ticket shows.** Always what Cohorte reports: a click, a typed word or an exit changes nothing
  by itself. The ticket is read again when the terminal opens, ends or is closed, even if `revision` did not
  move. A failed `cohorte_decide` shows its message beside the buttons and reads the ticket again.
- **FR-11 A permission.** A `waiting` entry of kind `permission` makes the ticket `needsYou` · `permission`, in
  the feed and in the detail, at the rank of a question (a question wins). In the feed, a `question` or
  `permission` entry carries the run id in `ref` and the ticket in `feature`: match it on `feature`, never on
  `ref`; without a `feature` it belongs to no ticket. An unknown kind never fails the reading. It counts and notifies like any ask
  (standing decision 2026-12-26 · ui). No Allow or Deny anywhere.
- **FR-12 Decided elsewhere.** An ask of kind `question`, `permission` or `checkpoint`, with no decision and no
  terminal, reads *Answer in the terminal that runs this ticket*.
- **FR-13 Quitting.** Quitting Francois closes these terminals like the others. A run that `follows` nothing ends
  with them; Cohorte then says what the ticket needs. The screen says so beforehand (§8).

### core

- `src-tauri/src/cohorte/`: `decide.rs` (FR-1 and FR-2, pure; the terminals by ticket; FR-3), `command.rs` (the
  terminal's program, argv and environment, FR-4, sharing the account rules), `detail.rs` (`decisions`,
  `terminal`), `lane.rs` (`permission`), `commands.rs` (`cohorte_decide`, async, body in `ipc::blocking`).
- `src-tauri/src/shell/`: the `cohorte` owner; `open_and_spawn` takes a program, argv, folder and environment, so
  that sessions, projects and Cohorte share one path; one `pub(crate)` function opens a program for an owner. The
  `shell` domain knows nothing of Cohorte, and no dependency cycle is added.
- Register `cohorte_decide`. `kill_all_shells` already covers quitting.
- Tests: each row of FR-1 and FR-2; `defer` absent for `security`, an unknown cause and no cause; `answerAt` on
  `rest` and on the checkpoint; the environment on this host and in WSL, with and without `COHORTE_RUN_ID`; two
  calls at once; the refusals of `shell_*` for this owner; a stand-in program that receives nothing until `write`, then exactly the bytes given; closing ends it; a
  permission in both answers, with a run id in `ref`; an unknown wait kind; serde shapes. The existing shell tests pass unchanged.

### frontend

- `src/features/cohorte/`: `CohorteTerminal.tsx` (xterm, theme from `../shell/xterm-theme`, attach by `shellEnsure`,
  resize, Escape), `CohorteDecisions.tsx` (buttons, closing question, FR-12), `cohorte-decisions.ts` (pure: labels,
  words, what shows when, when *Close* asks), `cohorte-terminal.css`. `CohorteAskBlock` and the pull request block
  host them.
- `src/lib/cohorteStore.ts`: opening, the last failure, *typed* per terminal, FR-10. `src/lib/api.ts`: `cohorteDecide`.
- `permission` in the list (words, glyph) and in the ticket notification (*an agent asks for a permission*).
- `shellStore`, `ShellTerminal` and `editor-root` keep ignoring what is not theirs.
- Dead keys, ⌃C and ⌘K behave as in `ShellTerminal`: reuse its helpers, do not copy them.
- Demo: decisions on the sample tickets, one permission, and a scripted terminal that asks and waits for typing.
- Tests: what shows for each ask; one terminal hides the other decisions; FR-8 cases; FR-10 reads; no state change
  on click; nothing sent during the replay.
- Test of FR-5: over the sources of `src/`, the only call that can reach `shellWrite` for a `cohorte` owner is the
  one fed by the terminal's own input (keys, input method, the user's own paste). Opening, focusing, closing,
  every button and shortcut, and any paste of a text Francois prepared reach it never.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

> full brief: specs/design/type-my-own-decisions-in-a-terminal-inside-the-v.md

Frames 87, 89, 90, 91, 92, 95 and their light twins (`design_files`). Frames win on layout, spacing and glyphs;
this spec wins on content and scope. The lead opened the six dark ones.

- **Decisions:** a row at the foot of the ask block (frames 90, 91), or of the pull request block for *Merge…*
  (frame 92). Labels: *Validate… · Reject… · Ship… · Merge… · Defer… · Reframe… · Abandon… · Take over… · Open the
  terminal* (for `answer`, frame 95). Where the ask takes an answer in words, every decision is quiet and the only
  filled button is the last answer (frame 90): decisions on the left, answers on the right, in one row under the
  field, which may wrap at 720px. Elsewhere the first is filled violet, or outlined in the neutral merge block, and
  the others are quiet; *Abandon…* is never filled. Under the row, on its own line: *Opens a terminal, where you type
  the decision*. Tab order: field, decisions, answers.
- **Terminal:** the frames' recessed block: the command after `$`, then the live terminal, 12.5px Geist Mono on a
  22px line (measured on the drawn row), 6 rows to confirm, 10 for `reframe`, which asks for words, 16 for
  `answer`. Under it, on the left *Esc closes the terminal and changes nothing* while
  nothing was typed, *Cohorte has finished* at the end; on the right *Close*. When `follows` is
  false and the terminal counts as typed (FR-8), the left line is instead: *What runs here stops if you close this
  terminal or quit Francois*.
- **Unlike frames 87, 91 and 92** (decided 2026-12-26): they draw the terminal already open when the ticket is
  looked at. Here the block first shows its decisions, and the terminal opens only when the user chooses one,
  because looking at a ticket must start nothing (C1). The open terminal then looks as drawn.
- **Permission:** title *An agent asks for a permission*, then what it asks to run in the code face.
- **States:** opening (button busy), refused (message in place), live, closing question, ended.
- **Holds at 720px**, in both themes; the terminal takes the block's width and never makes the page scroll sideways.
- **Keyboard:** the buttons are in tab order; the terminal has the focus once open; after closing, the focus
  returns to the decisions, else to the ticket.

## 9. Acceptance criteria / DoD

- [x] C1 — Each of the eight decisions, where FR-1 gives it, opens a terminal on that ticket with FR-2's command
- [x] C1 — A decision that is no longer possible opens nothing and says so
- [x] C2 — A stage's question opens `cohorte autopilot`, following the run when a detached one is live
- [ ] C2 — Answering a real question in that terminal is recorded by Cohorte · runtime
- [x] C3 — Opening a terminal, returning to it or closing it sends no byte; only the terminal's own input does
- [x] C3 — A test proves that no path but the user's own input reaches `shell_write` for this terminal, a paste of a prepared text included
- [ ] C3 — Against the installed Cohorte, Enter alone or any other word confirms nothing, `yes` does · runtime
- [x] C4 — A permission request makes the ticket need me, shows what is asked, leads to the terminal, and no other control grants it
- [x] C4 — When another terminal runs the ticket, the view says to answer there and offers nothing
- [x] C5 — After the end or a close, the ticket is read again and shows what Cohorte reports
- [ ] C5 — Giving up on validate, ship, merge and abandon leaves the ticket unchanged · runtime
- [ ] The terminal and its output survive a change of ticket and of screen · runtime
- [ ] A shipped or merged ticket goes on after its terminal is closed · runtime
- [ ] A reframe asks for the words in the terminal, before the yes · runtime (needs the Cohorte release planned before this merges)
- [x] Closing a terminal that runs the ticket asks first, and the screen says quitting Francois stops that run
- [x] An inherited `COHORTE_RUN_ID` reaches the command
- [ ] The frames and their light twins match, without the parts §2 leaves out · runtime
- [ ] Holds at 720px wide, in both themes · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided, 2026-12-26** (by the developer's Claude session, under their delegation; checked in Cohorte 1.10.0)

- The terminal opens when a decision is chosen, never with the ticket.
- Ship, merge, defer and reframe pass `--detach`.
- A terminal that runs the ticket is kept; closing it asks first, and the screen says that quitting stops the run.
- No text field and no `--note` for a reframe: user text never goes through `cohorte.cmd`. Cohorte will ask for the
  words in the terminal, before the yes, in a release planned before this ticket merges.
- Defer is offered only for the causes `not-converging` and `out-of-reach`.
- Closing a Cohorte terminal hangs it up, then kills its process group 10 s later (macOS and Linux). Cohorte stops
  its agents itself on a hang-up (up to 4 s) and records where the ticket stands; its agents have their own process
  groups, so an early kill would leave them working unseen.
- Quitting Francois only hangs up: no group is killed, and quitting is never delayed. A program that ignores the
  hang-up survives a quit.
- A terminal with no record in the window (after a reload) counts as already attached, unless its `cohorte_decide`
  is still pending.

**Assumptions**

- The wait kinds `question` and `permission`, their `what`, and `answerAt` come from the published schema of
  Cohorte 1.10.0 (`autopilot-status`). The feed uses the same two kinds (confirmed at CP1 from Cohorte's code).
- Take over is offered only when Cohorte says the ticket is lost, not for a driver that merely hangs.
- FRAN-137 edits the same contract file, `detail.rs`, `command.rs` and store; whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### Decisions — build

- [x] MEDIUM · src-tauri/src/cohorte/decide.rs · decision · apply "Do not offer Merge there" to a `pr` ticket with no feature

### Review 1 — 2026-12-26 (nothing waived; every item with its test)

- 2026-12-26 — 8 findings, all fixed (what was decided on the way: §10)

### Review 2 — 2026-12-26 (four small things before shipping)

- 2026-12-26 — 4 findings, all fixed

### Merge with main — 2026-12-26 (conflicts with take-pause-or-stop-a-ticket-from-the-view)

- 2026-12-26 — 1 item, fixed: both features kept (actions and decisions, both commands, both fields); a read dropped by a terminal event no longer releases an action waiting for it (`src/lib/cohorteStore.ts`, tested)

### Review 3 — 2026-12-26 (the four findings and the deferred one; every item with its test)

- 2026-12-26 — 6 items (the four findings, the core half of the first, the deferred one), all fixed

### Merge with main — 2026-12-26 (conflicts with approve-a-plan-reply-to-the-lead-and-answer-chec)

- 2026-12-26 — 2 items (core and frontend conflicts), all fixed: both features kept, decision buttons left, answer buttons right

### PR checks 1 — 2026-12-26 (CodeQL red on PR #336)

- [x] HIGH · src/features/cohorte/cohorte-terminal.ts:37 · ci · CodeQL "Inefficient regular expression": `OTHER_REPORTS` may backtrack exponentially on `ESC P` followed by many `a ESC P` (`[\s\S]+` inside the outer `+`). Make it linear and keep exactly the same accepted language: CSI reports repeated, then at most one final `ESC ]`/`ESC P` + one or more characters of anything, never the empty string. — fixed: the OSC/DCS string is now matched once, last, outside the repetition (same accepted language, tests pin it). Fixed from the CI alert, not reproduced here: CodeQL does not run locally and no input made the old regex slow; the CI's next run is the proof.

### Seen on screen — 2026-12-26 (after the merge with approve-a-plan, 1280 and 720; frame 90)

- [x] MEDIUM · src/features/cohorte/CohorteAskBlock.tsx:43 · quality · When `ask.answers` is not empty, every decision that opens a terminal is quiet (ghost, as Abandon, Reframe and Defer in frame 90, node 513:47298); the only filled button is the last answer. Without an answer (checkpoint 3: Ship; a lost run: Take over) the first decision keeps its emphasis, unless it is Abandon: Abandon is never the filled button, even alone. Test: exactly one `attention` button for checkpoint 1, checkpoint 2 and checkpoint 3. — fixed: `quiet` tone in `cohorte-decisions.ts`, tested
- [x] MEDIUM · src/features/cohorte/CohorteAskBlock.tsx:43 · quality · Layout of frame 90: under the field, ONE row with the decisions on the left and the answers on the right, then *Opens a terminal, where you type the decision* on its own line UNDER that row (today it sits inside the decisions' block and pushes the answers to a second row, 66px lower). At 720px the row may wrap, no text cut. — fixed: `CohorteAnswer.tsx` hosts the decisions, `cohorte-detail.css`; not looked at on screen
- [x] LOW · src/features/cohorte/CohorteAskBlock.tsx:43 · quality · Tab order follows the screen: field, decisions, answers (DOM order), without moving a mounted terminal in the tree. — fixed: DOM order, tested; an open terminal takes the decisions' place, above the answers
- [x] LOW · src-tauri/src/shell/program_tests.rs:238 · test · Make the position test independent of where a PTY read cuts the final characters. — fixed: every line carries the multi-byte characters
- [x] LOW · origin/main · merge · Merge origin/main (#338: ⌘⏎ only where there is one answer button; keep its behaviour and spec text exactly as on main) — done by hand by Enzo's Claude session (merge commit, no conflict)
