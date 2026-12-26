---
feature_id: write-a-new-ticket-with-the-product-owner-from-t
title: Write a new ticket with the product owner from the view
status: shipped
branch: feat/write-a-new-ticket-with-the-product-owner-from-t
created: 2026-12-26
migrations: false
reviewed_base: 28f2539c6b60868c7e62344af7ec293cf1afd09d
reviewed_digest: 3c6c407cfaa3798b
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=515-47818
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-54898
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=511-67815
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=511-68193
---

# Write a new ticket with the product owner from the view

Epic FRAN-132. Builds on `specs/approve-a-plan-reply-to-the-lead-and-answer-chec.md` ("the answer spec") and
`specs/take-pause-or-stop-a-ticket-from-the-view.md` ("the act spec"), both merged.

**Needs Cohorte 1.12.0**, not published when this was written. Built on fixtures written from its frozen contract
(`specs/reports/cohorte-1.12-talks.md`, local, copied in §4). **The merge waits for 1.12.0.**

## 1. Goal & user story

When an idea or a bug comes up, the developer describes it to Cohorte's product owner without leaving Francois, answers
its questions there, and finds the written ticket in Needs you, to validate in the terminal as any other.

## 2. Scope

**In**

- *New ticket* in the Cohorte view: the project, the need in the user's words, one send.
- Every conversation Cohorte publishes, whoever started it: its row, its questions, its last message, a reply, a drop.
- A conversation that waits for the user counts wherever a waiting ticket does: view, app bar, sessions list,
  notifications.

**Out (non-goals)**

- Validating the ticket (exists: typed in the terminal). Creating a ticket without the product owner.
- Asking for a change to a ticket already written. The earlier turns of a conversation: Cohorte publishes only the last.
- *The draft so far*, *Acceptance criteria*, *Tracker*, *Runs in* and the costs of frame 94: not published.
- Any copy kept by Francois. Attaching files to the need. A row for an epic (FRAN-140).

**Effect on the product**

- added: Describe an idea or a bug to Cohorte's product owner from the Cohorte view, in your own words, for the project you choose.
- added: Answer the product owner's questions one at a time, by choosing an answer or in your own words, or reply freely.
- added: See the conversations with the product owner that wait for you next to the tickets that do, with a notification.
- added: Drop a conversation with the product owner, after a confirmation.
- changed: In the Cohorte view, the N key starts a new ticket instead of a new task.

## 4. Data model

Nothing is stored; what is being typed lives in memory. No migration. What Cohorte 1.12 publishes, in `talks[]` of
`cohorte.ticket-list/1` and of the `hello` line of `cohorte.watch-event/1` (there, each with its `project`):

```
{ runId, need, at, state: writing|asks|waits|filed|failed|lost, since,
  questions: [{ requestId, at, questions: [{ question, header?, multiSelect?, options?: [{ label, description? }] }] }],
  message: string|null, error: string|null, tickets: [ids], costUsd }
```

`writing`: a turn runs. `asks`: it has questions. `waits`: the turn ended with neither question nor ticket. `filed`: its
tickets are in `tickets[]` of the same document. `lost`: the process died; a reply starts the next turn. Before 1.12,
`talks` is absent. A `talk` line of `watch` is one more later line: the stream already re-reads on any of them.

## 5. CONTRACT

`contract/cohorte-tickets.ts` and `contract/notifications.ts` are extended. No existing field changes, no new error code.

```ts
// contract/cohorte-tickets.ts
/** Cohorte's word. `unknown`: a word this build does not know. */
export type CohorteTalkState = 'writing' | 'asks' | 'waits' | 'filed' | 'failed' | 'lost' | 'unknown';

/** A conversation with the product owner. Texts are sanitized plain text, line breaks kept. */
export interface CohorteTalk {
  runId: string;
  projectId: ProjectId;
  title: string; // the first line of `need` that is not blank, one line, ≤ 200; else runId
  need: string; // the user's first words, ≤ 6000
  state: CohorteTalkState;
  /** Where its row goes. Absent: it has no row. Decided by the core. */
  lane?: CohorteLane;
  at?: number; // epoch ms, when it was opened
  since?: number; // epoch ms, when `state` began
  questions: CohorteLeadQuestion[]; // every question asked, in order, ≤ 20; [] unless state is 'asks'
  message?: string; // the product owner's last words, ≤ 8000
  error?: string; // why the turn failed, ≤ 1000
  tickets: string[]; // ids of the tickets it wrote
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

export interface CohorteProjectState {
  // …existing fields, unchanged
  /** Only with read 'ready'. False: this Cohorte is older than 1.12 and publishes no conversation. */
  talks?: boolean;
}

export interface CohorteSnapshot {
  // …existing fields, unchanged
  /** In Cohorte's order, newest first. Of the `filed` ones, the 20 newest per project, without questions or message. */
  talks: CohorteTalk[];
}

// francois:cohorte:startTalk — sends a need to the product owner. invoke('cohorte_start_talk', payload), ≤ 60 s
export interface CohorteStartTalkRequest {
  projectId: ProjectId;
  need: string; // sent as it is; the limits of COHORTE_WORDS_MAX
}
/** runId: the new conversation, absent when Cohorte does not name it. */
export type CohorteStartTalkResponse = Result<{ runId?: string }>;

// francois:cohorte:replyTalk — one reply. invoke('cohorte_reply_talk', payload), ≤ 60 s
export interface CohorteReplyTalkRequest {
  projectId: ProjectId;
  runId: string;
  words: string; // sent as they are
  /** `since` of the conversation on screen, absent when it has none. Another value in the fresh read: nothing is sent. */
  askedAt?: number;
}
export type CohorteReplyTalkResponse = Result<null>;

// francois:cohorte:dropTalk — drops it. invoke('cohorte_drop_talk', payload), ≤ 60 s
export interface CohorteDropTalkRequest {
  projectId: ProjectId;
  runId: string;
}
export type CohorteDropTalkResponse = Result<null>;

/* ok: Cohorte took it; what is shown is read from Cohorte, never from this answer. ok:false codes, for the three:
 * 'INVALID_INPUT' (no such project or conversation; words blank, too long, or holding a hidden control character) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) · 'COHORTE_ACTION_FAILED' (message: one sentence of spec §8) ·
 * 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'. No message ever repeats the user's words. */

// contract/notifications.ts — one more member of NotifyTrigger, class 'attention'
  | { class: 'attention'; kind: 'talk'; projectId: ProjectId; runId: string; title: string;
      state: Extract<CohorteTalkState, 'asks' | 'waits' | 'failed' | 'lost'> }
export function talkReason(state): string; // §8; notificationBody uses it, the title cut like a ticket's
```

## 6. Functional requirements & surface tasks

- **FR-1 Reading.** `talks[]` is read loosely, like the tickets: a bad entry is skipped, a missing optional field is
  absent, never guessed. Questions, options and messages go through the code of `lead_ask.rs`, with its limits. A
  `runId` that `valid_id` refuses drops the entry. A project's `talks` is true when the document has the array, even empty.
- **FR-2 Lanes**, decided in the core:

  | State | Lane |
  |---|---|
  | `asks`, `waits`, `failed`, `lost` | `needsYou` |
  | `writing` | `running` |
  | `filed`, one of its tickets is in the same document | none: the tickets stand for it |
  | `filed` otherwise, or `unknown` | `unknown` |

- **FR-3 One rule for "waits for me".** `src/lib/cohorte-rows.ts` gives the rows in scope and the waiting ones, tickets and
  conversations alike. The view, both counts, the sessions list and its cursor, filter and tiers read it, and nothing
  else counts. In a lane, conversations come before tickets. An `unavailable` project shows none.
- **FR-4 Notifications.** Same rules as a ticket (silent first read, silent change of `source`, same class, same mute). A
  conversation notifies when it enters a waiting state, changes from one to another, or keeps it with a later `since`.
- **FR-5 New ticket (C1, C2).** The button, `N` and the palette's *Cohorte: New ticket* open the form in the ticket's place.
  - One project selected: it is the project, shown as text. None selected: a list of the projects that use Cohorte, none
    preselected even when there is only one; the field and the button are disabled until one is chosen.
  - A project cannot be chosen, and says why (§8), when it is loading or cannot be read, when its `talks` is false, or
    when its tickets are kept by another account (a ticket would be written where nobody looks). When the selected
    project is in that case, the form opens with the reason and no field. The core refuses the same cases.
  - No project in view uses Cohorte: no button, and `N` does nothing.
- **FR-6 After the send.** The words stay, read-only, until a snapshot holds the returned `runId`; the draft is then
  dropped and that conversation chosen, unless the user has gone elsewhere. No `runId`, or not reported 10 s after the
  answer: the words are editable again, with the *look in the list* sentence. Refused or failed: editable, with the reason.
- **FR-7 Answering questions (C3).** One question at a time, *n of N*. Options are radios, or checkboxes when `multiSelect`,
  then *Your own words…*, which opens a field; a question with no option is only that field. **Choosing sends
  nothing.** *Answer* is disabled while the question has no answer; it goes to the next question, and on the last one
  sends them all as **one** reply. *Previous question* goes back with everything kept.
- **FR-8 The reply's text**, one pure function: for each question, in order, the question, a line break, then each chosen
  label on its own line, then the typed words untouched; a blank line between questions. Nothing else is added.
- **FR-9 Reply freely.** Replaces the questions by one free field, sent as it is; *Back to the questions* returns, nothing
  lost. `waits`, `failed` and `lost` have only that field, under the message or the error.
- **FR-10 Drafts.** One per conversation and one for the new ticket, in the store, kept across a change of row or screen.
  Refused or failed: kept, with the reason. Accepted: read-only until the conversation's state or `since` changes, then
  dropped; still the same 10 s later, editable again with the *still waits* sentence. New questions while the user was
  answering: the choices are dropped, the free text is kept.
- **FR-11 The commands**, these and no other, each on one click:

  | Request | argv, then `--project <root>` |
  |---|---|
  | start | `ticket ask --need=<words> --detach --json --no-interactive` |
  | reply | `ticket ask --to <runId> --note=<words> --detach --json --no-interactive` |
  | drop | `ticket ask --drop <runId> --json --no-interactive` |

  Before a reply or a drop, one fresh read, `ticket list --json --project <root>`. A reply goes only if that read has the
  conversation in `asks`, `waits`, `failed` or `lost` with the same `since`; a drop only if it is there and not `filed`.
  Start checks the last known state. One send at a time per conversation, and one start per project.
- **FR-12 Reading the answer.** `cohorte.error/1`: refused, with its words. Start and reply: `cohorte.detached/1` with
  `detached` an object is accepted, `talk` is the `runId` (ignored if `valid_id` refuses it). Drop: `cohorte.talk/1` with
  `talk.dropped` true. Anything else, or 60 s: *not confirmed*.
- **FR-13 Filed (C4).** The conversation leaves the list as its tickets come in, *To validate*, with the terminal that
  exists. If it was the one on screen, the first of its tickets that has a row is chosen in its place.
- **FR-14 Keyboard.** `N` or `n` without a modifier, in the Cohorte view, opens the form, by the existing guard: never while
  typing, in a terminal or under a modal. There it replaces *New task*, which keeps the key everywhere else. ⌘⏎ or
  Ctrl+⏎ in a field sends **only where there is one answer button**: the form, *Reply freely*, `waits`, `failed`, `lost`.
  With *Reply freely* and *Answer* side by side it does nothing.

**Security**

- **SEC-1** Every send is one click or one chord. No default text, no retry, nothing at start-up or on a notification. Each
  start and each reply is one paid turn of an agent on the project's Claude account.
- **SEC-2** Words go in one argument bound to its flag, through `words_command`: never through `cmd.exe`, or refused.
  No shell; ids through `valid_id`. The project's own folder and account; an inherited `COHORTE_RUN_ID` is kept.
- **SEC-3** The words are never logged, stored or put in an error by Francois. They show in the machine's process list,
  and Cohorte writes them in its own log.
- **SEC-4** The product owner's texts are drawn as plain text: no markup, no link.
- **SEC-5** FR-8 is an exception to "only the words the user typed" (2026-12-26), for these conversations only: nothing in
  them decides anything, the ticket still waits for a validation typed in the terminal.

### core

- `document.rs`: `talks`, as `Option`, so that absent and empty differ.
- `talk.rs` (new): `CohorteTalk`, FR-1, FR-2, and finding a conversation in the last known state. `lead_ask.rs` lends its
  question and prose readers. `mod.rs` is at 913 lines: only the two new fields go there; move tests out if needed.
- `ask.rs` (new): start, reply, drop (FR-11, FR-12). It reuses `act::run`, `Acting`, `LIMITS`, the refusal reading and
  `answer::words_problem`: **no second runner**. The sentences that name a ticket are passed in. The fresh read reuses
  `read::run`.
- `elsewhere.rs`: a project with a conversation counts as one with tickets.
- `commands.rs`, `main.rs`: the three commands, async over `ipc::blocking`.
- Fixtures `fixtures/v1.12.0/*.synthetic.*`, from §4: every state, several entries of questions, no option, no header.
- Tests: each row of FR-2; `talks` absent, empty, malformed; two projects in one folder; each limit and `cut`; the 20
  `filed`; each argv, native and WSL; each case of FR-12; a `since` that moved, a turn that runs, an old Cohorte, another
  account, bad words, a busy conversation: no command runs; no error repeats the words; the answer spec's *words test* on
  `--need=` and `--note=`, on every system; serde.

### frontend

- `src/lib/api.ts`: the three wrappers. `src/lib/cohorte-rows.ts`: FR-3. `src/lib/cohorte-talks.ts` (new): the drafts and
  FR-6, FR-10, FR-13; the choice stays in `cohorteStore.ts`, where a ticket, a conversation and the form exclude each other.
- `src/features/cohorte/`: `CohorteNewTicket.tsx`, `CohorteTalk.tsx`, `CohorteTalkQuestion.tsx`, `cohorte-talk.ts` (pure:
  words of a row, whether a project can be chosen, steps, FR-8), `cohorte-talk.css`; the header's button; the rows.
- `src/features/sessions/`: a conversation's row, drawn as a ticket's; a click opens it in the Cohorte view.
- `src/features/notifications/`: FR-4. `src/app/`: `N`. `src/features/palette/`: the command.
- `src/demo/`: one conversation per state, a start that ends in questions then in a ticket, a refusal, one old project.
- Tests: §8's words; FR-3 on every reader, counts included; FR-4; FR-5's cases; FR-6 and FR-10 with fake timers; FR-7 with
  single, multiple, own words and no option; FR-8 exactly; FR-13; FR-14 (typing, modal, other view, two buttons); no send
  by mounting, choosing, going to the next question, reading or a snapshot.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

Frames 94 / L94 (the conversation) and 88 / L88 (the header, no project selected) win on layout; this section wins on
words. Standalone brief: `specs/design/write-a-new-ticket-with-the-product-owner-from-t.md`.

- **Header**: *New ticket* with the `N` keycap, at the right, as drawn. No cost.
- **Row**: the title, then `new ticket` in mono and the words below. Figure: how long since `since`.

  | State | View | Sessions list, after *Cohorte ·* | Notification |
  |---|---|---|---|
  | `asks` | *the product owner · N questions* | *the product owner asks N questions* | *the product owner has questions* |
  | `waits` | *the product owner waits for your reply* | same | same |
  | `failed` | *the product owner stopped on an error* | same | same |
  | `lost` | *lost · nobody is driving it* | *lost, nobody is driving it* | same |
  | `writing` | *the product owner is writing* | | |

  Attention, danger for `failed` and `lost`, running for `writing`, as for tickets. One question: *1 question*.
- **The form**: title *New ticket*. *Project*, then the field, *Describe the idea or the bug, in your own words*, then *Send
  to the product owner* ⌘⏎, the one attention button. Under it, quiet: *The product owner may ask questions, then writes the
  ticket. It runs on this project's Claude account.* No project yet: *Choose the project first.*
- **A project that cannot be chosen**: *Needs Cohorte 1.12 or later* · *Its tickets are kept by another account. Use "Read
  them with" first.* · *Its tickets cannot be read* · *Reading Cohorte*.
- **The conversation**, on the spine of frame 94: *You* with the time and the need; *Product owner · 1 of 2* (no count for one
  question) with the block; *Then*: *The product owner writes the ticket. It comes back here for your validation before
  anything is built.* Right column: *Need* and *Project*, nothing else.
- **The block**: the header as a quiet label, the question, *Several answers are possible* when `multiSelect`, the numbered
  options with their description, *Your own words…*. The numbers are not shortcuts. Foot: *Drop this ticket* quiet at the
  left, with *Previous question* from the second one; *Reply freely* (secondary) and *Answer* (attention, **no key hint,
  unlike frame 94**) at the right.
- **`writing`**: *The product owner is writing…* with the live dot and the elapsed time; no field; *Drop this ticket* stays.
  **`waits`**: the message. **`failed`**: the error in danger text. **`lost`**: *The process that ran this conversation is gone.
  A reply starts it again.* These three: one field, *Your reply to the product owner*, and *Reply* ⌘⏎.
- **Drop**, confirmed in place like *Stop now*: *Drop this ticket? The conversation ends and nothing is written.* · *Keep it* ·
  *Drop it* (danger).
- **Sent**, `role="status"`: *Sent. Waiting for Cohorte to report it.* **Failures**, `role="alert"`, danger text under the
  buttons: *Cohorte refused:* and its words · *The conversation has moved on. Nothing was sent.* · *Another message is
  being sent.* · *Cohorte did not start. Nothing was sent.* · *Cohorte did not confirm. Look in the list before sending
  again.* · *Could not read this conversation. Nothing was sent.* · *New tickets need Cohorte 1.12 or later. Nothing was
  sent.* · *Cohorte took it, but has not shown the conversation yet. Look in the list before sending again.* · *Cohorte
  took your reply, but the conversation still waits here.* The answer spec's words for too long, a hidden character and
  an install that cannot receive the text. `cut`: *Shortened. The rest is in Cohorte.*
- Focus: opening the form goes to the project list, or to the field; the next question takes the focus; choosing a row
  does not. Radios and checkboxes work with the arrows and the space bar. Violet is the block, colour only for state. Both
  themes; at 720px the conversation takes the list's place, with *Back to tickets*, and nothing is cut.

## 9. Acceptance criteria / DoD

- [x] C1 — My words reach the product owner of the project I chose, unchanged (words test, on the build's system)
- [ ] C1 — With Cohorte 1.12, a need sent from the view shows as a conversation · runtime
- [x] C2 — With no project selected, nothing can be typed or sent before one is chosen
- [x] C2 — A project on an older Cohorte, kept by another account or unreadable cannot be chosen, says why, and starts nothing
- [x] C3 — Questions show one at a time with their options; choosing sends nothing; the last *Answer* sends one reply holding
  each question and its answer
- [x] C3 — A reply freely typed is sent as it is; a refusal keeps what was typed or chosen
- [x] C3 — A conversation that waits is counted the same by the view, the app bar and the sessions list, and notifies once
- [ ] C3 — With Cohorte 1.12, an answer sent from the view starts the next turn · runtime
- [x] C4 — Once filed, the conversation leaves the list and its ticket is in Needs you, *To validate*, with its terminal
- [x] After a restart of Francois, or when started in a terminal, a conversation shows as Cohorte publishes it; Francois
  writes no file
- [x] A drop takes two clicks; nothing is sent without a click or a chord; ⌘⏎ does nothing beside two answer buttons
- [x] `N` opens the form in the Cohorte view only, never while typing; elsewhere it still opens *New task*
- [x] Only the commands of FR-11 can be run, by the one runner of `act.rs`
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The words test passes on Windows · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [ ] Frames 94 and L94 match, apart from what §2 and §8 change; 720px wide, both themes · runtime
- [ ] **Before the merge**: Cohorte 1.12.0 is published and its real `ticket list` and `watch` answers are read as the
  fixtures are · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided 2026-12-26 by Enzo's Claude session, under Enzo's delegation, not typed by Enzo**

- Francois reads the conversations from Cohorte 1.12 and never keeps a copy. The build uses fixtures; the merge waits.
- Questions as in frame 94, one reply for all; the exception of SEC-5; *Drop this ticket* confirmed in place.
- Waiting conversations count everywhere, by the tickets' rule. What Cohorte does not publish is left out.

- `N` opens the form, never while typing: it comes from the approved mockup (frame 94), not from a sentence of Enzo.
- At CP1: the exception of SEC-5 and the `N` key are recorded in `specs/_decisions.md`; an epic written alone leaves nothing
  in its place until FRAN-140.

**Decided by Enzo**, relayed by that session: a send shortcut exists only where there is one answer button.

**Assumptions**

- `N` in the Cohorte view no longer opens *New task*, which today it does from every view but Code.
- *Previous question*, the palette command and the choice moving to the filed ticket are additions no frame draws.
- A project whose tickets another account keeps cannot start one: it would be written where the view does not read.
- A question or a label shortened to its limit is sent as shown.
- A conversation that wrote only an epic leaves the list with nothing in its place until FRAN-140 gives epics a row.
- The build's agents may not run `cohorte ticket ask`: sends are proven on stand-ins, then by the · runtime lines.

**Likely conflict.** FRAN-140 (`start-pause-or-stop-an-epic-run-from-the-view`) is being framed now and touches the same
contract file, snapshot, `cohorte-rows.ts` and view. Whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version. Conversations and tickets already sent stay in Cohorte.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-26 — review 1

- 2026-12-26 — 5 findings, all fixed

### 2026-12-26 — screen read against frame 94 (1280 and 720)

- 2026-12-26 — 3 findings, all fixed (drop confirmation buttons wrap as one group, not checked in a rendered window; no "n of N" under *Reply freely*; a refused start ends "Write it in a terminal.")
