---
feature_id: see-my-cohorte-tickets-and-how-many-wait-for-me
title: See my Cohorte tickets and how many wait for me
status: shipped
branch: feat/see-my-cohorte-tickets-and-how-many-wait-for-me
created: 2026-12-23
migrations: false
reviewed_base: 730fa2963b5c0f2f274b64be80b0d88db1bd73ca
reviewed_digest: e68ad3a34f935770
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=505-64439
---

# See my Cohorte tickets and how many wait for me

Ticket: FRAN-133 (epic FRAN-132).

## 1. Goal & user story

A developer who runs tickets through Cohorte cannot tell from Francois which ones wait for them. They get a
**Cohorte** entry in the app bar with a count, opening a read-only list ordered by what each ticket asks of
them, for one project or for all of them, that stays up to date by itself.

## 2. Scope

**In**

- The app bar entry, its count, the palette command, and the screen with its groups.
- Reading Cohorte through `cohorte watch --json`, one stream per Cohorte folder.
- An optional **Cohorte folder** per project, in the project's settings.
- Windows (`.cmd` shim) and projects inside WSL.

**Out (non-goals)**

- Acting on a ticket (FRAN-136…139), its detailed flow (FRAN-134), the sessions list (FRAN-141),
  notifications (FRAN-142).
- Epics: neither listed nor counted (FRAN-140).
- Naming *why* a project shows nothing: not installed, wrong account, too new, dead driver (FRAN-135). Here a
  project that cannot be read gets one generic line, and never hides the others.
- Any `cohorte` verb other than `watch`. Francois opens no file of Cohorte's.

**Effect on the product**

- added: See the tickets Cohorte handles, for one project or all of them, grouped by what they ask: needs you, running, ready to merge, backlog, done.
- added: See in the app bar how many Cohorte tickets wait for you.
- added: Say, per project, which folder holds its Cohorte tickets when it is not the one of the project's account.

## 4. Data model

`projects.json` gains one optional field per project, `cohorteDir` (absolute path). Absent = use the
project's account. No migration: older files read as absent, older builds ignore the field. Nothing read
from Cohorte is saved.

## 5. CONTRACT

File `contract/cohorte-tickets.ts`, plus one field in `contract/projects.ts`. Domain: `cohorte`.

```ts
import type { ProjectId, Result } from './common';

/** Display order. `unknown` comes last and is never counted. */
export const COHORTE_LANES = ['needsYou', 'running', 'readyToMerge', 'backlog', 'done', 'unknown'] as const;
export type CohorteLane = (typeof COHORTE_LANES)[number];

/** What a `needsYou` ticket asks. */
export type CohorteAsk = 'validate' | 'checkpoint' | 'question' | 'lead' | 'failed';

export interface CohorteTicketRow {
  id: string;
  projectId: ProjectId;          // Francois's project
  title: string;                 // sanitized by the core, ≤ 200 chars
  lane: CohorteLane;
  ask?: CohorteAsk;              // present iff lane === 'needsYou'
  /** Cohorte's own word for where the ticket is (its phase, else its status), sanitized, ≤ 40 chars.
   *  Shown as is on an `unknown` row. */
  state: string;
  detail?: string;               // the reason Cohorte gives for a wait, sanitized, ≤ 300 chars
  pr?: number;
  waitingSince?: number;         // epoch ms, when Cohorte says it
}

export type CohorteProjectRead = 'loading' | 'ready' | 'unavailable';

export interface CohorteProjectState {
  projectId: ProjectId;
  read: CohorteProjectRead;
}

/** Only projects that use Cohorte appear in `projects`. The whole state, every time. */
export interface CohorteSnapshot {
  projects: CohorteProjectState[];
  tickets: CohorteTicketRow[];   // sorted: lane order, then FR-8
}

// francois:cohorte:tickets — no payload. Last known state; spawns nothing, never waits.
//   invoke('cohorte_tickets') → Promise<Result<CohorteSnapshot>>            errors: INTERNAL
// francois:cohorte:event
export type CohorteEvent = { type: 'cohorte.snapshot'; snapshot: CohorteSnapshot };
```

`contract/projects.ts`:

- `ProjectMeta.cohorteDir?: string` — absent ⇒ the folder of the project's account.
- `ProjectUpdateRequest.cohorteDir?: string | null` — a string sets it, `null` clears it, omitted leaves it.
  The core trims it and expands a leading `~/`. Not absolute or not an existing directory ⇒ `INVALID_INPUT`,
  and nothing of the update is written.

No new error code.

## 6. Functional requirements & surface tasks

- **FR-1 Who uses Cohorte.** A registered project whose root holds `PIPELINE.md` and `.claude/pipeline.json`
  (existence only). With no such project, no `cohorte` process ever starts.
- **FR-2 Which folder.** `cohorteDir`, else the config dir of the project's default account, else that of the
  app's default account. The built-in account means `CLAUDE_CONFIG_DIR` is **removed** from the child, never
  inherited. A default account that is not a Claude one falls back to the app's default, then the built-in.
- **FR-3 One stream per folder.** Projects are grouped by (folder, WSL distro). Each group runs
  `cohorte watch --all --json`: argv only, stdin closed, `COHORTE_RUN_ID` removed. Tickets of roots that are not
  Francois projects are dropped. Roots are compared normalized, case-insensitively on Windows.
- **FR-4 State comes from one shape.** The first line (`hello`) is a full snapshot. Any later line only means
  "something changed": the core waits 300 ms, starts a second `cohorte watch --all --json`, takes its `hello`
  line, stops it, and replaces the group's state. Changes during a read cause one more read, never two at once.
  This avoids depending on every event shape, and state cannot drift. `--once` is not used: its output was
  never captured.
- **FR-5 Failure.** A stream that ends or cannot start marks its projects `unavailable`, keeps their last
  tickets out of the list and the count, and retries after 5 s, doubling to 60 s. A schema major other than
  `cohorte.watch-event/1` is `unavailable` and is retried only when the group changes or the app restarts.
  Other groups are not affected. A re-read (FR-4) is bounded to 10 s and 8 MiB; a failed one keeps the last
  state and is tried again with the same backoff.
- **FR-6 Lifecycle.** Groups are recomputed when a project is added, changed or removed and when a default
  account changes. Every stream and its children stop with its group and at app exit.
- **FR-7 Lane**, decided in the core, first match wins. A ticket's *wait* is the `waiting[]` entry whose
  `feature`, else `ref`, is its id. Only the kinds `pr` and `question` are read by name; the rules use the wait's
  presence otherwise, because the other names were never captured.

  | # | Cohorte says | Lane |
  |---|---|---|
  | 1 | type `epic` | dropped |
  | 2 | a phase (or, with no feature, a status) that this table does not name | `unknown` |
  | 3 | phase `failed` | `needsYou` · `failed` |
  | 4 | a wait of kind `question` | `needsYou` · `question` |
  | 5 | an open checkpoint, or phase `cp1` `cp2` `cp3` | `needsYou` · `checkpoint` |
  | 6 | phase `framing`, a wait, and `driver` is null | `needsYou` · `lead` |
  | 7 | phase `framing` otherwise | `running` |
  | 8 | phase `pr` | `readyToMerge` |
  | 9 | phase `provisioning` `freezing` `autopilot` `shipping` `merging` `closing`, no wait or one of kind `pr` | `running` |
  | 10 | the same phases with any other wait | `unknown` |
  | 11 | phase `done` `abandoned` | `done` |
  | 12 | no feature: status `validate` | `needsYou` · `validate` |
  | 13 | no feature: status `discussion` `backlog` / `framing` `building` / `checkpoint` / `pr` / `done` `rejected` | `backlog` / `running` / `needsYou` · `checkpoint` / `readyToMerge` / `done` |

  Rule 6 needs a null `driver`: Cohorte reports "the lead waits for your reply" while the lead still works.
- **FR-8 Order inside a lane.** `needsYou`: the longest wait first, tickets without a date last. Other lanes:
  Cohorte's own order. Ties by project name, then id.
- **FR-9 Count.** The number of `needsYou` tickets of the projects in view, computed from the same rows as the
  list. Hidden at zero. `99+` above 99.
- **FR-10 Scope.** No project selected: every project, each row showing its project. One selected: only its
  tickets, without the project tag. Changing scope from the Cohorte screen **stays on it**; the other screens
  keep their behaviour. Changing to an empty project from it does not open the new-session dialog.
- **FR-11 Safety.** Every string from Cohorte is stripped of control characters and cut in the core, and
  rendered as plain text.

### core

- New `src-tauri/src/cohorte/`: `mod.rs` (model, state), `folder.rs` (FR-1, FR-2, grouping), `stream.rs`
  (FR-3…FR-6), `document.rs` (parsing, tolerant of unknown fields), `lane.rs` (FR-7, FR-8), `commands.rs`.
- Children through `process_util` `start_owned` / `run_bounded`; WSL through `wsl.rs`. No new cycle: `project`
  and `account` never import `cohorte`; the crate root wires the "registry changed" signal.
- `cohorteDir` in the project registry and in `project_update`, validated before anything is written.
- Fixtures: `14fbd0ae:src-tauri/src/cohorte/fixtures/v1.0.1/watch-pr-merged.ndjson` (read it with `git show`),
  and hand-written variants of its `hello` line, named `*.synthetic.*`. If
  `specs/research/fixtures/cohorte/watch-once.ndjson` exists, use an anonymised copy too.
- Tests: each row of FR-7, a busy lead, an unknown phase / status / wait, folder choice and grouping,
  the removed env variables, one group failing beside a healthy one, coalesced reads, the stream killed on stop.

### frontend

- `src/features/cohorte/`: `CohorteView.tsx`, `CohorteRow.tsx`, `cohorte.css`, `cohorte-list.ts` (pure: scope,
  groups, count). `src/lib/cohorteStore.ts` is a **separate** zustand store: `removed-integration-state.test.ts`
  asserts that the app store holds no `cohorte` key, and that test must stay green unchanged.
- `src/lib/api.ts`: `cohorteTickets`, `onCohorteEvent`. One app-wide subscription at boot, listening before the
  first read, so that the count is right without opening the screen.
- `cohorte` main tab: app-scoped (`appShell.ts`, `app-bar.ts`, `AppBar.tsx`, `MainPaneBody.tsx`,
  `shortcut-guard.ts` if needed). Every place that names `'overview' || 'github'` is reviewed; picking a session
  leaves the Cohorte screen as it leaves GitHub.
- FR-10 in `projectsStore.switchProject` and in the scope effect of `App.tsx`.
- Palette command `open-cohorte` (*Cohorte: Tickets*). No single-key shortcut.
- *Cohorte folder* field in the project's settings: folder picker, clear button, the account's folder as
  placeholder, inline error.
- Demo fixtures: two Cohorte projects with every lane, one `unavailable` project.
- Tests: grouping and order, count vs list, both scopes, zero, unknown, scope change, store updates.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: the `cohorte` domain and a feature-map row.

## 8. Design brief

Frames: the Figma section above (`C2 · Cohorte, rebuilt on --json · 85–96`), dark and light. Read the list
frames one by one; the frames of the ticket flow, answers and terminal belong to later tickets.

- **App bar:** *Cohorte* after *Code*, with the badge style of *Overview*. At 840px and below, nav items show
  their icon only, with the name as `title` and `aria-label`, so that five entries fit at 720px.
- **Screen:** header with the title and the count, then the lanes in order. An empty lane is not drawn. *Done*
  starts folded. The roster stays on the left, as on the GitHub screen.
- **Row:** what is asked (or the state), the title, the project tag when all projects are in view, the waiting
  time. Violet only on *Needs you*; a failure uses the danger colour; cyan only on *Running*. A row is not
  clickable in this ticket.
- **States:** loading (no flash under the usual threshold); no ticket: *No Cohorte tickets*; unreadable
  project: *Could not read Cohorte for `<project>`* above the lanes.
- **Keyboard:** lane headings are buttons; the list scrolls with the keyboard.

## 9. Acceptance criteria / DoD

- [ ] C1 — *Cohorte* comes after *Code* in the app bar and opens the Cohorte screen · runtime
- [x] C2 — Lanes appear in the order needs you, running, ready to merge, backlog, done
- [x] C3 — The count equals the *Needs you* rows of the projects in view (to validate, checkpoint, question, lead reply, failed), without running or ready-to-merge tickets, and is hidden at zero
- [x] C3 — A lead that is still working is *Running* and not counted
- [x] C4 — With no project selected, tickets of every Cohorte project show with their project; with one selected, only its own; changing scope stays on the screen
- [ ] C5 — A change in Cohorte updates the list and the count without reopening the screen · runtime
- [ ] Against the installed Cohorte (1.7.1), a ticket to validate, a checkpoint and a lead waiting for a reply each land in *Needs you* · runtime
- [x] C6 — An unknown phase, status or wait is listed as unknown with Cohorte's own word, last, uncounted
- [x] Epics are neither listed nor counted
- [x] A project with a *Cohorte folder* reads that folder; a wrong path is refused and nothing is saved
- [x] One unreadable folder leaves the other projects' tickets in place
- [ ] No `cohorte` process without a Cohorte project, and none left after quitting · runtime
- [x] `removed-integration-state.test.ts` passes unchanged
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] Both themes, and 720px wide · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-23**

- Folder: the project's account, with an optional override per project.
- Source: the live feed only; no polling of `ticket list`.
- Epics are left out. A failed ticket is in *Needs you* and counted (extends C3).

**Assumptions**

- The plan was approved without a 1.7.1 sample of the feed. FR-4 and FR-7 therefore rest on the 1.0.1 capture
  and on `ticket list` / `autopilot --status` seen on 1.7.1. Not confirmed on 1.7.1: that the `hello` line
  still has the same shape, and that a waiting lead has an entry in `waiting[]`. If it has none, that
  ticket shows as *Running*. The human check in §9 covers both.
- *Rejected* and *abandoned* tickets are in *Done* with their own word; a ticket still in discussion is in
  *Backlog*; a ticket framed in the developer's own Claude Code session is *Running*.
- A Cohorte without `watch` shows as unreadable; FRAN-135 will say why.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** the *Cohorte folder* values stay in `projects.json`, ignored, until that file is next saved.
- **Migration down:** none.

## Remediation

### 2026-12-23 · 1 · developer correction at CP2

- 2026-12-23 — 1 finding, all fixed (screen and rows aligned to frames 85, L85 and 88; app-bar entry already matched; not checked in the running app).

### 2026-12-23 · 2 · preflight

- 2026-12-23 — 1 finding, all fixed (flaky `BrokenPipe` in the `cli/transport_unix.rs` socket test; test-only).

### 2026-12-23 · 3 · review (its HIGH is the open item of round 1)

- 2026-12-23 — 4 findings, all fixed (symlinked roots in `cohorte/`; WSL watch ended at stdin EOF, not verified on Windows; *Clear* supersedes a pending folder save; waiting count in the *Overview* label).
