---
feature_id: decide-with-a-button-not-a-terminal
title: Decide with a button, not a terminal
status: shipped
branch: feat/decide-with-a-button-not-a-terminal
created: 2026-12-30
migrations: false
reviewed_base: bdd78d1f740c67e51d3dbb9b3b9ac59495fd55f2
reviewed_digest: 60fcbf2c4ade2a14
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-49349
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48382
---

# Decide with a button, not a terminal

Ticket: FRAN-193 (epic FRAN-191). Amends `type-my-own-decisions-in-a-terminal-inside-the-v` ("the terminal
spec") and `approve-a-plan-reply-to-the-lead-and-answer-chec` ("the answer spec"). Written against `origin/main`
at `cd0c2387` (#354), which the flow merges before the build.

## 1. Goal & user story

Validate, reject, ship, merge, defer, reframe, abandon and take over open a terminal where the developer types
*yes*. They want a button, and a confirmation in place for what cannot be undone. Cohorte takes these decisions
from a person only, and that stays true: nothing is confirmed without the user's click.

## 2. Scope

**In**

- The eight decisions, and *Approve* with nothing typed, from the ticket's bar, with no terminal shown.
- A confirmation in the bar for ship, merge, abandon, reject and take over, in Cohorte's own words.
- A field for the words of a reframe or a defer.
- Today's terminal, offered only when Cohorte asks something Francois does not recognise.

**Out (non-goals)**

- A `francois` verb, an MCP tool or a session tool for any decision.
- An agent's permission request and the questions Cohorte keeps for a terminal: they still open one.
- The frames' *Decide* tab, side column and header figures (FRAN-196, 197, 198). Counting files or unproven
  criteria in Francois: the confirmation shows what Cohorte prints.
- Any change in Cohorte.

**Effect on the product**

- changed: Validate, reject, ship, merge, defer, reframe, abandon or take over a Cohorte ticket from its page with a button, without a terminal.
- added: Before a Cohorte ticket is shipped, merged, abandoned, rejected or taken over, read what Cohorte says will happen, then confirm or cancel in place.
- added: Say in your own words why a Cohorte ticket is reframed or deferred, on its page.
- changed: Approve a Cohorte ticket's plan with or without words.
- added: When Cohorte asks something Francois does not expect, read its words and open the terminal to answer it yourself.
- changed (rule): Francois never confirms a Cohorte decision by itself: each one needs the user's click, and a confirmation Francois does not recognise is never answered.
- removed: Typing these decisions in a terminal as the usual way.

## 4. Data model

No persistence, no migration. A confirmation lives in the core's memory and ends with the app.

## 5. CONTRACT

Same domain, same file: `contract/cohorte-tickets.ts`, extended. No new error code.

```ts
/** `approve`: a plan, with no words. Never listed in `CohorteTicketDetail.decisions`; possible when `ask.answers` holds it. */
export type CohorteDecision =
  | 'validate' | 'reject' | 'ship' | 'correct' | 'merge' | 'defer' | 'reframe' | 'abandon' | 'takeOver' | 'answer' | 'approve';

/** What a button decides. `answer` and `correct` (decide-tab spec FR-15) still open the terminal. */
export type CohorteClickDecision = Exclude<CohorteDecision, 'answer' | 'correct'>;

/** Those the user confirms after reading Cohorte's words. The others are confirmed by the click itself. */
export const COHORTE_CONFIRMED = ['reject', 'ship', 'merge', 'abandon', 'takeOver'] as const;

export type CohorteDecisionStep =
  /** Cohorte took it. The new state is read from Cohorte, never from this. */
  | { kind: 'taken' }
  /** Cohorte waits for a yes. Nothing is decided. `token`: opaque, valid once. */
  | { kind: 'confirm'; token: string; asks: string }
  /** Cohorte asked something else. It got no answer and was closed. `confirmed`: a yes had already been given. */
  | { kind: 'unexpected'; says: string; confirmed: boolean };
// `asks` and `says`: Cohorte's words, sanitized plain text, line breaks kept, ≤ 4000.

// francois:cohorte:startDecision — runs the decision up to Cohorte's confirmation (≤ 60 s).
//   invoke('cohorte_start_decision', payload) → Promise<Result<CohorteDecisionStep>>
export interface CohorteStartDecisionRequest {
  projectId: ProjectId;
  id: string;
  decision: CohorteClickDecision;
  /** `reframe`: required. `defer`: optional. Any other decision: INVALID_INPUT. Sent as they are. */
  words?: string;
  /** `ask.since` of the ask on screen, absent when it has none. Another value in the fresh read: nothing is run. */
  askedAt?: number;
}
export type CohorteStartDecisionResponse = Result<CohorteDecisionStep>;

// francois:cohorte:endDecision — the user's click on a `confirm` step (≤ 60 s).
//   invoke('cohorte_end_decision', payload) → Promise<Result<CohorteDecisionStep | null>>
export interface CohorteEndDecisionRequest {
  token: string;
  /** false: Cancel. Cohorte is closed unanswered; the result is null, also when the token is no longer known. */
  confirm: boolean;
}
export type CohorteEndDecisionResponse = Result<CohorteDecisionStep | null>;
```

Errors of both: `INVALID_INPUT` (no such ticket; words missing, not allowed, too long or with a hidden control
character: nothing was read or run) · `COHORTE_REFUSED` (Cohorte's words, ≤ 1000) · `COHORTE_ACTION_FAILED` (one
sentence of FR-9) · `COHORTE_READ_FAILED` (nothing was run) · `INTERNAL`. No message repeats `words`.

`endDecision` never returns `confirm`. `cohorte_decide` is unchanged, and also takes `approve`.

## 6. Functional requirements & surface tasks

No task commits, pushes, or touches a workflow or CI.

- **FR-1 What is possible.** The terminal spec's FR-1 is unchanged. `approve` is possible when the fresh read's
  `ask.answers` holds it.
- **FR-2 The commands.** The terminal spec's FR-2, unchanged: fixed argv, never a shell string, never `--json` or
  `--no-interactive`. `approve` is `checkpoint <f> approve --detach`. With words, `reframe` and `defer` get one more
  argument, `--note=<words>`, byte for byte. Words are checked by `answer::words_problem`. A command that carries
  words never goes through `cmd.exe`: on Windows it runs the CLI's `cli.js` with node, as the answer spec does, and
  is refused (`NOT_UNCHANGED`) when that is not possible. Francois never writes a note of its own.
- **FR-3 Start.** In order: check the words; find the ticket; take its turn (`Acting`), else `BUSY`; read it again;
  refuse with `MOVED_ON` when the decision is not possible or `ask.since` differs; run the command in a PTY that no
  screen shows, with the terminal spec's folder, account, `PATH`, distro and environment. The PTY is wide enough
  that Cohorte's lines are not folded. Its writer comes from `pty_util::writer_of`.
- **FR-4 Recognising.** One pure function, one table: for each decision, the confirmation Cohorte prints, taken from
  the captures in `fixtures/v1.16.0`. It matches when the output, cleaned of terminal sequences, **ends** with that
  prompt and nothing more comes for 300 ms. A name or a title in the output is never enough to match. Anything
  else that waits (no output for 10 s, still running) is *unexpected*. A decision with no capture has no row in the
  table: whatever it asks is *unexpected*. A prompt is never written from memory, from help text or by guess.
- **FR-5 One yes.** The core writes `yes` and Enter:
  - for `validate`, `approve`, `reframe` and `defer`: as soon as the prompt is recognised, because the click was the
    confirmation;
  - for the five of `COHORTE_CONFIRMED`: only in `endDecision` with `confirm: true`, after one more fresh read that
    still allows the decision with the same `ask.since` (else closed, `MOVED_ON`).

  At most one yes per run, whatever is asked next. The only other thing the core writes is the reply to a
  cursor-position query (`ESC[6n` → `ESC[1;1R`), which Windows' console needs before the program starts.
- **FR-6 Anything else.** An unexpected prompt is never answered: the run is hung up and the step is `unexpected`,
  with Cohorte's words.
- **FR-7 The open confirmation.** The token is random and valid once. The ticket's turn is held while it is open.
  It is hung up unanswered on Cancel, after 5 minutes, when Francois quits, and when anything else is asked of the
  same ticket (another start, `act`, `answer`, `answerQuestion`, `decide`), which then goes on. An `endDecision` with
  `confirm: true` on an unknown token is `COHORTE_ACTION_FAILED`, *expired*.
- **FR-8 After the yes.** The run is never hung up because it is slow and never started again. Its end gives the step:
  the exit codes Cohorte documents for "nothing waits", "a checkpoint waits" and "a question is parked" (0, 2, 3) are
  `taken`; 4 is *elsewhere*; any other is `COHORTE_REFUSED` with its last words, or *not confirmed* without any. After
  60 s the answer is *not confirmed* and the run goes on; the turn is freed when it ends. A run that ends by itself
  **before** any prompt is read the same way.
- **FR-9 Sentences.** `MOVED_ON`, `BUSY`, `NOT_STARTED`, `UNCONFIRMED`, `ELSEWHERE`, `NOT_UNCHANGED` as they are, and
  *This confirmation has expired. Nothing was done.*
- **FR-10 Persons only.** An inherited `COHORTE_RUN_ID` still reaches the command, so Cohorte refuses an agent that
  drives Francois. No verb of the `francois` command line, of its MCP tools or of a session starts or ends a
  decision. In the webview, only a pointer or keyboard click on a button of the ticket's bar calls the two commands.
- **FR-11 The bar.** A decision of `COHORTE_CONFIRMED` starts at the click; its button is busy until Cohorte asks. The
  bar then becomes the confirmation: Francois's sentence (§8), `asks`, *Cancel* and the verb. *Cancel* takes the
  focus and Escape cancels. The verb ignores clicks and keys for 0.8 s after it appears: it sits where the first
  button was, and a double-click must not ship. Choosing another ticket, leaving the screen or hiding the bar cancels.
- **FR-12 Words.** *Reframe…* and *Defer…* open a field in the bar with *Cancel* and the verb. A reframe needs words;
  a defer does not. The text stays when Cohorte refuses, and until it is taken or the ticket is left.
- **FR-13 Approve with nothing typed.** On the *Plan* tab, *Approve* with a blank field starts `approve` in one click;
  with words it is the answer spec's *Approve*, unchanged. From another tab the click still only leads to the plan.
  *Reply to the lead* still needs words.
- **FR-14 Unexpected.** The bar shows *Cohorte asked something Francois does not answer*, `says`, *Dismiss* and *Open
  the terminal* (`cohorte_decide` on the same decision). When `confirmed` is false it adds *Nothing was done*; else
  *Your confirmation was sent. The ticket shows what Cohorte reports*. Only here does a terminal open for these.
- **FR-15 What the ticket shows.** Always what Cohorte reports. The ticket is read again after every step that is not
  `confirm`, every error and every cancel. Nothing is retried, and nothing about a decision is stored: after a restart
  the page shows Cohorte's state and starts nothing.

### contract (lead)

- First, look at `src-tauri/src/cohorte/fixtures/v1.16.0`: a capture that is missing is named in the build's report, with
  the decision that will therefore still go through the terminal.
- `contract/cohorte-tickets.ts` as in §5, with the two bindings in its header.

### core

- `src-tauri/src/cohorte/confirm.rs`, new, tests in `confirm_tests.rs`: the registry of open confirmations (FR-7), one
  run in a PTY (FR-3, FR-5, FR-8). It builds on `Acting`, `Limits` and the sentences of `act.rs`.
- `src-tauri/src/cohorte/prompt.rs`, new and pure: cleaning the output (reuse `strip_control_sequences`, moved to a
  leaf module if importing it makes a cycle) and the table of FR-4.
- `decide.rs`: `Approve` in `CohorteDecision` and `command_of`, never in `decisions()`. `command.rs`: a terminal
  program that can carry words (the `direct` path with node). `commands.rs`: the two commands, `async`, body in
  `ipc::blocking`; the other ticket commands first close an open confirmation. Register in `main.rs`; close on quit.
- Tests, on a stand-in program in a real PTY: each captured prompt is recognised for its decision and no other; a
  changed word, a second question, a prompt quoted inside a title and trailing output are not; nothing is written
  before `endDecision`; exactly `yes` and Enter once, after two calls at once too; Cancel, expiry, another action and
  quit write nothing; a plan that changed between the two steps gets no yes; words arrive byte for byte and never
  through `cmd.exe`; `COHORTE_RUN_ID` kept; exit codes; a slow run is not killed; serde shapes.
- A test that no source of `src-tauri/src/cli` or of the session tools names the two commands or the registry.

### frontend

- `src/lib/cohorte-confirm.ts`, new and pure: the state of a decision in hand (idle, words, starting, to confirm,
  sending, unexpected, failed), who may act and when, FR-11's delay with an injected clock.
- `src/lib/cohorteStore.ts` (keep it under 1000 lines) and `src/lib/api.ts`: `cohorteStartDecision`,
  `cohorteEndDecision`, FR-15's reads.
- `src/features/cohorte/`: `CohorteConfirm.tsx` (confirmation, field, unexpected), `cohorte-decisions.ts` (labels,
  sentences; `DECISIONS_HINT` goes), `CohorteBar.tsx`, `CohorteDecisions.tsx`, `useCohorteAnswer.tsx` and
  `cohorte-answer.ts` (FR-13). Reuse `useDismiss` and the pattern of *Stop now*; styles in `cohorte-ticket.css`.
- `cohorte-terminal.test.ts` stays true as it is: the webview writes nothing to a terminal but the user's own input.
  Add the same kind of scan for FR-10: the two wrappers are called from the store only, and the store's actions from
  the bar's buttons only.
- Demo: one ticket per decision, one that asks something unexpected, one refused.
- Tests: the five confirm and the four do not; each state; the delay; cancel on leaving; words kept on a refusal;
  *Approve* blank, with words, from another tab; the terminal offered only on `unexpected`.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row, and the terminal spec's row says what still opens a terminal.

## 8. Design brief

> full brief: specs/design/decide-with-a-button-not-a-terminal.md

- **Frame 536:49349, to confirm:** the bar is tinted `--tint-attention`; left, the sentence then the detail; right,
  *Cancel* (outlined) and the verb (filled violet), where *Ship…* was. Unlike the frame, the detail is Cohorte's own
  words, on their own lines above the row when they do not fit on one, at most 8 lines, then they scroll.
- **Sentences:** *Ship this ticket?* · *Merge this ticket?* · *Abandon this ticket?* · *Reject this ticket?* · *Take over
  this ticket?* Verbs: *Ship · Merge · Abandon · Reject · Take over*. In flight: the verb is busy, *Cancel* disabled.
- **Labels:** a `…` says that a step follows: *Reject… · Ship… · Merge… · Abandon… · Take over… · Reframe… · Defer…*;
  *Validate* has none.
- **Frame 536:48382, plan:** *Your words*, with *optional to approve* on the right; placeholder *Say what to change, or
  what you agree to*. *Abandon…* left; *Reply to the lead*, then *Approve* filled, right.
- **Words of a reframe or a defer** (no frame): the same field, above the bar's row, with *Cancel* and the verb.
- **States:** starting (busy), to confirm, sending, unexpected (Cohorte's words in the code face), refused, expired.
- **Keyboard:** *Cancel* first, then the verb. After a cancel the focus returns to the button that opened it. The
  confirmation is announced (`role="alertdialog"`, labelled by the sentence).
- **Holds at 720px** in both themes: the row wraps, no word is cut.

## 9. Acceptance criteria / DoD

- [x] C1 — Each of the eight decisions, from its button, reaches Cohorte with FR-2's command and no terminal is shown
- [x] C1 — A capture of the installed Cohorte's prompt exists for each of the eight decisions (*Approve* without words asks nothing)
- [ ] C1 — Against the installed Cohorte, a decision taken with the button moves the ticket on · runtime
- [x] C2 — Ship, merge, abandon, reject and take over ask in the bar, with Cohorte's words, before any yes is written
- [x] C2 — Cancel, Escape, leaving the ticket and expiry write nothing; the ticket is unchanged
- [x] C2 — The verb ignores a click in its first 0.8 s
- [x] C3 — A reframe cannot be sent without words, a defer can; the words reach Cohorte byte for byte, never through `cmd.exe`
- [x] C4 — *Approve* with a blank field on the plan approves it in one click, and never a plan that changed since it was shown
- [x] C5 — A prompt that is not the captured one gets no answer, its words are shown, and the terminal is offered only then
- [x] C5 — A refusal shows Cohorte's words and keeps the user's text
- [x] C6 — No `francois` verb, MCP tool or session tool reaches a decision; an inherited `COHORTE_RUN_ID` reaches the command
- [ ] C6 — From an agent of a Cohorte run, Cohorte refuses the decision · runtime
- [x] C7 — One run writes at most one yes, two clicks at once included; nothing is retried or stored
- [ ] C7 — Francois closed during a decision: at the next start the page shows what Cohorte reports · runtime
- [ ] The prompts are recognised through Windows' console, and the Rust tests pass there · pr-checks
- [x] The two frames and their light twins match, without the parts §2 leaves out · runtime — checked by hand by the developer, 2026-12-30 (demo of this branch with FRAN-197 merged in, 720 and 1440 px, both themes, against both frames: the layout matches); no stage does it again
- [x] Holds at 720px wide, in both themes · runtime — checked by hand by the developer, 2026-12-30 (nothing overflows because of this ticket); no stage does it again
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-30**

- Francois types the *yes* itself, after the user's click. Cohorte will record it as typed at a terminal although it
  was a click. This reverses the first half of the standing decision of 2026-12-26 (security) on typed decisions.
- The confirmation shows Cohorte's own words.
- When Francois does not recognise what is asked, it answers nothing, shows the words, and only then offers the terminal.
- The developer adds the captures of Cohorte 1.16.0's prompts to `src-tauri/src/cohorte/fixtures/v1.16.0`.

**Settled by the captures, 2026-12-30** (`fixtures/v1.16.0/prompt-*.txt`, taken on a real terminal with FR-2's commands;
they were not there when the spec was approved at CP1)

- Each prompt is one whole line naming the ticket: its title in quotes for validate and reject, its feature id for the
  others. A row of FR-4's table is a template filled from the fresh read and compared as a whole line.
- *Take over* has two forms: no live holder, and held by another process (its pid, digits only).
- Cohorte asks for one yes, *Ship* included. A reframe and a defer with `--note` still ask for it.
- *Approve* without words asks nothing, so it has no row. Cohorte 1.16.0 and 1.17.0 refuse it with `--detach` (exit 1,
  *--note is required*), fixed in 1.17.1. FR-2's command stays, no note is added, and the refusal is shown with
  Cohorte's words, without a terminal (developer's answer, 2026-12-30).
- *Take over* returns at once after the yes. *Abandon* first runs a `learn` stage in that process and can pass 60 s
  (FR-8): the ticket's turn stays taken until it ends.

**Still open**

- What `learn` prints. A quiet run whose last line has no line break and reads as a question is hung up as a second
  question (FR-5, FR-6), after 10 s of silence within the first 60 s. A capture of an abandon after the yes would
  tell whether this can happen.

**Assumptions**

- A later Cohorte that rewords a prompt falls back to the terminal until its captures are added. That is wanted.
- 0.8 s, 5 minutes, 10 s and 300 ms are chosen here, not measured.

## Rollback

- **Revert:** revert the merge commit and ship a new version; the decisions open their terminal again.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-30 — the captures are there

- 2026-12-30 — 2 findings, all fixed (the prompt table filled from the nine captures, each tested, with the title as Cohorte writes it; *Approve* without words tested both ways).

### 2026-12-30 — merge with the Decide tab (#355)

- 2026-12-30 — 1 finding, fixed (conflicts resolved: checkpoint 3's *Correct…* stays typed in the terminal and is refused by `startDecision`; *Repair* sits beside the buttons, closes an open confirmation and waits for a decision in flight).

### 2026-12-30 — review, REVISE

- 2026-12-30 — 11 findings, all fixed (only an unfinished prompt line gets the yes; a decision in flight stays reported after leaving; a late second question and an ignored hang-up are ended; confirmations, old refusals, focus, stylesheet imports and two tests tidied).

### 2026-12-30 — merge with the Activity tab

- 2026-12-30 — 1 finding, fixed (conflicts resolved: `startDecision` / `endDecision` moved to `src/lib/cohorte-api.ts` and their demo handlers to `src/demo/cohorte-demo.ts`, where `main` now keeps the Cohorte code; both rows kept in the feature map).

### 2026-12-30 — the developer's screen check, two corrections

- 2026-12-30 — 2 findings, all fixed (the confirmation bar no longer shows ` — type yes to confirm:`, display only, and the demo uses the captured prompts; `decide()` clears a failed hand, ticked in the backlog).
