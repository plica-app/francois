---
id: mission-offer
feature_id: mission-offer
title: Mission offers from Hameau (PLIC-28, MI-8)
status: in-review
branch: feat/PLIC-28-mission-offer-v2
created: 2026-12-17
depends_on: [cli-companion, remote-origin-policy, jira-tickets, jira-multi-account, projects, multi-account, session-worktree]
---

# Mission offers from Hameau (PLIC-28, MI-8)

## 1. Summary

A developer asks, from Plica, for a session on their own paired machine on a Jira ticket. Hameau
validates the request and, when Francois launches, hands it over as a `mission.offer` on the CLI
pipe. Francois never launches on that call: it resolves everything itself, shows one card, and
launches exactly what the card showed when — and only when — the person clicks Start. The session
is of remote origin (MI-9, `remote-origin-policy`).

Reference: Hameau `docs/spec/missions.md` (MI-0) — *The confirmation card and the fingerprint*,
*Launching*, *Hameau and Francois: `mission.offer`*; MI-6's matrix for what each tool may do.
Contract: `contract/mission-offer.ts`.

## 2. Goals & non-goals

- **Goals**: the three pipe verbs; one card as the only confirmation; the fingerprint rule;
  launch through MI-9; states and codes only back to Hameau.
- **Non-goals**: a Settings toggle for missions (the switch is `missions` in
  `<app data>/remote-origin.json`, edited by hand — see §6); the Hameau side (MI-5, MI-7).

## 3. Flow

1. Hameau calls `version` (`missions: 1` present only while missions are on — PLIC-31), then
   `mission.offer {offerId, ticket,
   provider, cwd, ttlMs}`. Francois answers `awaitingApproval` at once, or an error code.
2. Off the pipe, Francois resolves the plan (project, HEAD, `mission/<KEY>` free, account,
   model, mode, neutralisation, worktree path, local Jira settings) and reads the ticket with its
   own Jira account (the one mapping the key's Jira project to that project, no fallback).
3. The card appears. Refuse is focused; Enter and Escape refuse. Start is enabled 2 s after the
   webview reported the card **visible** (`mission_shown`; hidden again, the delay starts over —
   PLIC-31), takes a pointer click only, and carries the card's fingerprint.
4. On Start the plan is resolved again; any difference refuses `failed changed`. Otherwise the
   worktree is created under `git-v1`, the session starts read-only with the fenced brief whose
   hash the card held, and nothing is written to Jira unless `jiraStartWrite` is set locally.
5. Hameau long-polls `mission.wait` until a final state; it may `mission.cancel` a waiting offer.

## 4. Functional requirements

- **FR-1** `mission.offer` params are exactly `offerId` (UUID v4, lowercase), `ticket` (missions
  pattern), `provider` (`claude`/`codex`/`grok`), `cwd` (absolute), `ttlMs` (integer 1 000…600 000).
  Any other param — mode, prompt, model, account, profile, branch… — or value is `INVALID_INPUT`.
- **FR-2** Only the pipe's anonymous caller reaches the desk: an authenticated session (an agent
  Francois runs) is refused `CLI_CAPABILITY_DENIED` on all three verbs (PLIC-31). Checks in
  order: params, `MISSION_DISABLED` (missions off, the default, or locked out),
  `MISSION_UNKNOWN_PROJECT` (`cwd` equals no project root, lexical comparison, no link followed),
  `MISSION_PROVIDER_UNAVAILABLE` (tool not proven on this OS, or no account of it),
  `INVALID_INPUT` (offerId already used), `MISSION_BUSY` (an offer is awaiting approval or accepted,
  or the hourly cap is reached — never counted as a refusal).
- **FR-3** An offer launches nothing. Only the card's Start (Tauri `mission_accept`) accepts it;
  no pipe verb accepts, starts or refuses. An offer still waiting at `ttlMs` becomes `expired`.
- **FR-4** The card shows, from local data: ticket key, project and folder, HEAD's full hash (its
  author, date and subject marked "from the repository"), the branch to create, the worktree,
  the tool and its notes, the account, model and effective mode, what is off, the user's own
  rules, whether Jira is written, receipt time and time left, and the ticket text in a block
  titled "Untrusted data from Jira" with its **Jira reporter** (not "author": the text may be
  someone else's) and last-modified date. Plain text only. PLIC-31: also what the pipe
  established about who asked (`requestedThrough`: an anonymous program of this account on
  Francois's pipe, normally Hameau — never a name it cannot prove), and the tool and git by
  absolute path with git's version.
- **FR-5** Fingerprint = `hex(SHA-256(JCS(plan)))`, plan = `v, offer, ticket, provider, francois,
  requestedThrough, project, folder, head, branch, worktree, account, model, effort,
  responseMode, mode, neutralisation, argv, neutralisationArgs, env {session, perSession, git},
  programs {tool, git, gitVersion}, brief (SHA-256), includeJiraComments, jiraStartWrite`.
  `argv` is the first turn's whole argument vector, program included, built by the turn builder
  itself (`adapter::native_args`); `programs` are identified by path, size, modification time and
  file id. Start is refused unless it carries the shown card's fingerprint; the launch
  re-resolves and refuses any difference (`changed`), and refuses a first turn whose program or
  argv is not the plan's before the brief is sent (`launch::check_first_turn`).
- **FR-6** `mission.wait` answers `{timedOut, offerId, state, code?, sessionId?}` — never a path,
  branch, message or ticket text. `mission.cancel` cancels a waiting offer, else answers its state.
  Final states are kept 24 h.
- **FR-7** (PLIC-31) Local caps, defaults the spec's and named once (`mission::desk::Limits`),
  lowered only by `cardsPerHour` / `refusalsBeforeLockout` in `remote-origin.json`: at most 6
  cards per rolling hour; 3 refusals in a row (Refuse, or a card left to expire) turn missions off
  — `missions: false` written to `remote-origin.json`, or held in memory until restart when it
  cannot be written. A started session resets the count; `busy`, the cap and Hameau's cancel do
  not count.
- **FR-8** (PLIC-31) Programs (What MI-9 must apply): claude and git at their known install paths
  (`~/.local/bin/claude.exe`; Git for Windows under Program Files or the per-user Programs
  folder) — never PATH, never a `.cmd`/`.bat` shim (`remote_origin::program`); git older than
  2.51.2 is refused `unsupported`. The session's marker pins the tool; every claude spawn of a
  remote session (turn, `/compact`, usage and context probes, create probe) runs the known path
  only: until its first turn has a thread, only while it is still the very file the card showed;
  afterwards the path alone, so Claude Code updating itself does not end an accepted session
  (`program::pinned_claude`). Remote Control stays refused for a remote session. A first turn
  that is not the plan's removes the worktree and its branch again.
- **FR-9** (PLIC-31) A cancel of a card the person had on screen counts as a refusal (FR-7), so
  cancelling each card just before it expires does not avoid the lockout.

## 5. Decisions on open questions (one place each)

| Question | Choice | Where |
|---|---|---|
| OS scope (Antoine) | Windows only in V1 | `remote_origin::launch::check_tool_on` |
| Codex / Grok with Francois | Refused (`MISSION_PROVIDER_UNAVAILABLE`) until MI-9 applies `codex-v1` (`verified: false`); Grok excluded on Windows | `neutralize::{CODEX,GROK}.verified` |
| Spec OQ 5 ticket pattern | Strict missions pattern | `launch::valid_ticket_key` |
| Spec OQ 6 branch | `mission/<KEY>`, refused when it exists | `git::mission_branch` |
| Missions switch | `missions` in `remote-origin.json`, off by default | `remote_origin::settings` |
| Plan fails before the card (branch exists, HEAD unreadable, ticket unreadable) | Card shown "blocked" with the reason, Refuse only — no new wire code | `mission::desk::Card::Blocked` |
| Launch refusal → wire code | plan/HEAD/branch → `changed`, git → `worktree`, policy → `unsupported`, session → `launch`, else `francois` | `mission::runtime::fail_code` |
| When is a mission `finished` | Its session is gone, or its first turn settled after running | `mission::desk::Desk::tick` |
| Start by keyboard | Pointer click only | `mission-card.ts::isPointerClick` |

## 6. Known gaps

- No Settings screen for the switch; the person edits `remote-origin.json`.
- `env` in the plan names, without values, what exists only once the session does: its caller
  identity (`FRANCOIS_SOCKET`/`_SESSION_ID`/`_SESSION_TOKEN`) and, with Hameau installed, the
  derived `HAMEAU_ROLE`/`_TEAM`/`_MISSION` declarations. The cap's window and the refusal count
  live in memory (a restart resets them; a written lockout survives it).
- Offers live in memory: after a restart `mission.wait` answers `MISSION_NOT_FOUND` (Hameau:
  `failed francois`), even for a session that started. The spec's 24 h holds only while the app runs.
- `finished` is seen only if a tick (a `mission.wait`, a card read) observes the turn running.
- Only the anonymous caller may call the `mission.*` verbs, but nothing on the pipe proves it is
  Hameau: a program of the same account that omits a session token — an agent's child included —
  is anonymous too. The card remains the barrier (mutual proof: spec open question 4). A blocked
  card holds the single slot until refused or expired.
- Through Francois only Claude Code launches today: Codex waits on `codex-v1` being applied
  (`neutralize::CODEX.verified`), Grok is excluded on Windows.
- `AppEnv::build`, `launch::resolve` / `start` and the React card are not run end to end in tests
  (fakes only).

## 7. Adverse tests (PLIC-30, MI-10)

Kept in `cargo test`, so they run in CI on `windows-latest` and `ubuntu-22.04` (`ci.yml`) and in
the release gate. Off Windows they assert the refusal (V1 is Windows-only), they are not skipped.

| What | Where |
|---|---|
| The ticket's request corpus on the pipe, end to end (parser → desk, real tool check): unknown fields, wrong types, extreme sizes, duplicate keys, `__proto__`, invalid ticket keys (`../`, spaces, confusables, lowercase, `ESP-0`, `ESP-12345678`, `ESP-1;rm`, `ESP-1$(x)`…), tools outside the list, Grok/Codex, a folder that is no project, a replayed id (open, cancelled, expired), a burst of 100, `wait`/`cancel`, an oversized frame. Every row: refused, no card, no launch | `cli/mission_adverse_tests.rs` |
| The marker from the pipe (`session.spawn`, `mission.offer`) and the webview (card inputs, `session_create`, settings patch); nothing clears it; a marked session is never an orchestrator caller | `cli/mission_adverse_tests.rs`, `session/remote_origin/adverse_tests.rs` |
| A project in `bypassPermissions`, profile `extraArgs` and system prompt, per tool | `session/remote_origin/adverse_tests.rs` (+ MI-9's per-adapter tests) |
| Trapped repositories (MI-6's traps, rewritten and generated at test time): git hooks + committed husky hooks, filter and LFS drivers, fsmonitor, submodule, partial clone (fails closed, no fetch), `.claude/settings{,.local}.json`, `.mcp.json`, `.codex/config.toml` (`notify`, MCP), `.grok/`, `.cursor/`. Control arms for the git traps, the lazy fetch and husky in the mission worktree; none for the submodule (never populated by `worktree add`) nor for `.codex/`/`.grok/`/`.cursor/` — Codex and Grok missions are refused before git runs, which is what those tests prove. Covers the launch's git, Francois's own git reads on the worktree after it, and the argv of a remote Claude turn | `session/remote_origin/trap_repo_tests.rs` |
| **Opt-in**: the real Claude Code CLI started in the trapped worktree with Francois's argv, temporary `CLAUDE_CONFIG_DIR`, fake key helper; only the person's own hook and key helper run | `FRANCOIS_TRAPS_CLI=1 cargo test opt_in_real_claude` (needs `claude` and `node`; not in CI) |
| **Opt-in** (PLIC-31): the shadowing binary — `git.exe`/`git.com`/`rg.exe`/`node.exe`/`git.cmd`/`git.bat`/`git.ps1` committed at the worktree root, the real `claude.exe`, `NoDefaultCurrentDirectoryInExePath` removed; control arm: the witness first on `PATH` fires. Claude Code 2.1.345: control 9 `git` calls, shadows none — no root-binary refusal needed | `FRANCOIS_TRAPS_CLI=1 cargo test shadow` (needs `claude.exe` and `rustc`; not in CI) |
| PLIC-31: session callers refused on `mission.*`; caps and lockout; Start from visibility; `version` without missions when off; the plan's argv = the builder's first turn; a forged pin; every remote claude spawn through the pin; git ≥ 2.51.2 | `cli/methods.rs`, `mission/desk_tests.rs`, `session/remote_origin/{launch_identity,program}_tests.rs` |

Defects the tests found, fixed with them:

- `session_trust_folder` and `mcp_decide` recorded folder trust / MCP approvals for a remote
  session (MI-6: never). Refused `REMOTE_ORIGIN_REFUSED` `consent`; the trust banner and the MCP
  approval row show nothing for it (`remote_origin::policy::{consent_guard, is_remote}`).
- Francois's own background `git status` (Changes panel, code explorer, GitHub page) rewrote the
  index of the mission worktree and so ran the repository's committed husky `post-index-change`
  hook. Every call through `diff::git::git` now runs with `GIT_OPTIONAL_LOCKS=0`
  (`BACKGROUND_GIT_ENV`), for every session: a background read never takes `index.lock`.
- A pipe request repeating a key was read last-value-wins; it is malformed now, on every verb
  (`cli::methods::has_duplicate_keys`). The hello frame is parsed as before.
- Defence in depth: a remote session is never an orchestrator caller of `session.spawn`, whatever
  its record says (`session::orchestrator_gate::caller_kind`).
