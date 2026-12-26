---
feature_id: approve-a-plan-reply-to-the-lead-and-answer-chec
title: Approve a plan, reply to the lead and answer checkpoint 2 from the view
status: shipped
branch: feat/approve-a-plan-reply-to-the-lead-and-answer-chec
created: 2026-12-26
migrations: false
reviewed_base: 0ed888435cd6b46d0908052636b2c066d595de73
reviewed_digest: 071ef2a424edd1aa
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=505-64440
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65022
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=513-47298
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-53975
---

# Approve a plan, reply to the lead and answer checkpoint 2 from the view

Ticket: FRAN-136 (epic FRAN-132). Builds on `specs/take-pause-or-stop-a-ticket-from-the-view.md` ("the act spec",
FRAN-137, merged in #335) and `specs/see-where-a-ticket-stands-and-what-it-asks-of-me.md` ("the ticket spec").

This branch holds #335 (`bdd25e9e`): the core runner, the error codes and the store extended here are in the tree.

## 1. Goal & user story

A developer reads in Francois what a Cohorte ticket asks, then goes to a terminal to answer. From the ticket panel they
can now approve a plan, reply to the lead, and continue or correct at checkpoint 2, in their own words. The most common
answers no longer need a terminal, so tickets restart sooner.

## 2. Scope

**In**

- *Approve* and *Reply to the lead* at checkpoint 1, *Reply* when the lead waits, *Correct* and *Continue* at
  checkpoint 2. Each one needs the user's own words.
- What the lead asks when it waits: its unanswered questions, else its last message when Cohorte publishes it. To read
  only; the answer is typed in the field.
- Cohorte's own words when it refuses, with the text kept.

**Out (non-goals)**

- Decisions typed in a terminal: validate, reject, ship, merge, defer, reframe, abandon, take over, answer a stage's
  question (FRAN-138). The three left-hand buttons of frame 90 and the note under them belong to it.
- Granting a permission an agent asks for.
- *What the lead decided* and *Open the spec* of frame 85: Cohorte does not publish them; the plan stays shown instead.
- Answering from the list, the roster, a notification or the palette. Keeping a draft after Francois quits.

**Effect on the product**

- added: Approve a Cohorte ticket's plan, or reply to the lead to change it, in your own words, without a terminal.
- added: Read the questions the lead asks when it waits for you, and reply in your own words.
- added: At checkpoint 2, tell a Cohorte ticket to continue, or what to correct, in your own words.
- added: When Cohorte refuses an answer, read why and find your text as you left it.

## 4. Data model

Nothing is stored. Drafts live in memory. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended. No new error code, no change to an existing shape.

```ts
/** What the user can answer. `reply` goes to the lead, whether it waits or its plan does. */
export type CohorteAnswer = 'reply' | 'approve' | 'correct' | 'continue';

/** The longest text that can be sent, in UTF-16 code units (`string.length`). */
export const COHORTE_WORDS_MAX = 6000;

export interface CohorteTicketAsk {
  // …existing fields, unchanged
  /** What can be answered from here, in the order of CohorteAnswer. [] when nothing. Decided by the core. */
  answers: CohorteAnswer[];
  /** Cohorte takes the answer to this one only in a terminal; `answers` is then []. */
  terminalOnly?: true;
  /** What the lead asks. Only for kind 'lead', and absent when Cohorte publishes neither form. */
  lead?: CohorteLeadAsk;
}

/** Exactly one of the two: `questions` when there are any, else `message`. Sanitized plain text, line breaks kept. */
export interface CohorteLeadAsk {
  questions?: CohorteLeadQuestion[]; // 1 to 20
  message?: string; // ≤ 8000
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

export interface CohorteLeadQuestion {
  question: string; // ≤ 4000
  header?: string; // ≤ 200
  multiSelect: boolean;
  options: { label: string; description?: string }[]; // ≤ 20; label ≤ 300, description ≤ 2000
}

// francois:cohorte:answer — sends one answer in the user's words. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_answer', payload) → Promise<Result<null>>
export interface CohorteAnswerRequest {
  projectId: ProjectId;
  id: string;
  answer: CohorteAnswer;
  /** Sent as they are: never trimmed, cut or completed. */
  words: string;
  /** `ask.since` of the ask on screen, absent when it has none. Another value in the fresh read: nothing is sent. */
  askedAt?: number;
}

/**
 * ok: Cohorte took the answer; the new state is read from Cohorte, never from this answer. ok:false codes, as for
 * CohorteActResponse:
 * 'INVALID_INPUT' (no such ticket; words blank, too long, or holding a control character other than a line break or
 * a tab; nothing was read or sent) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (message: one sentence of §8) · 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'.
 * No message ever repeats `words`.
 */
export type CohorteAnswerResponse = Result<null>;
```

Rust mirrors: `CohorteAnswer`, the three new fields of the ask, `CohorteLeadAsk`, `CohorteLeadQuestion`. `cohorte_act` keeps its shape and still never passes a note.

## 6. Functional requirements & surface tasks

- **FR-1 What can be answered.** Computed in the core from the same `cohorte` answer as the ask; first match wins:

  | Ask | `answers` |
  |---|---|
  | `feature.checkpoint.answerAt` or `rest.answerAt` is `terminal`, for a checkpoint or a waiting lead | none, `terminalOnly` |
  | `lead` | `reply` |
  | `checkpoint`, number 1 | `reply`, `approve` |
  | `checkpoint`, number 2, `feature.checkpoint.cause` is `security` or `out-of-reach` | `correct` |
  | `checkpoint`, number 2, any other `cause`, or none | `correct`, `continue` |
  | anything else (checkpoint 3 or no number, `validate`, `question`, `failed`, `lost`, a kind added later) | none |

- **FR-2 Checked again before sending.** Same path as an action: `find`, the ticket's turn (`Acting`, shared, so an
  answer and an action never run at once on one ticket), a fresh read, then the answer only if it is in that read's
  `answers` **and** that read's `ask.since` equals `askedAt` (both absent is equal). A plan that changed since is
  therefore never approved unseen.
- **FR-3 The commands.** These, and no other verb or flag. The ticket id, never the feature's:

  | Answer | argv |
  |---|---|
  | `reply`, the lead waits | `lead <ticket> --note=<words> --detach` |
  | `reply`, checkpoint 1 | `checkpoint <ticket> correct --note=<words> --detach` |
  | `approve` | `checkpoint <ticket> approve --note=<words> --detach` |
  | `correct` · `continue` | `checkpoint <ticket> correct` · `continue`, then `--note=<words> --detach` |

  each followed by `--json --no-interactive --project <root>`. The words are bound to their flag in **one** argument, so
  text that starts with `--` can never be read as a flag.
- **FR-4 Exactly the user's words (C2).** What the field holds is what Cohorte receives, byte for byte: no trim, no
  cut, no line break changed. Text that cannot be sent that way is refused before anything runs.
- **FR-5 Windows.** An npm install puts a `cohorte.cmd` on PATH, which `cmd.exe` reads. **The words never go through
  it.** When `program()` resolves to a `.cmd` or `.bat`, an answer runs `node <entry> <args>`, where `<entry>` is
  `node_modules\@plica\cohorte\bin\cli.js` beside the shim and `node` is the absolute path `resolve_program` finds, never
  one from the current folder. No entry or no node: nothing is sent and the sentence of §8 shows. No fallback to the
  shim, no flattening. Reads and actions keep the shim. Inside WSL the argv goes through `--exec` and `"$@"`, as for an
  action, so no shell parses the words.
- **FR-6 Reading Cohorte's answer.** `act.rs`'s `answer()` rules for *take*, unchanged, plus one row, for `answer` only:

  | Answer | Result |
  |---|---|
  | `cohorte.error/1` | `COHORTE_REFUSED` with its words |
  | `cohorte.detached/1`, `detached` an object, or `null` with `exitCode` 0 or 2 | ok |
  | `cohorte.detached/1`, `detached: null` and `exitCode` 4; `cohorte.flow-step/1` with `rest.waiting` `elsewhere` | `COHORTE_ACTION_FAILED`, *driven elsewhere* |
  | `cohorte.detached/1`, `detached: null`, any other `exitCode` or none | `COHORTE_ACTION_FAILED`, *ended at once* |
  | anything else | `COHORTE_ACTION_FAILED`, *not confirmed* |

- **FR-7 The state shown is Cohorte's (C1, C3, C4).** A click changes only the block (busy). Whatever the answer, the
  ticket is read again; nothing on screen moves before Cohorte reports it.
- **FR-8 The text is kept until the ticket has moved (C4).** One draft per ticket, in the store, kept across a change of
  ticket and of screen. An *ask* is identified by its kind, checkpoint, `since` and, for a lead, what it asks (`lead`):
  a lead that already came back with other questions is another ask.
  - Refused or failed: the draft stays, editable, with the reason under the buttons until the next send on that ticket.
    Unlike an action's failure, it stays when another ticket is chosen, as the draft does.
  - Accepted: the field is read-only with the words in it, the buttons are disabled, and *Sent…* shows. A read that no
    longer shows this ask drops the draft. The same ask still there in a read started 10 s or more after the answer
    (one read is asked for then): the draft is editable again and the *still waits* sentence shows.
- **FR-9 The keyboard.** ⌘⏎, or Ctrl+⏎, in the field sends what `chordAnswer(answers)` returns: `approve` at
  checkpoint 1, `continue` at checkpoint 2, `reply` when the lead waits, else nothing: where *Continue* is not offered,
  it never sends *Correct* instead. That pure function is the only place that knows it. It obeys the same conditions as the button: blank, too long, busy or sent, it does nothing. A
  composing key never sends. ⏎ alone is a line break.
- **FR-10 What the lead asks.** Read in the core, for a `lead` ask only; the first that gives something wins:
  1. the `questions[]` of every entry of `feature.questions` whose `stage` is `lead` and whose `answers` is null or
     absent, in Cohorte's order: `question`, `header`, `multiSelect`, `options[]` (`label`, `description`);
  2. `rest.message`, a string that Cohorte 1.12 is to publish: optional, absent in 1.10.0;
  3. nothing: `lead` is absent and the view says that the message is not available here.

  Read loosely: an entry or a question of another shape is skipped, never an error. Texts go through `sanitize` or
  `sanitize_lines`. Anything over the limits of §5 is cut at its end, and `cut` says so. Shown as plain text, never
  markup, never links. **Read-only:** no option can be clicked, and nothing of it is put in the field.
  The log (`drive`) is not read: Cohorte drops it when the run ends, which is when the lead waits.

**Security**

- **SEC-1** Every answer follows one click, or one chord, on that ticket (C5). None is sent, repeated or prepared by
  Francois: no default text, no retry, no send at start-up, on focus or on a notification. An empty field sends nothing.
- **SEC-2** The core holds the closed list of FR-3. Checkpoint 3 and every person-only verb cannot be expressed.
- **SEC-3** Argv only, ids through `valid_id`, no shell, no `cmd.exe` on the words.
- **SEC-4** As for an action: the project's own folder and account, an inherited `COHORTE_RUN_ID` kept, no terminal
  imitated. A refusal is shown, never worked around.
- **SEC-5** The words are never logged, stored or put in an error by Francois. They are visible in the machine's process
  list while the command runs, as when typed in a terminal.

### core

- `act.rs`: `act_with` takes what to run as a value (is it allowed by this read, its argv, how its answer is read)
  instead of a `CohorteAction`, so that `cohorte_act` and `cohorte_answer` share `Acting`, `run`, `LIMITS`, the refusal
  reading and the sentences. **No second runner.** Its tests stay as they are, apart from the call.
- `answer.rs` (new): `CohorteAnswer`, FR-1, the word checks, FR-2's `askedAt`, FR-3, the extra row of FR-6.
- `lead_ask.rs` (new): FR-10, pure over the `cohorte` answer.
- `command.rs`: FR-5, one function that turns the resolved program into the one to start; pure over (program, node, exists).
- `detail.rs` (839 lines): only the three new fields of the ask, filled from the two new files.
- `commands.rs`, `main.rs`: `cohorte_answer`, async over `ipc::blocking`.
- Tests: each row of FR-1 (the captures `status-cp1`, `status-cp2-answer-at-terminal`, `status-framing` with no driver;
  for `cause`: `security`, `out-of-reach`, `not-converging`, an unknown word, none, not a string), of FR-3, native and
  WSL, and of FR-6; `cohorte_act` still never has a note; an `askedAt` that differs, an answer the fresh read does not
  offer (*Continue* once the cause is `security` included), blank, too long or ill-formed words, a busy ticket: no
  command runs; no error repeats the words; serde.
- Tests of FR-10: questions over message, message over nothing; answered entries and other stages left out; several
  entries; no options, no header; bad shapes skipped; each limit, with `cut` set, and unset just under it; control and
  bidi characters; `lead` absent for every other kind of ask.
- **Words test, on every system.** A `cli.js` stand-in, started by the real node, writes its argv as JSON. Words with
  `"`, `'`, `%PATH%`, `!x!`, `&`, `|`, `<`, `>`, `^`, `` ` ``, `$(x)`, a final `\`, a leading `--detach`, accents, an emoji, a tab, line
  breaks, leading and trailing spaces come back identical, in one argument. On Windows it goes through an install laid out as
  npm does, whose `cohorte.cmd` records that it ran: it must not have. A missing node fails the test, never skips it.

### frontend

- `src/lib/api.ts`: `cohorteAnswer`. `src/lib/cohorteStore.ts`: drafts, answers in flight, sent answers and their
  failures, per ticket; FR-7, FR-8. If it nears 400 lines, this part goes to `src/lib/cohorte-answers.ts`.
- `src/features/cohorte/`: `CohorteAnswer.tsx` (field, buttons, messages), `CohorteLeadAsk.tsx` (what the lead asks),
  `cohorte-answer.ts` (pure: which buttons and words, `wordsProblem`, `chordAnswer`), `cohorte-answer.css`.
  `CohorteAskBlock` draws them last, and its *Read-only* comment goes. `noReasonText` keeps its sentence on the lead's
  message only when `lead` is absent. Actions and answers disable each other while one runs.
- `src/demo/`: the four answers, a refusal, a lead that waits with questions, one with a message, one with neither.
- Tests: §8's table; `wordsProblem`; `chordAnswer` for every set of answers; blank sends nothing by click or chord; the
  words reach `invoke` untouched; a second click sends nothing; the draft after a refusal, a failure, a change of
  ticket, an accepted answer that moved the ticket and one that did not (fake timers); nothing is sent by mounting,
  choosing, reading or a snapshot (C5).

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI.** Windows is proven by the pull request's checks.

## 8. Design brief

Standalone brief: `specs/design/approve-a-plan-reply-to-the-lead-and-answer-chec.md`. This section holds every text.

Frames 85 / L85 (checkpoint 1) and 90 / L90 (checkpoint 2) win on layout: under the ask's reason or plan, a field on
the input surface, then right-aligned 26px buttons, the last one `attention` with its ⌘⏎ hint. **No frame draws the
lead that waits**: it is the same block with one button.

| Case | Placeholder | Buttons | Also |
|---|---|---|---|
| checkpoint 1 | *Your words — required to approve, or to reply to the lead* | **Reply to the lead** (secondary) · **Approve** ⌘⏎ (attention) | above the plan: *The lead wrote the plan. Approve it, or reply to the lead to change it. Your words are recorded as your decision.* Under the field, mono, quiet: *Relayed as your words: cohorte checkpoint `<ticket>` approve --detach --note "…"* |
| checkpoint 2 | *Your words — required to continue or to correct* | **Correct** (secondary) · **Continue** ⌘⏎ (attention) | |
| checkpoint 2, no `continue` | *Your words — required to correct* | **Correct** (attention, no hint) | |
| the lead waits | *Your reply to the lead* | **Reply** ⌘⏎ (attention) | what the lead asks, above the field |
| `terminalOnly` | none | none | *Cohorte takes this answer only in a terminal.* |

- **What the lead asks.** Questions: label *The lead asks · N*, then each one in full, in order: its header as a quiet
  label, the question, *Several answers are possible* when `multiSelect`, then its options as a plain list, label then
  description in secondary text. Nothing in the list looks or behaves like a control. Message: label *The lead's last
  message*, then the text, line breaks kept. Neither: today's *The lead's message is not available here*. When `cut`, a
  quiet line under it: *Shortened. The rest is in Cohorte.* No inner scroll: the panel scrolls.
- **Buttons** are disabled while the field is blank. Too long: *Too long by N characters.* A character that cannot be
  sent: *The text holds a hidden control character. Remove it to send.* The field is never cut (no `maxLength`).
- **Busy**: the clicked button shows the shared delayed loader, the field is read-only, the others are disabled.
- **Sent**, `role="status"`, quiet: *Sent. Waiting for Cohorte to report it.*
- **Failures**, under the buttons, `role="alert"`, danger text, no fill. Refused: *Cohorte refused:* then its words.
  From the act spec, unchanged: moved on, already acting, did not start, not confirmed, read failed. New: *Another process
  is driving this ticket. Your answer was not sent.* · *This installation of Cohorte cannot receive your words
  unchanged. Nothing was sent. Answer in a terminal.* · *Cohorte took your answer, but the ticket still waits here.*
  *Ended at once* keeps the act spec's sentence.
- The field has a visible focus ring and an accessible name; it grows from 64px to 240px, then scrolls. Choosing a
  ticket never moves the focus into it. Both themes; at 720px the buttons wrap and nothing is cut.

## 9. Acceptance criteria / DoD

- [ ] C1 — *Approve* on a waiting plan is recorded by Cohorte with my words, and the ticket moves on in the view · runtime
- [x] C1 — A plan that changed after it was shown is not approved
- [ ] C2 — The words test passes on macOS, Linux and Windows: quotes, percent, ampersand, caret and line breaks included
- [ ] C2 — A reply typed when the lead waits reaches it word for word · runtime
- [x] C2 — When the lead waits, its unanswered questions show in full with their options, else its message, else the
  sentence that it is not available; nothing in them can be clicked, and the field stays empty
- [x] C2 — What is cut to fit a limit is said to be
- [ ] C3 — *Continue* and *Correct* at checkpoint 2 are recorded by Cohorte, and the ticket follows · runtime
- [x] C3 — Every row of FR-1 offers exactly its answers: no *Continue* after a security or out-of-reach stop; a
  terminal-only checkpoint offers none and says so
- [x] C4 — On a refusal, Cohorte's words show, the text is still in the field and the ticket is not shown as moved
- [x] C4 — An accepted answer after which the ticket still waits gives the text back and says so
- [x] C5 — Nothing is sent without a click or a chord; an empty field sends nothing either way
- [x] Only the commands of FR-3 can be run, by the one runner of `act.rs`; `cohorte_act` still passes no note
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] Frames 85, L85, 90 and L90 match, apart from what §2 and §8 change; 720px wide, both themes · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided 2026-12-26 by Enzo's Claude session, under Enzo's delegation, not typed by Enzo**

- Words are required for every answer; Francois never writes any in the person's name.
- When the lead waits: its unanswered questions, else `rest.message`, else the sentence. Never the log. Read-only.
- *Continue* is not offered when Cohorte gives `security` or `out-of-reach` as the cause.
- ⌘⏎ is as in the frames; the words go in one argument, proven on Windows; the runner of #335 is reused.
- The lead that waits uses the block of the frames with one *Reply* button; checkpoint 1 keeps showing the plan.

**Checked by that session in the code of Cohorte 1.10.0:** `--note=<text>` is accepted and its value kept whole, line
breaks and `=` included; `checkpoint <ticket> correct` is the reply at checkpoint 1; `checkpoint.cause`;
`feature.questions`; `drive` is null once the run has ended; a stopped lead's run clears `feature.waiting`, leaves
`rest.waiting` at `lead` and its questions in `feature.questions`, so it stays a `lead` ask; `lead` and `checkpoint` with
`--detach` answer `cohorte.detached/1` through the same function as *take*. Not re-checked here.

**Open for Enzo** (blocks nothing, one function to change)

- ⌘⏎ approves at checkpoint 1 and continues at checkpoint 2. Someone who types a correction and presses it by habit
  approves the plan and starts the build. The alternative is ⌘⏎ only where there is one button.

**Assumptions**

- No capture holds `checkpoint.cause`, a lead's `feature.questions` or `rest.message`: their fixtures are written by hand
  from the shapes given above, and named `synthetic`.
- `classify` is not changed by this ticket: a question of a lead still running stays a `question` ask, with no answer here.
- Any answer of another shape than FR-6's shows as *not confirmed*, and the ticket still shows what Cohorte reports.
- Cohorte may add its own framing when it records the words; Francois answers for what Cohorte receives.
- `wsl.exe` hands its arguments over unchanged. No check runs WSL: it stays a person's check before a release.
- A Windows install of Cohorte by another manager than npm may have no entry beside its shim: it reads and acts as
  today, and answers say to use a terminal.
- The build's agents may not run a moving `cohorte` verb: the answers are proven on stand-ins, and against the real
  Cohorte by the · runtime lines of C1, C2 and C3.

**Likely conflict.** FRAN-138 (`type-my-own-decisions-in-a-terminal-inside-the-v`) is still open and changes the same
contract file, store, `detail.rs`, `CohorteAskBlock` and block footer. Whichever merges second adapts: its buttons go left, these right.

## Rollback

- **Revert:** revert the merge commit and ship a new version. Answers already sent stay recorded in Cohorte.
- **Data:** none.
- **Migration down:** none.

## Remediation

### Decisions — build

- 2026-12-26 — 1 finding ("Keep, disable ⌘⏎"), all fixed

### Review 1 — 2026-12-26

- 2026-12-26 — 5 findings, all fixed

### Review 2 — 2026-12-26 (deferred findings taken back before shipping)

- 2026-12-26 — 2 findings, all fixed
