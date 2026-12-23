---
feature_id: remove-cohorte-integration
title: Remove the Cohorte integration from the app
status: in-review
branch: feat/remove-cohorte-integration
created: 2026-12-23
migrations: false
reviewed_base:
reviewed_digest:
design_files: []
---

# Remove the Cohorte integration from the app

Ticket: FRAN-131.

## 1. Goal & user story

Cohorte is now a tool this repository is developed with (#301), run from Claude Code. Enzo asked to remove
the whole Cohorte integration from the Francois app: the Cohorte view, the Jira ↔ Cohorte bridge, and Jira
epics, which only run through Cohorte. Francois goes back to sessions, plain Jira tickets and the
plain orchestrator, and no longer runs the `cohorte` command.

The aim is a clean base: the integration is to be designed again from scratch, as a feature of its own.
Nothing here decides what that new integration is, and nothing here forbids it.

## 2. Scope

**In**

- The native integration (`cohorte-native-v4` and every `cohorte-*` spec built on it).
- The Jira bridge (`jira-cohorte-bridge`, and the bridge half of `jira-multi-account`).
- Jira epics (`jira-epic-cohorte`), ticket steps in the orchestrator included.
- The `cohorte-gate.py` hook check of `claude-project-health` (its folder-trust half stays).
- Data already saved by users of these features (§4).
- Docs, specs, `CONVENTIONS.md`, `PROJECT.md`, `README.md`, `PRODUCT.md`.

**Out (non-goals)**

- The Cohorte pipeline of this repository: `PIPELINE.md`, `PRODUCT.md`, `.claude/`, `specs/_template.md`,
  `scripts/new-feature.sh`, `scripts/remove-feature.sh`, the `cohorte doctor` CI job. They stay.
- Plain Jira tickets, several Jira accounts, the plain orchestrator: same behaviour as today.
- A replacement for epics (plain sessions per ticket, for example). It would be a feature of its own.
- The new integration. The specs of the removed one are in git history (last present at `14fbd0ae`).
- Stopping Cohorte work that is already running: it belongs to Cohorte, not to Francois.
- Deleting merged branches or Figma frames.

**Effect on the product**

- removed: the Cohorte view, its tickets, checkpoints, settings, actions menu and shortcut.
- removed: filing a Jira ticket through Cohorte, and the automatic Jira status changes that followed it.
- removed: running a Jira epic.
- removed: the warning about a Cohorte hook that cannot run.
- changed: an epic orchestrator started before the update becomes an ordinary session, with its transcript.

## 4. Data already saved

No migration step runs at startup. Each item is handled when it is read.

| Saved data | After the update |
|---|---|
| Session record with `orchestrator.epic` or `fleet.config.epic` | An ordinary session: transcript kept, orchestrator role and fleet dropped (FR-5) |
| Host session of a ticket (`ticket`, maybe `parentId`) | An ordinary session on that ticket. Its transcript and settings are unchanged |
| `jira.json` › `cohorte` | Ignored on read, dropped the next time Jira settings are saved. Accounts, mappings and writes are kept |
| `jira-bridge.json` | Never read, never written, left on disk |
| `localStorage`: `francois.cohorte.*`, a `cohorte:<root>` main tab, the `cohorte` panel tab | Ignored; the view falls back to its default |
| Cohorte's own files in a project | Never touched |

## 5. CONTRACT

Removal only: no new command, event, field or error code.

- **Delete** `contract/cohorte-native-v4.ts`, `contract/jira-cohorte-bridge.ts`,
  `contract/jira-epic-cohorte.ts`.
- **Commands removed**: every `cohorte_*` command; `jira_epics`, `jira_epic`, `jira_epic_start`,
  `jira_epic_refresh`; `jira_cohorte_settings`, `jira_save_cohorte_settings`, `jira_cohorte_draft`,
  `jira_cohorte_host`; `orchestrator_retry_step`, which only ever applied to ticket steps.
- **Event removed**: `francois://cohorte/event`, and the `mirror` member of the Jira event union.
- **`contract/common.ts`**: remove `OrchestratorMarker.epic`.
- **`contract/claude-project-health.ts`**: remove `guard` and its type.
- **`contract/orchestrator.ts`**: remove `EpicSnapshot` usage, `TicketStep`, `TicketHold`,
  `FleetStepCohorte`, the dollar limit and cost, `acknowledgeUnmerged`, the `ticket` denial and its reasons.
- **`contract/jira-tickets.ts`**: remove the `mirrorTransition` / `mirrorComment` writes and the reasons
  `cohorte`, `backward`, `ambiguous`. The four user-facing writes are unchanged.
- **`contract/cli-companion.ts`**: remove `cohorte` and `epic` from the status answer and `ticket` from
  `SpawnStep`. The limit of 32 steps stays.
- **`contract/error-code.ts`**: remove every `COHORTE_*`, `JIRA_COHORTE_*`, `JIRA_EPIC_*`,
  `ORCH_STEP_HELD` and `ORCH_STEP_NOT_FAILED`.

## 6. Functional requirements & surface tasks

- **FR-1 No Cohorte process.** No code path spawns `cohorte`, looks it up on the PATH or polls a project
  for it. A project with `PIPELINE.md` is treated like any other project.
- **FR-2 No trace in the interface.** No Cohorte tab, page, menu, shortcut, palette command, roster row,
  notification or composer control. `⌘⇧C` does nothing.
- **FR-3 Jira tickets unchanged.** Starting, following and handing back a ticket work as today, for one or
  several accounts. *New task › From a ticket* loses its *Epics* tab and *Through cohorte*.
- **FR-4 Orchestrator unchanged.** Plans, approval, limits, queue, fleet and restart work as today for
  session steps.
- **FR-5 Saved epic orchestrators become ordinary sessions.** Ignoring the unknown fields is not enough:
  the session would come back as a plain orchestrator, and *Resume* could start its queued tickets as plain
  sessions. So when a saved session has an `epic` key, in its marker or its fleet, whatever its value, the
  load drops the orchestrator role and the whole fleet. Nothing starts, no step survives. The transcript
  stays, and the session continues only if the user writes to it. Its former child sessions load as
  ordinary sessions too. This check is a few lines and does not name Cohorte.
- **FR-6 Jira status changes stop.** After the update Francois never moves a ticket by itself: only the
  four writes the user starts remain. The release notes say it.

### core

- Delete `src-tauri/src/cohorte/`, and in `jira/`: `bridge`, `bridge_settings`, `link`, `roots`,
  `mirror`, `writes/mirror`, and every `epic*` file, with their tests.
- Delete `orchestrator/{ticket,projection,retry,plan_ticket,prompt_epic}.rs` and their tests, and the
  ticket halves of `queue`, `persist`, `gate`, `cli_status` and `turn`.
- Delete `session/commands/{epic_start,ticket_host}.rs`, the registrations in `main.rs`, and helpers left
  with no caller (`Engine::project_cwds`, `default_account_of_root`).
- Drop the epic role on load (FR-5).
- Remove the guard half of `session/project_health.rs`.
- Rewrite with a neutral command name the tests that use `cohorte` as an example (`orchestrator/allow.rs`,
  `extensions/`), without losing a case.
- Shrink the baselines in `scripts/quality/` that the removal makes stale.

### frontend

- Delete `src/features/cohorte/`, `src/lib/cohorte*`, `src/lib/{cp0-sitting,cp0SittingStore,confirm-lock,
  fleet-ticket}*`, `src/app/{EpicCp0Sitting.tsx,useCp0Sitting.ts}`, and the Cohorte and epic files of
  `features/jira`, `features/orchestrator` and `src/demo`.
- Unwire the shell, session panel, settings, roster, composer, overview and notifications.
- Replace `cohorte-retirement.test.ts` with a test of the §4 fallbacks, and update `lint:boundaries` in
  `package.json`.

### packaging

- Nothing. `scripts/cohorte-live/` (fixture capture for the integration) is deleted by the lead.

### docs (lead)

- Delete `docs/guide/cohorte.md`, its menu entry and `docs/codex-cohorte-integration-audit.md`. Update the
  guide pages, keyboard shortcuts, `README.md`, `PROJECT.md`, `CONVENTIONS.md` (domains, feature map) and
  `PRODUCT.md`.
- Delete the specs of the removed features (git keeps them). Amend
  `jira-tickets`, `jira-multi-account`, `orchestrator` and `cli-companion`.
- Add one line to `specs/_decisions.md` that supersedes the Cohorte decisions.

## 8. Design brief

No new screen and no new state.

## 9. Acceptance criteria / DoD

- [x] `git grep -i cohorte -- src src-tauri contract docs` returns nothing, except the tests of §4 and what the
      session stream fixtures captured from a real session.
- [x] A test loads a saved epic orchestrator with active and queued steps, and one with a malformed `epic`:
      both are ordinary sessions, their transcript is there, and nothing starts.
- [x] A test loads a real-shaped `jira.json` with a `cohorte` key: accounts, mappings, queries and writes are
      all kept, and the key is gone after a save.
- [x] The existing tests of plain Jira tickets, several accounts and the plain orchestrator pass, and none
      is deleted or weakened outside the removed features.
- [x] `npm run quality`, `npm test` and `cargo test` are green.
- [ ] The demo app starts; a session, a Jira ticket and a plain orchestrator open in both themes · runtime
- [ ] A project that contains `PIPELINE.md` opens with no Cohorte trace and no `cohorte` process · runtime
- [x] User-facing copy in English.

## 10. Assumptions & open questions

**Decided by Enzo, 2026-12-23**

- Everything about Cohorte leaves the app, the hook check included. Only the installation of the pipeline
  in this repository stays.
- Jira epics go too: they cannot start a ticket without Cohorte.

**Assumptions**

- One pull request: the frontend, the core and the contract cannot build separately once the types are gone.
- The commit is a `feat!:`. While the version is `0.x` that ships a minor release, and its notes must tell
  users that epics and the Jira status mirror are gone.
- Users should let running epics finish, or pause them, before updating. Cohorte keeps running on its own
  after the update, and can be followed from its own command line.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** the fleets of epic orchestrators are lost (their transcripts are not). The Cohorte settings of Jira are
  lost if Jira settings were saved in between, and must be entered again.
- **Migration down:** none.

## Remediation
