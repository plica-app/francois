---
feature_id: answer-a-question-or-a-permission-request-with-a
title: Answer a question or a permission request with a button
status: shipped
branch: feat/answer-a-question-or-a-permission-request-with-a
created: 2026-12-30
migrations: false
reviewed_base: b21e0be867bc03fa1d3b8b3ca6764a21de242c71
reviewed_digest: 480ce54445284869
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48874
---

# Answer a question or a permission request with a button

Ticket: FRAN-194 (epic FRAN-191). Amends the page of `read-a-ticket-in-tabs-its-steps-on-one-line-and` ("the tabs spec")
and reuses the runner and the rules of `approve-a-plan-reply-to-the-lead-and-answer-chec` ("the answer spec") and
`type-my-own-decisions-in-a-terminal-inside-the-v` ("the decision spec").

## 1. Goal & user story

A developer reads a stage's question in Francois, then opens a terminal to type the number of a choice. From a new
*Question* tab they now click a choice, or write their own words, and send. The question is answered where it is read.

## 2. Scope

**In**

- A *Question* tab on the ticket page when a stage asks a question or an agent asks for a permission.
- Choices with their meaning and the recommended one, one or several per question, own words, several questions at once.
- One *Answer* button that sends everything together, only if the question still waits.
- A permission request: what the agent asks to run, in the words Cohorte publishes, and the button that opens the terminal.

**Out (non-goals)**

- *Allow* and *Refuse* on a permission. Cohorte 1.16 takes that answer only in the terminal that runs the stage.
- Questions Cohorte keeps for a terminal (security, cost, what cannot be undone, ship): shown, answered in the terminal.
- The lead's questions: they stay in the Plan tab, answered in one's own words.
- A question left by a stage that stopped: it is still answered in words at checkpoint 2.
- The tabs Activity and Changes, *Sync* and the day's spend, which the frame also draws.
- Answering from the list, the sessions list, a notification or the palette.

**Effect on the product**

- added: Answer the question a Cohorte step asks from its page, by choosing an answer or in your own words, without a terminal.
- added: See, for each choice, what it means and which one is recommended.
- added: Answer several questions of a Cohorte step together, and see how many are left.
- added: Read that a question was answered elsewhere before yours was sent; your words stay on screen.
- changed: The questions Cohorte keeps for a person at a terminal, and an agent's permission requests, are read in the Question tab and still answered in the terminal.
- changed (rule): Francois never confirms a Cohorte decision by itself: nothing is sent until the user types it, or clicks the answer to a question.

## 4. Data model

Nothing is stored. Drafts live in memory. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended. No new error code, no change to an existing shape.

```ts
export interface CohorteTicketAsk {
  // …existing fields, unchanged
  /** What a stage asks, in full. Only for kind 'question'. Absent when Cohorte did not give it: `questions` is then shown. */
  request?: CohorteStageRequest;
}

/** One request of a stage. Every text is sanitized plain text. */
export interface CohorteStageRequest {
  id: string; // Cohorte's, opaque, ≤ 200
  stage?: string; // Cohorte's word (build, review, fix…), ≤ 40
  at?: number; // epoch ms, when Cohorte says it
  questions: CohorteStageQuestion[]; // 1 to 20, in Cohorte's order
  /** It can be answered with francois:cohorte:answerQuestion. False: only in the terminal. Decided by the core. */
  answerable: boolean;
  /** Something was left out or shortened to fit these limits; `answerable` is then false. */
  cut?: true;
}

export interface CohorteStageQuestion {
  question: string; // ≤ 4000, line breaks kept
  header?: string; // ≤ 200
  multiSelect: boolean;
  options: CohorteStageOption[]; // ≤ 20
}

export interface CohorteStageOption {
  label: string; // ≤ 300, without its "(Recommended)" mark
  description?: string; // ≤ 2000, line breaks kept
  recommended?: true; // the label ended with that mark
}

// francois:cohorte:answerQuestion — answers one request, whole. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_answer_question', payload) → Promise<Result<null>>
export interface CohorteAnswerQuestionRequest {
  projectId: ProjectId;
  id: string; // the ticket
  /** `ask.request.id` of the request on screen. No longer waiting in the fresh read: nothing is sent. */
  request: string;
  /** One per question, in the order of `request.questions`. */
  answers: CohorteQuestionAnswer[];
}

export interface CohorteQuestionAnswer {
  /** Indexes in `options`, without repeats. One at most when `multiSelect` is false. */
  chosen: number[];
  /** The user's own words, sent as they are. Absent: none. With `chosen` only when `multiSelect` is true. */
  words?: string;
}

/**
 * ok: Cohorte took the answers; the new state is read from Cohorte, never from this answer. ok:false codes:
 * 'INVALID_INPUT' (no such ticket; an empty answer; an index or a number of answers that does not fit; words blank,
 * holding a hidden control character, or over COHORTE_WORDS_MAX in total) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (message: one sentence of spec §8) · 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'.
 * No message ever repeats the user's words.
 */
export type CohorteAnswerQuestionResponse = Result<null>;
```

Rust mirrors: `request: Option<CohorteStageRequest>` on the ask, the three new structs, `CohorteQuestionAnswer`
(`chosen: Vec<usize>`, `words: Option<String>`).

## 6. Functional requirements & surface tasks

**Reading**

- **FR-1 The second read.** When the read of a ticket gives a `question` ask, and only then, the core also runs
  `ticket show <ticket> --detail --json --project <root>`, under the same limits as the first read. It is used only when
  its schema is `cohorte.ticket-detail/`, major 1. Reading a ticket for the page and answering a question do it; actions,
  decisions and the other answers do not.
- **FR-2 Which request.** From `detail.questions[]`, entries whose `stage` is not `lead` and whose `kept` is not `true`:
  the first whose `answer` is `here`, else the first. None: no `request`.
- **FR-3 `answerable`** is true only when all of these hold: `answer` is exactly `here`; `requestId` passes `valid_id`;
  nothing was cut; no two questions have the same text; the question texts and labels, plus the worst-case escaped
  words (4 × 6,000 UTF-16 units), fit about 30,000 units of command line (Windows). An `answer` word added later reads
  as false.
- **FR-4 The recommended choice.** A label that ends with `(Recommended)`, whatever its case and the spaces around it:
  the mark is removed from what is shown and `recommended` is set. What Cohorte receives is its own label, mark included.
- **FR-5 When the second read fails** (older Cohorte, timeout, another schema), the ask has no `request` and the page
  still loads: the question as today, and the terminal.

**Sending**

- **FR-6 Checked again before sending (C6).** Through `act.rs`'s runner, as an answer does: `find`, the ticket's turn
  (`Acting`), both reads of FR-1 again, then the command only if a request with the same `id` is there and is
  `answerable`. No such request: nothing is sent, *answered elsewhere* (§8). A second read that fails here is
  `COHORTE_READ_FAILED`, never *answered elsewhere*.
- **FR-7 The command.** This one and no other:
  `ticket answer <ticket> --to <request> --answers <json> --json --no-interactive --project <root>`, started by
  `words_command`, so never through `cmd.exe`. No way to start it unchanged: the answer spec's *cannot receive your
  words* sentence.
- **FR-8 What is in it (C2, C3, C4).** One JSON object with one entry per question of the request: the key is the
  question's text as Cohorte published it, before any sanitizing; the value is one text:
  - one choice: its label as Cohorte published it;
  - own words: exactly what the field holds, not trimmed, cut or completed;
  - several choices: their labels in the order shown, joined by `, `, then the own words, if any, after another `, `.

  Texts of questions and labels come from the fresh read of FR-6, never from the frontend, which sends indexes.
- **FR-9 Reading Cohorte's answer.** `cohorte.error/1`: `COHORTE_REFUSED` with its words. `cohorte.ticket-answer/1`
  whose `answered` is the request's id: ok. Anything else: *not confirmed*.

**The page**

- **FR-10 The tab (C1).** *Question*, first in the strip, present when the ask is `question` or `permission`, or when a
  notice of FR-15 is there. It holds that ask, with the count *1*. These asks leave the top of the Ticket tab. The tab
  is selected by the rules of the tabs spec, unchanged.
- **FR-11 All the questions on one page (C1, C4).** In Cohorte's order. Each: its header when there is one, its text,
  *Several answers are possible* when `multiSelect`, its choices (radios or checkboxes), then the field for own words.
  Nothing is chosen beforehand, the recommended choice included.
- **FR-12 What the answer to a question is.**
  - One choice possible: the last one touched, a choice or the words. The other is kept, drawn as unused, and said to be.
    A field emptied by the user gives the answer back to the choice.
  - Several choices possible: the checked ones, plus the words when they are not blank.
  - No choices: the words.
- **FR-13 The *Answer* button.** In the bar, right, `attention`, ⌘⏎. In the Question tab it is disabled until every
  question has an answer that can be sent. From another tab it selects the Question tab and sends nothing. With several
  questions, *2 of 3 left* is next to it, then *All 3 answered* (C4). ⌘⏎ or Ctrl+⏎ works with the focus inside the
  tab's content, under the same conditions; a composing key never sends, ⏎ alone never does.
- **FR-14 After a click.** Same as an answer: nothing on screen moves before Cohorte reports it. Busy, then *Sent…*
  read-only, until a read no longer shows this request. Still there in a read started 10 s or more later: editable
  again, with *still waits*. Refused or failed: editable, with the reason in the bar.
- **FR-15 A question that is gone (C6).** The user had chosen or typed something and a read no longer shows the request,
  or the send was refused by FR-6: a notice says so at the top of the Question tab, with what they typed, to select and
  copy. *Dismiss*, or choosing another ticket, removes it. It stays above a new request. Nothing chosen or typed: no
  notice. An answer that was sent and taken gives none either.
- **FR-16 Answered only in the terminal.** `answerable` false or no `request`: the questions and their choices as plain
  text, nothing clickable, the *only in a terminal* sentence, and *Open the terminal* as the main button, as today.
- **FR-17 The terminal stays.** With an answerable request, *Open the terminal* is a quiet button on the left.
- **FR-18 A permission (C5).** What the agent asks to run, in the code face, as Cohorte publishes it, and *Open the
  terminal*. No *Allow*, no *Refuse*, and a line that says where it is answered.
- **FR-19 Another ask.** `askId` includes the request's id, so that a second question of the same stage is a new ask.
  A draft belongs to one ticket and one request, and is kept when another ticket or screen is chosen.
- **FR-20 The step's words**, as in the frame: *asks a question* and *asks for a permission* replace *question* and *permission*.

**Security**

- **SEC-1** One click or chord sends one answer. Francois chooses nothing, repeats nothing and sends nothing by itself.
- **SEC-2** What Cohorte keeps for a terminal cannot be sent from here: the core decides `answerable`, twice.
- **SEC-3** Argv only, ids through `valid_id`, no shell. An inherited `COHORTE_RUN_ID` is kept, so Cohorte still refuses an agent.
- **SEC-4** Questions and choices come from an agent: plain text, never Markdown, HTML or a link.
- **SEC-5** The words are never logged, stored or put in an error.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- `question.rs` (new, pure over the `--detail` answer): FR-2 to FR-4, the limits, and the raw texts of the request beside
  the ones to show, never serialized. It reuses the readers of `lead_ask.rs`. A choice skipped for its shape is skipped
  in both, so that an index means the same thing.
- `answer_question.rs` (new): the checks of §5, FR-6 to FR-9, as a `Request` of `act.rs`. **No second runner.** `Request`
  gains the sentence for "not allowed any more", *moved on* by default. `words_problem` is reused.
- `read.rs`: the second read (FR-1). `detail.rs`: only the new field. `commands.rs`, `main.rs`: `cohorte_answer_question`,
  async over `ipc::blocking`.
- Fixtures: `fixtures/v1.16.0/ticket-detail-question.synthetic.json` and `ticket-answer.synthetic.json`.
- Tests, reading: every `answer` word, an unknown one and none; `lead` and `kept` entries left out; `here` preferred over an
  earlier `terminal`; the mark in several cases and spacings, and in the middle of a label; each limit; two questions with the
  same text; a bad request id; a second read that fails, hangs or has another schema still gives a page; no second
  read without a question; serde.
- Tests, sending: the argv and the JSON for one choice, several, words, choices with words, several questions; raw texts
  with a control character and a mark; words with quotes, `%PATH%`, `&`, line breaks, leading and trailing spaces and an
  emoji, identical once the JSON is read back, through the npm install stand-in on every system; a request gone,
  replaced or no longer `here`: nothing runs; each invalid input: nothing is read or run; a busy ticket; each row of FR-9;
  no error repeats the words.

### frontend

- `src/lib/api.ts`: `cohorteAnswerQuestion`. `src/lib/cohorte-tabs.ts`: the `question` tab. `src/lib/cohorte-answers.ts`: `askId`.
- `src/lib/cohorte-requests.ts` (new): the drafts by ticket and request, FR-12, FR-14, FR-15, the number left, the payload.
  `cohorteStore.ts` (582 lines) holds the state and calls it when a read lands; no other rule in it.
- `src/features/cohorte/`: `CohorteQuestionTab.tsx` (questions, or their read-only form, permission, notice, side column),
  `CohorteStageQuestion.tsx` (one question), `cohorte-question.css`, the *Answer* button and its count in `CohorteBar`.
  `barDecisions` treats an answerable request as an answer. `CohorteAskBlock` stops drawing questions and permissions,
  and its comment on *Allow* and *Deny* is corrected.
- The choice rows of `CohorteTalkQuestion` are not changed. What both need moves to a shared piece only if it stays simpler.
- `src/demo/`: one question; three with one of several choices; one for a terminal only; a permission; one answered elsewhere.
- Tests: FR-10 with every kind of ask; FR-12 in each order of clicks and typing; the number left; the payload for each
  form, words untouched; the button and the chord in each state, from each tab; a second click sends nothing; FR-14 with
  fake timers; FR-15 for a request that goes while typing, while busy, and after a send; a draft kept across tickets;
  nothing sent by mounting, choosing, reading or a snapshot. Render tests: nothing is checked at first, one accessible
  group per question, the read-only form has no input, no HTML or link from a question.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI.**

## 8. Design brief

Frame L110 (`536:48874`, light) wins on layout; the dark theme comes from the tokens. Standalone brief:
`specs/design/answer-a-question-or-a-permission-request-with-a.md`. This section holds every text.

- **A question**: its text in 14px medium, 20px above the choices. **A choice**: a full-width row, 1px `--line-subtle`, 8px
  gaps, radio or checkbox left, label then description in secondary text, *recommended* in success text. Chosen:
  `--tint-attention` with a `--state-attention` line. **Own words**: label *Or in your own words*, field 56px that grows to
  240px, placeholder *Your answer, sent as you type it*. With no choices: *Your own words*. Several questions: 32px apart,
  separated by a `--line-subtle` rule, each with *1 of 3*.
- **Beside**, 280px: *Asked by*, the stage's name and how long ago when it is published; *Meanwhile*: *The stage waits for you. When you
  ship, Cohorte asks you to confirm this answer.*
- **Unused** (FR-12): dimmed, *Not used: your words are the answer.* or *Not used: the choice above is the answer.*
- **Words that cannot be sent**: the sentences of the answer spec, under the field.
- **Departures from the frame**: no explanation under the question, because Cohorte publishes none; the stage without its
  surface, for the same reason; no Activity or Changes tab; *Open the terminal* on the left.

| Case | Text |
|---|---|
| Sent, `role="status"` | *Sent. Waiting for Cohorte to report it.* |
| Gone (FR-6, FR-15) | *This question was answered elsewhere, or its stage has ended. Nothing was sent.* |
| Still waits | *Cohorte took your answer, but the question still waits here.* |
| Gone, changed after *Still waits* (FR-15) | *This question no longer waits. What you changed after sending was not sent.* |
| Refused | *Cohorte refused:* then its words |
| Only in a terminal | *Cohorte takes this answer only in a terminal.* |
| Shortened | *Shortened. The rest is in Cohorte.* |
| Permission | *An agent asks for a permission*, then under what it asks to run: *Cohorte takes this answer only in the terminal that runs the stage.* |
| Busy, not started, not confirmed, read failed | the act spec's sentences |

- **States**: question · several · read-only · permission · busy · sent · refused · gone · terminal open.
- **Keyboard**: Tab goes from question to question, arrows move inside radios, Space checks. The focus ring always shows.
  Opening the ticket never moves the focus into a field.
- **Narrow**, measured on the panel: the side column goes under the questions, the bar wraps, nothing overflows at 360px.
  Both themes; colour only for state.

## 9. Acceptance criteria / DoD

- [x] C1 — A stage asks with choices: the ticket opens on a *Question* tab with the question, its choices, what each means
  and the recommended one, none of them chosen
- [x] C2 — A choice then *Answer*: `cohorte ticket answer` receives that choice's own label for that question
- [ ] C2 — With the real Cohorte, the stage goes on after the answer · runtime
- [x] C3 — Own words reach Cohorte's command unchanged: quotes, percent, ampersand, line breaks and outer spaces included
- [ ] C3 — The same test passes on Windows and Linux · pr-checks
- [x] C4 — Several questions, or several choices: the number left is shown, *Answer* waits for the last one, and one
  command carries all of them
- [x] C5 (reworded with the developer) — A permission request shows what the agent asks to run, as Cohorte publishes it, says that it
  is answered in the terminal, and opens it; nothing offers to allow or refuse it
- [x] C6 — A question answered elsewhere: nothing is sent, the page says so, and the words typed are still there
- [x] A question Cohorte keeps for a terminal has nothing to click but the terminal, and the core refuses it too
- [x] With an older Cohorte, or when the second read fails, the page shows the question and the terminal as today
- [x] Nothing is sent without a click or a chord, and never from another tab
- [x] Approving, replying, correcting, continuing and the product owner's questions work as before
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] Frame L110 matches, apart from the departures of §8, in both themes and at 720px wide · runtime
- [ ] With the keyboard alone, every question can be answered and sent · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-30**

- A permission is shown here and answered in the terminal. C5 is reworded; the buttons wait for a Cohorte that takes them.
- Several questions are all on one page, with the number left next to *Answer*.
- Each answer is one text, kept as is, several labels joined by `, `. Francois answers for what Cohorte receives, not for
  what Cohorte does with it afterwards.

**Checked on Cohorte 1.16.0**, from its help, a real `ticket show --detail` answer and a text search of its installed files:
the `ticket answer` command, the schema `cohorte.ticket-detail/1`, `detail.questions`, the words `here`, `terminal`, `run`
and `lead`, the `answered` and `state` of its result, the `(Recommended)` mark, and that such an answer counts as relayed.

**Not checked**

- Real 1.16.0 answers are in `fixtures/v1.16.0/ticket-detail-question.json` and `ticket-answer.json`. An entry carries no
  `at`: the time is `feature.waiting.at`, when `feature.waiting.requestId` is the entry's; otherwise no time is shown.
- Whether Cohorte trims an answer, or reads words that are only a number as the number of a choice.

**Assumptions**

- The second read also makes Cohorte look at git and the pull request, so it can be slow. It runs only while a question waits.
- Two requests waiting on one ticket are shown one after the other.

## Rollback

- **Revert:** revert the merge commit and ship a new version. Answers already sent stay recorded in Cohorte.
- **Data:** none.
- **Migration down:** none.

## Remediation

- 2026-12-30 — 3 findings (real Cohorte 1.16.0 answers: the question's time, tests on the real files, synthetic files), all fixed

### Round 2 — review of 2026-12-30

- 2026-12-30 — 7 findings (buttons while an answer is sending, bar and message tests, unused words, the *still waits* notice, command-line budget, shared `more_args`, contract comment), all fixed

### Round 3 — second review of 2026-12-30

- 2026-12-30 — 1 finding (an old refusal shown beside *Sent* after an accepted retry), all fixed

### Round 4 — third review of 2026-12-30

- 2026-12-30 — 4 findings (words changed after *still waits* kept in a notice, the answering read finds the sent request, questions stay drawn during a send, missing stylesheet import), all fixed
