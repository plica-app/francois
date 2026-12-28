---
feature_id: say-clearly-why-the-cohorte-view-is-empty-or-stu
title: Say clearly why the Cohorte view is empty or stuck
status: shipped
branch: feat/say-clearly-why-the-cohorte-view-is-empty-or-stu
created: 2026-12-26
migrations: false
reviewed_base: 3b505dc84102e11ee0ceecc15f75901569a26b94
reviewed_digest: 376aa28b70047984
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-47600
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-55080
---

# Say clearly why the Cohorte view is empty or stuck

Ticket: FRAN-135 (epic FRAN-132). Follows `specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list
spec") and `specs/see-where-a-ticket-stands-and-what-it-asks-of-me.md` ("the ticket spec").

## 1. Goal & user story

A developer who opens an empty Cohorte view cannot tell "no work" from "something is broken", and a ticket whose
process died does not say so. The view names the real reason, per project and per ticket, so that nobody has to
investigate in a terminal.

## 2. Scope

**In**

- The reason a project shows no ticket: no Cohorte project, not installed, newer than Francois, tickets kept by
  another account, no answer, stopped, unreadable.
- A ticket whose driving process is gone, in the list and in the ticket panel.
- *Look again*, and a new look each time the screen opens.
- *Read them with "…"*: on that click only, sets the project's Cohorte folder to the other account's folder.

**Out (non-goals)**

- Installing or updating Cohorte, setting up a project, changing a project's account, any automatic switch.
- Testing process ids: only Cohorte says that a ticket is lost.
- Taking over a lost ticket, or showing the command that does. The frame's permission card (both: later tickets).
- The installed Cohorte's version number (the frame's *cohorte 2.0.0*): it would need one more command.

**Effect on the product**

- added: Read why the Cohorte view is empty: no project uses Cohorte, Cohorte is not installed, it is newer than Francois, or the tickets are kept by another Claude account.
- added: See which project's Cohorte tickets cannot be read and why, while the other projects' tickets stay.
- added: Read a project's Cohorte tickets with the account that keeps them, in one click.
- added: See, among the tickets that need you, that a Cohorte ticket is lost because the process driving it is gone.

## 4. Data model

No new field, no migration. FR-10 writes the existing `cohorteDir` of the project.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended (standing decision 2026-08-04 · api).

```ts
export type CohorteAsk = 'validate' | 'checkpoint' | 'question' | 'lead' | 'failed' | 'lost';

/** Why a project's tickets are not shown. Texts are sanitized by the core. */
export type CohorteProblem =
  | { kind: 'notInstalled'; distro?: string }  // distro: the WSL distribution that was searched
  | { kind: 'newer'; schema: string }          // the schema it answered in, ≤ 80 chars
  /** The account that keeps this project's tickets. `folder`: what *Read them with* writes in `cohorteDir`;
   *  absent when it cannot be written from here (the built-in account of a WSL distribution). */
  | { kind: 'otherAccount'; accountId: AccountId; folder?: string }
  | { kind: 'noAnswer' }                       // started, nothing within the time limit
  | { kind: 'stopped'; detail?: string }       // ended by itself; its last error lines, ≤ 300 chars
  | { kind: 'unreadable' };                    // did not start for another reason, or not a Cohorte answer

export interface CohorteProjectState {
  projectId: ProjectId;
  read: CohorteProjectRead;
  revision: number;
  /** Always present when read === 'unavailable'. With 'ready', only `otherAccount`. */
  problem?: CohorteProblem;
}

export interface CohorteSnapshot {
  /** False until the core has worked out which projects use Cohorte; `projects` says nothing before. */
  planned: boolean;
  projects: CohorteProjectState[];
  tickets: CohorteTicketRow[];
}

// francois:cohorte:check — the screen opened, or *Look again*. No payload. Retries now what could not be read
// and looks for the tickets of projects that have none (FR-4). Returns at once; results come as snapshots.
//   invoke('cohorte_check') → Promise<Result<null>>        errors: INTERNAL
export type CohorteCheckResponse = Result<null>;
```

`cohorte_tickets` and the event gain `planned` in their snapshot; `cohorte_ticket` keeps its shape. A lost ticket has `lane: 'needsYou'`,
`ask: 'lost'`; in `CohorteTicketDetail`, `ask.kind` is `'lost'` and the line in hand is `failed`. No new error code.

## 6. Functional requirements & surface tasks

- **FR-1 The problem of a failed read.** First match wins:

  | What happened | Problem |
  |---|---|
  | the program is not found on the login-shell PATH; inside WSL, exit code 127 | `notInstalled` |
  | the first line's schema is `cohorte.watch-event/<n>`, n a number above 1 | `newer` |
  | no first line within 10 s | `noAnswer` |
  | the process ended | `stopped`, with its last error lines |
  | anything else, another schema name included | `unreadable` |

  A native exit code 127 is `stopped`: the program was there. The problem stays while retries go on.
- **FR-2 No guess.** A project that cannot be read has no row and adds nothing to the count, as today.
- **FR-3 One failure stays alone.** Problems are per group (folder, distro) and reported on each of its projects.
- **FR-4 Another account.** On `check`, for each `ready` project with no entry at all in its own folder (epics and
  finished tickets count as entries), the core looks in the folder of every other Claude account, the built-in one
  included, in registry order. The first folder with a ticket or feature for that root gives `otherAccount`.
  - A folder that already has a stream is answered from its last state. Otherwise one
    `cohorte watch --all --json` is started, its first line read, and the process killed: 10 s, one at a time.
  - During its first look the project reads `loading`. Later looks are silent and keep the last result.
  - The result is dropped when the project's own folder gains an entry, or when the registries change.
  - A look that fails says nothing about the other account: the project simply has no tickets.
- **FR-5 Check.** Failed groups, `newer` included, are retried at once. Calls within 5 s of the last one do nothing.
- **FR-6 Lost.** A ticket is lost when its feature carries `lost: true` in the feed, or has a wait of kind `lost`. A
  missing or non-boolean `lost` is not lost. No process id is ever tested: a finished ticket can keep a dead one.
  - It is a new rule of the lane table (list spec FR-7), between rules 3 and 4: any phase the table names, except
    `failed`, `done` and `abandoned`, gives `needsYou` · `lost`, counted. It wins over a question, a checkpoint or
    a waiting lead.
  - The row quotes the reason and date of the `lost` wait when there is one.
  - Cohorte sends an event when the flag changes, so the existing re-read is enough: no timer.
- **FR-7 Lost, in the panel.** The flag comes from the project's last known feed state, taken when the ticket is
  located, or from a `lost` wait in the answer (`autopilot --status` was seen without the flag). The project's
  `revision` moves with the event, so the panel is read again.
- **FR-8 What the screen shows**, for the projects in view:

  | Case | Shown |
  |---|---|
  | none of them uses Cohorte | the *No project here uses Cohorte* card |
  | tickets to list, and some problems | one line per project with a problem, above the lanes: its name and its reason |
  | nothing to list, and problems | one card per different problem, naming its projects when all projects are in view |
  | nothing to list, no problem | *No Cohorte tickets* |

  Loading comes first only while nothing can be listed and no problem is known. Until the core has planned its
  groups (`planned` false), the view is loading: it never says that no project uses Cohorte.
- **FR-9 Safety.** The schema and error lines go through the core's `sanitize` and are rendered as plain text.
- **FR-10 Read them with.** The button sends the existing `project_update` with `cohorteDir: folder`. The core
  validates it as it does today; the groups are then rebuilt and the tickets appear. A refusal shows inline on the
  card. The project's account does not change; *Clear* in the project's settings undoes it.

### core

- `src-tauri/src/cohorte/`: `problem.rs` (the type, FR-1), `elsewhere.rs` (FR-4); `stream.rs` reports a problem
  instead of a bare failure and accepts "retry now"; `document.rs` reads `lost`, `lane.rs` gains the rule, `read.rs`
  and `detail.rs` pass it on; `commands.rs` gains `cohorte_check`, registered in `lib.rs`.
- The program lookup of FR-1 uses the same PATH as the spawn, on the three systems.
- `account`: the Claude accounts in registry order with their folders. `account` never imports `cohorte`.
- All looks and streams stop at app exit, as the streams do today.
- Tests: every row of FR-1; a problem kept across retries; a retry on check, `newer` included; the 5 s limit; an
  account look answered by a running stream, by a one-shot read, finding nothing, failing, killed on stop; an
  epic-only project is not looked for; FR-6 for each phase, with `lost` true, false, missing and ill-typed, with a
  dead driver on a finished ticket, beside a question and a checkpoint; FR-7 both ways; `folder` for a local, the
  built-in and a WSL account; serde.
- Fixtures: `hello-lost.synthetic.ndjson`, with features shaped as 1.9.0 publishes them (`stage`,
  `driver: {pid, by}`, `lost`, `control`), and a synthetic status with a `lost` wait. No real path or ticket text.

### frontend

- `src/features/cohorte/`: `CohorteProblems.tsx` (cards and lines), `cohorte-problems.ts` (pure: FR-8, words),
  `cohorte-problems.css`. `CohorteView` calls `check` when it opens. The words for `lost` in `cohorte-list.ts` and
  `cohorte-flow.ts`, in the danger tone, never cyan.
- `src/lib/api.ts`: `cohorteCheck`. *Read them with* uses the existing `projectUpdate` and project store.
- Demo: one failing project beside healthy ones, one lost ticket with its detail.
- Tests: each row of FR-8 in both scopes, grouping of equal problems, account names, the words of each problem and
  of a lost ticket, the count with a lost ticket, *Read them with* sent once, refused, and absent without `folder`.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

Frames 95 and L95 (`design_files`), opened by the lead. Frames win on layout, spacing and glyphs; this spec wins on
words, buttons and scope. Cards sit in the list column when nothing is listed, 445px wide at most.

| Card | Text | Buttons |
|---|---|---|
| No project here uses Cohorte — or *`<project>` does not use Cohorte* when one is selected | The view fills when a project is set up for Cohorte. Set one up from a session of that project. `/cohorte-setup` | Copy |
| Cohorte is not installed (*in `<distro>`*) | Francois looked for the cohorte command on your login-shell PATH and did not find it. `npm i -g @plica/cohorte && cohorte install` | Copy · Look again |
| This Cohorte is newer than Francois | It answers in `<schema>` and Francois reads /1. Francois shows nothing rather than guess. | Look again |
| These tickets belong to another account | Cohorte keeps its tickets with the Claude account that created them. This project's are kept by "`<label>`", and it reads those of "`<label>`" — or *the folder `<path>`* when the project names one. | Read them with "`<label>`" · Project settings |
| Cohorte does not answer | Francois waited 10 seconds. It keeps trying. | Look again |
| Cohorte stopped | Its last error lines, or *It gave no reason.* Francois keeps trying. | Look again |
| Could not read Cohorte's answer | Francois keeps trying. | Look again |

- **Line above the lanes:** `<project>` · the card's title, with the card's own buttons except Copy.
- **Lost ticket:** row and panel say *Lost · nobody is driving it*. Panel title: *The process driving this ticket is
  gone*, then *It stopped during `<step>`* when the step is known.
- Neutral glyph for the first and fourth cards, danger for the others. Violet and cyan are not used in the cards.
- Both themes; holds at 720px; every button reachable by keyboard; a new problem is announced (`role="status"`).

## 9. Acceptance criteria / DoD

- [x] C1 — With no Cohorte project in view, the screen says that no project uses Cohorte
- [ ] C2 — Without the cohorte command, the screen says Cohorte is not installed, in other words than C1 · runtime
- [x] C3 — With a newer schema, the screen says Cohorte is newer than Francois and lists no ticket and no count
- [ ] C4 — When another Claude account keeps the project's tickets, the screen names that account instead of *No Cohorte tickets* · runtime
- [x] C4 — *Read them with* shows those tickets, and nothing of the project changes before the click
- [ ] C5 — When the driving process is gone, the row and the panel say lost and not running, without reopening the screen · runtime
- [x] C5 — A finished ticket whose driver no longer exists stays in *Done*
- [x] C6 — With one unreadable project among several, the others' tickets stay and the failing one is named with its reason
- [x] A project that has no ticket anywhere still reads *No Cohorte tickets*
- [ ] Installing Cohorte then *Look again* fills the view without restarting Francois · runtime
- [ ] No `cohorte` process without a Cohorte project, and none left after quitting · runtime
- [ ] Frames 95 and L95 match, apart from what §2 and §8 change; 720px wide, both themes · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green; `removed-integration-state.test.ts` unchanged
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided for the developer, 2026-12-26** (by the session they delegated this epic's decisions to)

- A lost ticket is in *Needs you* and counted.
- *Read them with "…"* is included, on the click only.
- `lost` comes from Cohorte. Read on 1.9.0: every feature carries a boolean `lost`, and an event is sent when it
  changes. A finished ticket was seen with a dead process id and `lost: false`.

**Assumptions**

- `watch` writes nothing (confirmed by its own help at CP1), so looking in another account's folder is safe.
- When several other accounts hold tickets of the project, the first one in the accounts' order is named.
- A project whose folder is missing on disk counts as one that does not use Cohorte, as today.
- What only Windows can prove is proven by the pull request's checks, which run the core tests there. No step of
  the build commits, pushes or starts a workflow: the gate refuses it in the background.
- `be-sure-on-windows-that-the-cohorte-view-starts` is built at the same time and may touch how `cohorte` is found;
  whichever merges second adapts.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** a *Cohorte folder* set with *Read them with* stays in the project's settings, where it can be cleared.
- **Migration down:** none.

## Remediation

### Decisions — build

- 2026-12-26 — 1 findings, all fixed (*Copy* shows "Copied" for 1200 ms)

### 2026-12-26 — merge with main

- 2026-12-26 — conflicts in 5 files resolved keeping both sides; this branch's account-lookup tests ported to `main`'s new test helpers

### 2026-12-26 — preflight red (round 1)

- 2026-12-26 — 1 finding, all fixed (timing-dependent Codex continuity test; test-only change)

### 2026-12-26 — review 1

- 2026-12-26 — 8 findings, all fixed (2 MEDIUM, 6 LOW; the now-enabled Windows run of the look/check process tests is proven only by CI, macOS was run locally)

### 2026-12-26 — review 2 (deferred items and open question)

- 2026-12-26 — 5 findings, all fixed (account look after a check's replan; new `CohorteSnapshot.planned` so the view loads instead of saying no project uses Cohorte; 2 formatting)

### 2026-12-26 — before shipping

- 2026-12-26 — 2 findings, all fixed (process test limits: 10 s stop limit and a 60 s test read timeout, test-only; feature-map wording in `CONVENTIONS.md`)

### 2026-12-26 — PR checks (round 1)

- 2026-12-26 — 1 finding, fixed (Windows CI: the closed-output test case now runs off Windows only; fixed from the CI log, not reproduced here — the next CI run is its proof)

### 2026-12-26 — preflight

- 2026-12-26 — 1 finding, fixed (`cohorte/stream.rs` over the 1000-line cap: command building and its tests moved to `cohorte/command.rs`; `npm run quality`, `npm test` and `cargo test` pass on macOS)
