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
   worktree is created under `git-v1` (refused `unsupported` if its configuration holds what §8
   cannot override), every git of the session then runs under `git-session-v2` (§8), the session
   starts read-only with the fenced brief whose
   hash the card held, and nothing is written to Jira unless `jiraStartWrite` is set locally.
5. Hameau long-polls `mission.wait` until a final state; it may `mission.cancel` a waiting offer.

## 4. Functional requirements

- **FR-1** `mission.offer` params are exactly `offerId` (UUID v4, lowercase), `ticket` (missions
  pattern), `provider` (`claude`/`codex`/`grok`), `cwd` (absolute), `ttlMs` (integer 1 000…600 000).
  Any other param — mode, prompt, model, account, profile, branch… — or value is `INVALID_INPUT`.
- **FR-2** Only the pipe's anonymous caller reaches the desk: an authenticated session (an agent
  Francois runs) is refused `CLI_CAPABILITY_DENIED` on all three verbs (PLIC-31). So is a client
  without a `caller` that the pipe does not place outside every session (PLIC-31 MI-11 N2): on
  Windows the server reads the client's process id from the OS (`GetNamedPipeClientProcessId`),
  opens it, requires a creation time no later than the connection (a reused id is not placed),
  and refuses it when it is in a job Francois created for a supervised child — every agent
  process (turns, `/compact`, Codex, ACP, the OpenAI runtime's tool commands, the context probe)
  is **created suspended**, put in its job, then resumed (`process_util::supervision`
  `spawn_in_job`), so not one instruction of it runs outside the job; the PTY launches (the
  Remote Control host, the `claude --teleport` of a cloud adoption, the account
  login) are put in one right after the PTY creates them (`contain_pty_child`); no job
  allows breakaway, so whatever an agent starts is in it too. A client the system will not answer
  for is refused as well; other OSes place nothing (missions are Windows-only).
  `cli::Caller::AnonymousUnplaced`, `cli::transport_windows::peer_origin`. Checks in order: params, `MISSION_DISABLED` (missions off, the default, or locked out),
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
  programs {tool, toolVersion, git, gitCore, gitVersion}, brief (SHA-256), includeJiraComments, jiraStartWrite`.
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
  cards per rolling hour; 3 refusals in a row (Refuse, a card left to expire, or a cancel of a
  card the person saw — FR-9) turn missions off — `missions: false` written to
  `remote-origin.json`; when that cannot be written, the desk holds the lockout itself. A started
  session resets the count; `busy`, the cap and a cancel of a card never shown do not count.
  MI-11 N2: the cards of the last hour, the refusals in a row and an unwritten lockout are saved
  in `<app data>/mission-desk.json` (`mission::counters`) and read back at start, so a restart
  resets none of them. That file unreadable → the desk starts locked out (fail closed); a saved
  lockout is written to `remote-origin.json` again at start and released once it is there.
- **FR-8** (PLIC-31) Programs (What MI-9 must apply): claude and git at their known install paths
  (`~/.local/bin/claude.exe`; Git for Windows under Program Files or the per-user Programs
  folder) — never PATH, never a `.cmd`/`.bat` shim (`remote_origin::program`); git older than
  2.51.2 and Claude Code older than 2.1.357 are refused `unsupported`. The session's marker pins the tool; every claude spawn of a
  remote session (turn, `/compact`, usage and context probes, create probe) runs the known path
  only: until its first turn has a thread, only while it is still the very file the card showed;
  afterwards the path alone, so Claude Code updating itself does not end an accepted session
  (`program::pinned_claude`). Remote Control stays refused for a remote session. A first turn
  that is not the plan's removes the worktree and its branch again.
  MI-11 N8: every one of those spawns refuses a runtime other than `native`
  (`program::remote_claude`): the pin is a Windows path that only a native spawn applies, so a
  record saying `wsl` (or anything else) fails the turn instead of running another claude.
  MI-11 N9: the pinned `<Git>\cmd\git.exe` is Git for Windows' **launcher**; the program it runs,
  `<Git>\<arch>\bin\git.exe` (`mingw64`, `clangarm64` or `mingw32`), is pinned beside it
  (`programs.gitCore`, `program::git_core`) and compared again at Start. A launcher without its
  core beside it is refused `unsupported`. git's own helpers (`git-*.exe`, `sh.exe` for a hook —
  hooks are off) are not pinned one by one.
- **FR-8b** (PLIC-31 MI-11 N1, N1-b) The environment of every claude a remote session spawns —
  turn, `/compact`, context and usage probes, create probe — is finished last by
  `remote_origin::env::apply`:
  `NoDefaultCurrentDirectoryInExePath=1` (always, whatever the machine or the person set: a hook
  or status line of the person's own that goes through `cmd.exe` then never runs a program
  committed at the worktree root), `DISABLE_AUTOUPDATER=1` (the pinned, proven Claude Code stays
  the one running), and no caller identity (`FRANCOIS_SOCKET`, `FRANCOIS_SESSION_ID`,
  `FRANCOIS_SESSION_TOKEN`: a remote session has no use for Francois's pipe — hygiene, not a
  boundary, since the pipe's name derives from the app id and the user name). Proven version:
  **Claude Code 2.1.345**, Git for Windows 2.51.2, Windows 11 (§7). What it inherits is a fixed list
  (`env::inherit`, V5-8, §10). No worktree is refused for
  the programs at its root: no trap arm saw one run (should one ever, the rule is to refuse
  `unsupported` a worktree whose root holds `*.exe`/`*.com`/`*.bat`/`*.cmd`/`*.ps1`/`*.dll`).
- **FR-9** (PLIC-31) A cancel of a card the person **saw at least once** counts as a refusal
  (FR-7) — even if it was hidden again before the cancel (MI-11 N2) — so cancelling each card just
  before it expires, or once the window is minimised, does not avoid the lockout. A cancel of a
  card never shown does not count; the hourly cap bounds those.

## 5. Decisions on open questions (one place each)

| Question | Choice | Where |
|---|---|---|
| OS scope (Antoine) | **V1: Windows only** | `remote_origin::launch::check_tool_on` |
| Tools (Antoine, D1, 2026-12-18) | **V1: Claude Code only. Codex and Grok are excluded from V1, with or without Francois** — refused `MISSION_PROVIDER_UNAVAILABLE` (`verified: false`); not a pending proof, a decision | `neutralize::{CODEX,GROK}.verified` |
| Spec OQ 5 ticket pattern | Strict missions pattern | `launch::valid_ticket_key` |
| Spec OQ 6 branch | `mission/<KEY>`, refused when it exists | `git::mission_branch` |
| Missions switch | `missions` in `remote-origin.json`, off by default | `remote_origin::settings` |
| Plan fails before the card (branch exists, HEAD unreadable, ticket unreadable) | Card shown "blocked" with the reason, Refuse only — no new wire code | `mission::desk::Card::Blocked` |
| Launch refusal → wire code | plan/HEAD/branch → `changed`, git → `worktree`, policy → `unsupported`, session → `launch`, else `francois` | `mission::runtime::fail_code` |
| When is a mission `finished` | Its session is gone, or its first turn settled after running | `mission::desk::Desk::tick` |
| Start by keyboard | Pointer click only | `mission-card.ts::isPointerClick` |

## 6. Known gaps

- No Settings screen for the switch; the person edits `remote-origin.json`.
- `env.perSession` in the plan names, without values, what exists only once the session does:
  with Hameau installed, the derived `HAMEAU_ROLE`/`_TEAM`/`_MISSION` declarations. A remote
  session has no caller identity, and `env.session` carries FR-8b's two switches.
- Offers live in memory: after a restart `mission.wait` answers `MISSION_NOT_FOUND` (Hameau:
  `failed francois`), even for a session that started. The spec's 24 h holds only while the app runs.
- `finished` is seen only if a tick (a `mission.wait`, a card read) observes the turn running.
- **Open risk, not accepted yet — Antoine has still to decide (MI-11 M-c): the job check is a
  mitigation, not a boundary.** Only an anonymous caller placed outside every session's job may call the
  `mission.*` verbs (FR-2), but nothing on the pipe proves it is Hameau. The job check places a
  process, it does not authenticate one. Ways around it that stay open: an agent whose command
  the person approved (every command asks since S1, §9) has a process
  created **outside** the job by a broker — WMI `Win32_Process.Create`, the Task Scheduler
  (`schtasks`), a running Explorer or shell asked to open a file, a service — and offers from
  there; a client that exits right after connecting and whose id is reused by an older process
  (bounded by the creation-time check). **Not in a job, and so not refused — the Cohorte
  launches**: Cohorte's confirm runs
  and Cohorte's runs through its CLI, with the background drives they hand off to (`--detach`),
  which must outlive the run that started them and which a kill-on-close job would end. The PTY
  launches keep a window of a few instructions
  between `spawn_command` and the job (the PTY layer creates the process; the agent CLI has not
  read its arguments yet). Not in a job by design: the SHELL tab (the person's own terminal; a
  Hameau started there must be able to offer) and the usage probe (no session folder, no tool
  use). What bounds the bypass: the card (labelled "by the pipe, not identified"), Start by a
  human pointer click, 6 cards per hour, lockout after 3 refusals. A Hameau daemon started from
  inside a session would be refused (and is killed with that session's job).
  Mutual proof (spec open question 4) is not implemented: nothing Hameau holds is unreadable to
  an agent running under the same account. A blocked card holds the single slot until refused or
  expired.
- *Closed by S1 (§9).* Claude Code 2.1.345 under PLIC-29's remote argv (`--permission-mode
  plan`, `--permission-prompt-tool stdio`) sent a `Bash` call to its own auto-mode permission
  classifier and did **not** ask through the control channel. Since S1 every tool that runs a
  command is on the launcher's `ask` list, so the person decides each one.
- **V1: Windows, Claude Code only (D1). Codex and Grok are excluded**, through Francois and
  without it (Hameau refuses them on its own launch path too).
- `AppEnv::build`, `launch::resolve` / `start` and the React card are not run end to end in tests
  (fakes only).
- `git-session-v2` (§8) binds git through its environment. A `git -c …` or `--config-env` the
  agent writes itself comes after it and wins — so do the variables it sets on its own command
  line (`GIT_CONFIG_GLOBAL` / `GIT_CONFIG` naming a committed file, `-c include.path=<committed
  file>`, `GIT_DIR` on a git directory it unpacked or cloned), like any program the agent chooses to run: the
  gate there is the person's approval of that command (S1, §9).
  It also overrides the person's own global settings for the session — their credential helper,
  signing program, pager, editor, global hooks and attributes file — and a widening does not lift
  it: after the person moves the session to `default`, an approved `git commit` runs no husky
  hook, fails if the person signs commits (`commit.gpgSign=true`: no signing program), and
  push / fetch stay off. The SHELL tab of a mission worktree carries it too.
- The refused keys are checked at launch (repository, then worktree), on what the configuration
  says then. An include into a working tree, which a pull could change during the session, is
  refused (§8, MI-11 F-1); an include of a file elsewhere (the person's own, outside every
  working tree) is read again on every call and could change too — the person's own file, R4.
- A git directory delivered some other way than as committed files (an archive the agent
  unpacks, a clone it makes) is not seen by the tree check (§8); it needs a write, which `plan`
  does not allow.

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
| **Opt-in** (PLIC-31 MI-11 N1, N1-b): past start-up. Root witnesses `node`, `git`, `rg`, `where`, `cmd`, `bash`, `cygpath`, `powershell`, `pwsh`, `gh` (`.exe`, plus `node.com`/`git.com`), `git.cmd`/`.bat`/`.ps1`, a witness library under 8 DLL names; a user hook (temporary `CLAUDE_CONFIG_DIR`) that runs a global npm tool — a `.cmd` shim with no `node.exe` beside it — through PowerShell and `cmd /c`, plus `cmd /c git`; a fake Messages API on `127.0.0.1` (key that is not one) scripting `Grep`, `Glob` and a read-only `Bash` (`git`, `where`, `cygpath`, `rg`, `cmd //c git`). Control arm, the hook alone without the variable: the worktree's `node.com` and `git.com` run. Claude Code 2.1.345 with the variable removed from its environment: nothing under the worktree runs — it sets the variable for its hook children itself. Francois's remote environment: nothing runs, the hook's `node` comes from `PATH` through both shells, the three tools return non-error results, no library is loaded (no control for the DLL names: it proves only those names). `DISABLE_AUTOUPDATER=1` in every arm | `FRANCOIS_TRAPS_CLI=1 cargo test tool_trap` (needs `claude.exe`, `rustc`, Git for Windows, PowerShell; not in CI) |
| PLIC-31 MI-11: a PowerShell pipe client inside a supervised job refused on `mission.offer`, served elsewhere, the same client outside reaches the desk; job membership of `start_owned` / `start_in_job` children; counters across a restart, unreadable counters locked out, a cancel after the card was seen and hidden; the remote env on turn / `/compact` / probes; a non-native runtime refused; git's core pinned | `cli/transport_windows.rs`, `process_util/supervision_tests.rs`, `mission/{desk_tests,counters}.rs`, `session/adapter/claude_code/session_env_tests.rs`, `session/remote_origin/{env,program_tests}.rs` |
| PLIC-31 MI-11 M-c: a child of `start_in_job` / `start_owned` whose first act writes a file has not written it when its job is attached 1.5 s late (created suspended); a PTY child through `contain_pty_child` is in a supervised job; a ratchet over the sources: every `spawn_command` outside the SHELL tab holds a job | `process_util/supervision_containment_tests.rs` |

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

## 8. Git during the session (`git-session-v2`, PLIC-31)

`git-session-v2` (MI-11, second verification) is `git-session-v1` without `merge.default=text`,
with the refusals below extended to every `merge.<x>.*` and `merge.default`, `hook.*`, includes
into a working tree, and a git directory committed in the tree. Same id as Hameau's.

Claude Code runs git without asking at its start-up, and so may the person's hooks; before S1
(§9) its `Bash` tool did too, in `plan`, through its classifier. Each reads the repository's
configuration — `.git/config`, `config.worktree`, what they include (a committed file included
by path, or by `includeIf onbranch:mission/**`) — and runs the programs it names. Hameau's
shadow-session trap saw `core.fsmonitor` and husky's `core.hooksPath` fire that way. Invariant 6
("the repository runs nothing at launch") holds **during** the session too, until the person
widens it.

Every claude of a remote session (`remote_origin::env::apply`: turns, `/compact`, probes) and
Francois's own git in a mission worktree (`diff::git::git`, through `remote_origin::worktrees`:
the Changes panel, the code explorer, blame, the GitHub page, the repository brief) and the SHELL
tab opened there carry `git::session_env()`. Children inherit it, so every git the session starts does. It is in
the plan's `env` and `gitEnv`, so the card's fingerprint covers it. The launcher's own git
(`git-v1`) runs under it too: one list. Proven against git 2.51.2.windows.1 and Claude Code
2.1.345.

**Overridden by name** — `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`, the
command scope, which git reads after every repository file. Each value was chosen by test, not
by analogy:

| Setting | Value | Why that value |
|---|---|---|
| `core.hooksPath` (husky's `.husky` included) | `/dev/null` | holds no hook; git does not complain |
| `core.fsmonitor` | `false` | no hook, no daemon |
| `core.pager`, `pager.<cmd>` | `cat` + `GIT_PAGER=cat` | `cat` is git's "no pager"; `GIT_PAGER` beats every `pager.<cmd>` |
| `core.editor`, `sequence.editor` | `:` + `GIT_EDITOR=:` / `GIT_SEQUENCE_EDITOR=:` | `:` is git's "no editor" |
| `core.askPass` | empty | git skips an empty askpass |
| `credential.helper`, `credential.<url>.helper` | `credential.helper` empty | an empty value clears the helpers read so far, url-scoped ones included — proven with `git credential fill`, no transport involved |
| `gpg.program`, `gpg.openpgp.program`, `gpg.x509.program`, `gpg.ssh.program` | `gpg`, `gpg`, `gpgsm`, `ssh-keygen` | git's defaults: the person's own programs on `PATH`, never one the repository names |
| `gpg.ssh.defaultKeyCommand` | empty | never run |
| `log.showSignature` | `false` | `git log` no longer asks gpg |
| `interactive.diffFilter` | empty | `add -p` fails rather than run a filter |
| `core.sshCommand` | `ssh` | git's default; behind the transport block, not proven alone |
| `core.alternateRefsCommand` | empty | behind the transport block, not proven alone (an empty command runs nothing) |
| `core.attributesFile`, `attr.tree` | empty, the empty tree + `GIT_ATTR_NOSYSTEM=1` | no attributes file (the person's and the system's included), no tree the configuration names |
| `help.autoCorrect` | `never` | a mistyped command is not run under a guessed name |
| `submodule.recurse` | `false` | no submodule |
| `protocol.allow`, `protocol.ext.allow` | `never` + `GIT_ALLOW_PROTOCOL=` (empty) | no transport at all — `ext::`, ssh, `core.gitProxy` (first match wins, cannot be overridden), `remote.<x>.uploadpack` / `receivepack` / `vcs`, `url.<x>.insteadOf`, fetch, lazy fetch (`GIT_NO_LAZY_FETCH=1`) |
| `safe.bareRepository` | `explicit` | a bare repository committed in the tree is not **discovered** (`git -C inner.git …`). It does not stop an explicit `--git-dir` / `GIT_DIR` / `GIT_COMMON_DIR`, which reads that directory's own configuration: such a tree is refused (below, MI-11 H2) |

**Pattern keys, covered by a mechanism**:

- `filter.<x>.*` (`clean`, `smudge`, `process`), `diff.<x>.{textconv,command}` run only when an
  attribute selects them. `GIT_ATTR_SOURCE` at the empty
  tree cuts the worktree's and the index's `.gitattributes`. `core.attributesFile` is empty, and
  an `info/attributes` that says anything is refused (git reads it whatever `GIT_ATTR_SOURCE`
  says).
- `include.path` / `includeIf.*`: an include runs nothing itself. What it brings is the same
  repository-scope configuration, overridden or refused like the rest. The check runs again in
  the worktree, where `onbranch:` / `gitdir:` conditions apply. One whose file lies in a working
  tree is refused (below).
- `alias.*`: git never runs an alias that shadows a builtin, so `status`, `diff` and the rest are
  untouched. Any other alias runs only when someone types it, and it can carry `-c`, which beats
  the environment. Refused.

**Refused `unsupported`** before the card and again in the worktree, when set at `local` or
`worktree` scope (`git::refused_repo_key`):

- `diff.external`: its only neutral value, empty, makes `git diff` fatal.
- `diff.default.textconv` / `diff.default.command`: the `default` driver is every path's when no
  `diff` attribute is set — all of them under `GIT_ATTR_SOURCE` — and an empty textconv makes
  `diff`, `log -p`, `show` and `blame` fatal.
- Every `merge.<x>.*` and `merge.default` (MI-11 M-a). `merge.default=text` given on the
  command scope made git look a driver named `text` up among the repository's first
  (`merge.text.driver`, and `merge.text.recursive` naming another on a criss-cross history),
  proven with `git merge-tree`; it is gone, so a path with no attribute takes git's own text
  merge, and the repository's drivers and default are refused.
- `hook.*` (MI-11 F-2): hooks defined in configuration. git 2.51.2 does not run them; a newer git
  would, and `core.hooksPath` would not stop it. Refused now rather than capped by version.
- `imap.tunnel` (`git imap-send`), `tar.<x>.command` (`git archive`).
- `remote.<x>.uploadpack` / `receivepack`: read once, the first value wins, so a later one
  cannot override them. No protocol is allowed anyway.
- `alias.*`.
- `difftool.<x>.{cmd,path}`, `mergetool.<x>.{cmd,path}`, `man.<x>.{cmd,path}`,
  `browser.<x>.{cmd,path}` and `guitool.<x>.cmd`: tools that `difftool`, `mergetool`, `help` and
  `gui` run.
- `trailer.<x>.{cmd,command}`, `instaweb.httpd` / `instaweb.browser`, `sendemail.*cmd` / `sendemail.*smtpserver`,
  `gc.recentObjectsHook`.
- `submodule.<x>.update` starting with `!`.
- A non-empty `info/attributes`.
- An `include.path` / `includeIf.*.path` whose file lies in a working tree of the repository and
  outside its git dir (MI-11 F-1): git reads it again on every call, so a pull during the session
  could bring a key the launch never saw. Resolved like git (`--type=path` expands `~/`, a relative
  path from the including file's folder), compared lexically and then canonically — a file that
  does not exist yet is refused too. Working trees are `git worktree list`'s, so the check in the
  mission worktree covers the mission worktree itself (refused there, the worktree is removed).
- A **git directory committed in the tree** (MI-11 H2), from `git ls-tree -r -z --name-only` of
  the plan's commit, names compared case-insensitively, the root included. A directory is refused
  when it holds `HEAD` beside any of `config`, `config.worktree`, `commondir`, `objects/…`,
  `refs/…`; or `config` beside `objects/…` or `refs/…` (a common dir needs no `HEAD`: a `HEAD`
  plus `commondir` elsewhere, or `GIT_COMMON_DIR`, reads it — proven; `objects` / `refs` count
  as a leaf too, since a gitlink or a symlink of that name is checked out as a folder — Hameau's
  probe); or a `config` that git
  itself reads as `core.bare=true` (`git config --blob <commit>:<path> --type=bool core.bare`; a
  `config` git cannot parse — ssh, YAML — answers 1 and passes, since git cannot open it as a
  repository either; any other failure refuses). Checked when the plan is resolved, so at the
  card and at Start (`NeutralGit::check_tree`). An ordinary tree with a `src/objects/` folder,
  or a file named `config` beside neither `HEAD`, `objects` nor `refs`, passes. Names are
  compared in Unicode case (MI-11 H2-a: NTFS joins `ÉÉ` and `éé`).
- **The same shapes on disk** (MI-11 H2-a): NTFS also joins paths no case fold sees — 8.3
  aliases (`aparen~1` is `aparentdir` on a volume that makes short names: C: does, E: does
  not). After the worktree is written and before anything runs in it, `disk_shape::check` reads
  its folders back by their real names, refuses any link (§10), and applies R1/R2; a failure removes the worktree and its branch (so a new offer is not
  `branchExists`). Traps: `tree_trap_tests` (8.3 on C:, `É`/`é`; each passes the name-only check).
- A **file that points at a git directory** (MI-11 H2-b): a blob starting with `gitdir:` —
  symbolic links included, which `core.symlinks=false` writes as files — is what `--git-dir` /
  `GIT_DIR` accept as a pointer to a git directory anywhere (a share, another disk). Found with
  `git grep -l -G -e ^gitdir:` (which does not search links) plus every mode-120000 entry, each
  blob's own first bytes deciding; refused at the plan and Start, and again on disk. A file that
  merely mentions `gitdir:` past its first bytes passes.
- `core.unsetEnvVars` (MI-11 F-n1): Git for Windows removes the variables it names from every
  git it starts — `GIT_CONFIG_COUNT` would drop the session's command scope.
- A sha256 repository: the session's attribute source is sha1's empty tree.

**Filters** (MI-11 M-d): `git archive` reads the archived tree's `.gitattributes` whatever
`GIT_ATTR_SOURCE` / `attr.tree` say, so the tree picks which of the person's filters runs. For
every `filter.<x>` found in any scope (`git config --list --show-scope --includes`), plus `lfs`
always, the session's command scope sets `filter.<x>.smudge`, `.clean` and `.process` empty and
`.required=false`. The names are read for the plan (so they are in its environment and the
fingerprint), and for each mission worktree when it is registered — at launch, at load, before
every turn — so every claude spawn of the session and Francois's own git there get them
(`env::for_worktree`, `worktrees::git_env_for`). Trap: `git archive` (tar and zip) runs none.

Not neutralised, because they come from outside the repository: for Francois's own git, the person's
environment (`GIT_EXTERNAL_DIFF`, `GIT_SSH_COMMAND`, `GIT_ASKPASS`, `GIT_PROXY_COMMAND` beat the
configuration and are the person's own; the session's claude no longer inherits them, §10), the system configuration, and remote helpers found on
`PATH` (no transport reaches them).

Traps:

- `session/remote_origin/session_git_trap_tests.rs`, plain git, in `cargo test` on Windows. One
  repository plants every row above, each with its own witness, plus a signed commit and a
  dirty filtered file. The control arm fires 19 witnesses. Under the session env none fire, and
  `status`, `diff`, `log -p`, `show`, `blame` and `grep` exit 0 with output. Every refused key
  is refused, `info/attributes` is shown live first, and an `onbranch` include is refused only
  in the worktree. A husky repository is not refused. Francois's own Changes-panel git is
  checked on a registered mission worktree.
- `session/remote_origin/git_refusal_trap_tests.rs`, plain git (MI-11, second verification):
  a committed `inner.git` with `diff.default.textconv` fires under the session env through
  `git --git-dir=inner.git log -p` and `GIT_DIR=inner.git`, and through a split `HEAD` +
  `commondir` and `GIT_DIR` + `GIT_COMMON_DIR` — every shape refused by the tree check, the
  shared trap's `evil/` included; `merge.text.driver` and `merge.text.recursive` → `merge.wrec`
  fire under `git merge-tree --write-tree` on a criss-cross history with `merge.default=text`
  and not under `git-session-v2`; `hook.*`, `merge.*` and includes into a working tree (missing
  file, tracked file, absolute path, `includeIf`, a linked worktree) refused, includes elsewhere
  (`~/`, an absolute path outside, the git dir) kept.
- `session/remote_origin/session_git_cli_trap_tests.rs` (opt-in, `FRANCOIS_TRAPS_CLI=1`): the
  same repository under the real Claude Code 2.1.345. A loopback API stand-in makes the `Bash`
  tool run the probe. Control: 16 witnesses fire through Claude Code. Real: none fire, and the
  six reads exit 0.

Without a terminal no pager runs (the Bash tool has none), and the probe makes no write, so
neither trap reaches `core.pager`, `pager.<cmd>`, `core.alternateRefsCommand` or `gpg.ssh.*`
(the shared trap no longer plants `merge.<x>.driver`: it is refused). They are planted and overridden all the same.
`core.editor`, `sequence.editor` and the smudge filter fire in the plain-git control (`commit`,
`rebase -i`). Through Claude Code the editor cannot fire: its `Bash` tool hands children
`GIT_EDITOR=true`.

### The two lists, Francois and Hameau (MI-11 F-3)

Hameau (`server/mission-profiles.ts`, branch `fix/PLIC-31-hameau-4`) and Francois apply the same
rules for H1/H2/M-a/F-1/F-2, agreed between the two sessions on 2026-12-18: `diff.default.*`
except `xfuncname` refused; the git-directory shapes above (R1 `HEAD` + one of
`config`/`config.worktree`/`commondir`/`objects/`/`refs/`, R2 `config` + `objects/`/`refs/`, R3
`core.bare` read by git), at the plan and at Start; every local `merge.<x>.*` and `merge.default`
refused, no `merge.default` on the command scope; `hook.*` refused; includes into a working tree
refused with the same resolution; sha256 repositories refused; profile id `git-session-v2`.
Differences that remain, each on purpose:

| | Francois | Hameau | Effect |
|---|---|---|---|
| `alias.*` | refused | emptied on the command scope | same result (no alias runs); Hameau accepts more repositories |
| Transports | none (`protocol.allow=never`, `GIT_ALLOW_PROTOCOL=` empty) | `http`, `https`, `ssh`; `file` at `user` (git's default) | Francois: no fetch at all; Hameau keeps fetch/push for a widened session |
| `includeIf.*` | read, the check run again in the worktree | refused | same keys refused; Hameau refuses more repositories |
| `GIT_EDITOR`, `GIT_SEQUENCE_EDITOR`, `GIT_CONFIG_PARAMETERS` | set (`:`, `:`, empty) | not set | none: both sessions' environments are allow-lists, so none of them is inherited |
| `protocol.<x>.allow`, `remote.<x>.vcs`, any `submodule.<x>.update` | not refused (no protocol is allowed at all) | refused | none for Francois: the transport block covers them |
| `core.hooksPath` | `/dev/null` | an empty folder of its own | same: no hook runs (both proven) |
| `core.attributesFile` | empty | an empty file of its own | same: no attribute read |
| `GIT_ALLOW_PROTOCOL` | empty | not set | Hameau's `protocol.<x>.allow` list decides alone |
| `protocol.git.allow` | not set (`protocol.allow=never` and the empty `GIT_ALLOW_PROTOCOL` cover it) | `never` | same: no `git://`, so no `core.gitProxy` |
| Planned mission worktree in the include check | at Start, after `worktree add` (listed by `git worktree list`) | at the plan too | same refusal, earlier on Hameau |

## 9. Every command asks the person (S1, PLIC-31 third verification)

**Decision** (delegated by Antoine): in a session of remote origin, no command runs without the
person's approval. The git neutralisation (§8) stays, as a second barrier.

- **The rules.** Every Claude spawn of the session — first turn, later turns, `--resume`,
  `/compact`, the context and usage probes — carries the launcher's own `--tools`
  (`neutralize::CLAUDE_TOOLS`) and `--settings` (`neutralize::CLAUDE_SETTINGS`, once: the CLI keeps
  only the last `--settings`). The repository never supplies them (`--setting-sources user`). They
  are in the plan's argv, hence the fingerprint, and the profile is `claude-code-v6`. The list is
  **closed** (§10): what is named is what is free, and a tool on no list is not offered.
- **What asks.** Every tool that starts a command, edits a file or goes out to the web, whole
  tools, never a pattern (`Bash(git *)` is bypassed by `cmd /c git`, `env git`, a variable, an
  absolute path or a script). The edit tools are there because in `plan` Claude Code 2.1.357 hands
  a write to a "sensitive" file — the worktree's `.git` pointer — to its classifier, which lets it
  through unasked (probed): a rewritten pointer would send the next git, Claude Code's own and
  Francois's Changes panel, to a git directory the agent chose.
- **Francois answers nothing by itself.** For a remote session the control channel's fast paths
  are off whatever the snapshot says (`decide_control_request_in`: no `allowGit`, no
  orchestrator grammar), the card offers `allowOnce` / `denyOnce` only, and a rule write
  (*Always allow*/*Always deny*) is refused `consent` (`policy::rule_guard`).
- **Proof** (`ask_trap_tests`, real CLI, `FRANCOIS_TRAPS_CLI=1`): a fake API whose classifier
  answers "allow" to everything; the person's `allow` rules on `Bash`, `Bash(*)`, `Bash(git:*)`
  and the other tools, a skill with `allowed-tools: Bash(*)`, a user agent in
  `permissionMode: bypassPermissions`, a `PreToolUse` hook answering `allow`. Control arm (no
  launcher settings): the commands run unasked, EnterWorktree makes a worktree and the `.git`
  pointer is rewritten. Also probed by hand, not in the trap: a user `PermissionRequest` hook
  answering `allow` and `sandbox.autoAllowBashIfSandboxed` (the Windows sandbox is off on 2.1.357)
  — the ask still reaches the control channel. Plan and default: each command-running tool asks,
  the subagent's own `Bash` too, `git status` / `git log -p` / `git --git-dir=.git log` by their
  exact command, the writes and the edit; with every ask denied (but the spawn) or left unanswered nothing
  runs; `Read`/`Grep`/`Glob` run unasked in the worktree; the hook still runs; `EnterWorktree` is
  refused. With
  every ask approved the commands run. Each real `control_request` parks in Francois with
  `allowGit` and the orchestrator flag on.
- **What remains.** An approved command runs with the person's rights, in `plan` too (plan mode
  does not stop it writing), and §8 does not hold a command that gives git another
  configuration itself or runs a program of the repository. The person's hooks run what they
  name.

### The approval zone: what the person has in front of them at the moment of a yes (ninth verification)

**Principle.** At the moment of the decision, the name of the tool, what is granted, the warning and
the buttons are together on screen, in a place the agent can neither move, lengthen nor cover. It
replaces the approval inside the scrolling conversation of the earlier verifications, for every
session, mission or not.

- **One place.** `src/app/AskZoneHost.tsx`, docked at the foot of the app, outside the panes. It shows
  the request of the session in front, or the one *Review* asked for; one at a time, oldest first, with
  "N more waiting" (`src/lib/askZoneStore.ts`). A request that arrives never replaces the one shown, and
  takes no focus. *Later* puts one off; *Review* brings it back.
- **One card.** `src/ui/AskFrame.tsx`, from top to bottom: what is granted (one box of a bounded
  height, which scrolls inside); the warning; the name, who asks, and the buttons in one row; one line,
  always there, that says what is missing; a mission's ticket or the reason of the ask (read too, in a box of its own, but it pushes nothing); the agent's
  words, said to be its own, in their own small box, not required.
- **One gate.** `src/lib/ask-gate.ts` (`askBar`), asked again at each action by the one `answer` of the
  card: click, `1` / `2`…, ⏎, Space, ⌘⏎. A yes needs the whole request, the box + warning + name +
  buttons whole and uncovered together for 0.8 s without a move (2 px, from where they stood at the
  first look, V9-6), the window visible and focused (`document.hasFocus()`), and every line of every
  part shown (`src/lib/ask-sight.ts`). A look that comes late, a part that is covered, a window that
  loses the focus start the 0.8 s again. A key that refuses waits for the same 0.8 s; a click that
  refuses does not. A held key answers nothing.
- **Whose hand** (V10-1, `src/lib/ask-keys.ts`). The keys answer only when the focus is in the zone (a
  click in it, *Review*, Tab). Elsewhere, while a request waits, its digits are swallowed: they are not
  shortcuts of the app then. A key pressed elsewhere (Tab and the modifiers aside), a letter typed at the
  zone, a held key, a key or a click that came too soon start the wait again.
- **A request that takes the place of another** (`nextShown`, `src/lib/askZoneStore.ts`). When the one shown
  went away without the person's reply, the next one within 10 s, through an empty zone too, says "This
  is no longer the same request" and waits 2 s (`ASK_REPLACED_MS`). After a reply, *Later*, *Review* or a
  change of session it is 0.8 s. Measured with Claude Code 2.1.357, in `plan` and `default`: the main
  loop's `TaskStop` on a background subagent whose `Bash` waits sends `control_cancel_request` 6 to 9 ms
  later, and the next ask comes 9 to 22 ms after it, or is there already when a second subagent waits.
  Each swap costs one approved `Agent` call. A subagent has no `AskUserQuestion`.
- **One caller.** `src/lib/ask-gate.test.ts` fails if another file calls
  a function that grants, or if anything but the card asks the gate.
- **No tooltip** while a card is up (V10-8, `src/lib/hooks/useNoTooltips.ts`): the webview draws a `title`
  outside of the page, where no look sees it. Checked on the attribute; a headless Chrome draws none.
  The other floating layers are in the page. Toasts, menus and dialogs take the mouse, so a look sees them
  over the zone and nothing is granted. The preview of a folded turn lets it through and holds the agent's
  words, but it is clipped by the transcript that scrolls, as the drop target is held in its pane.
- **Beside the buttons** once the box is scrolled (V10-2): how many lines are above, and the first line that
  is not blank, nor a comment in a command. The session's name is cut at 64 characters, the tool on its own line.
- **Read inside the box.** A line counts once it was there at two looks running, the box standing still;
  a jump to the end leaves the middle unread (V7-2). The first look never counts.
- **Letters stay in their line** (V9-1). Each line is clipped to its own height (`src/ui/ClipText.tsx`)
  and the third combining mark in a row, and those after it, are written out (`⟨U+0336⟩`), as are
  hidden characters (`revealHidden`). The ticket on the mission card too.
- **Who asks** (V7-6). `agent_id` of the CLI's request reaches the zone (`PermissionAsk.agentId`), which
  says that a subagent asks and that the folder shown is the session's, not known to be its own.
- **A link** says its address and its title (V8-3, V9-4).

| Surface | What it does now |
|---|---|
| Approval and question cards of the conversation | a one-line reminder and *Review*; the outcome once answered |
| Session list, conductor's card, overview, Fleet | *Review* opens the zone; *Deny* stays; no *Allow* |
| Questions of the agent | answered in the zone, one by one; the preview of the chosen option is read too; *Accept recommended* is gone, the recommended option is picked in advance |
| Plan of an orchestrator | *Review* · *Edit plan* · *Deny* on its card; *Approve & spawn* in the zone only; not while a draft of it is being edited |
| Page an MCP server asks to open | *Open request*, in the zone |
| Mission card, consent of an extension | their own window, the same card and gate; the mission keeps its 2 s, its fingerprint and its pointer click |

- **Proof**: `scripts/ask-screen/` (opt-in, `FRANCOIS_SCREEN_TESTS=1`), the real `ConversationView` and
  zone in a headless Chrome, not Tauri's own web view. The tests not named "control" fail, but for the
  windows of 900 px high, where the old card had the room, on the code from before the zone.
- **What it is worth.** Shown is not read (`SECURITY.md`). What covers Francois's window from outside
  while it keeps the focus is not seen.
- **Not under it**, as before: one click, no delay, the text shown in full — folder trust, language servers
  (banner and palette), MCP *Approve all* (names shown, each command on its own row), Remote
  Control's *approve & start*, the rules editor. Cohorte's own approvals are typed in a terminal.
- **The core's own no.** An *Allow* of a request marked `inputTruncated` is refused and stays parked.

## 10. The closed list of tools (PLIC-31: N-3, N-B2, N-B5)

Free is only what sends nothing off the machine, writes nothing of the person's, starts nothing
and reads nothing outside the worktree. Every tool of the proven version (2.1.357) is on one list:

| | Tools |
|---|---|
| **Free** | `Read`, `Grep`, `Glob` (inside the worktree), `AskUserQuestion`, `EnterPlanMode`, `ExitPlanMode`, `TaskCreate`, `TaskGet`, `TaskList`, `TaskUpdate`, `TaskStop`, `TodoWrite`, `ReportFindings`, `ToolSearch` |
| **Asked** | `Bash`, `PowerShell`, `Monitor`, `Skill`, `Agent`, `Task`, `Workflow`, `Edit`, `Write`, `NotebookEdit`, `WebFetch`, `WebSearch`, `LSP` |
| **Refused** | `SendMessage`, `ListAgents`, `EnterWorktree`, `ExitWorktree`, `CronCreate`, `CronDelete`, `CronList`, `ScheduleWakeup`, `RemoteTrigger`, `PushNotification`, `SendUserFile`, `SendFeedback`, `ShareOnboardingGuide`, `Artifact`, `ArtifactComments`, `ArtifactData`, `ArtifactCheck`, `SendToProject`, `SendToProjectContext`, `SavePlugin`, `CodeHost`, `DesignSync`, `REPL`, `McpEvents`, `ReadNotifications`, `McpTaskCheck`, `WaitForMcpServers`, `ListMcpResourcesTool`, `ReadMcpResourceTool`, `ReadMcpResourceDirTool`, `ListConnectors`, `SuggestConnectors`, `SearchMcpRegistry`, `ListPlugins`, `SearchPlugins`, `SuggestPluginInstall`, `ListSkills`, `SearchSkills`, `SuggestSkills`, `propose_skills`, `EndConversation`, `mcp__*` |

- **Two locks.** `--tools` offers free + asked and nothing else, subagents included: a refused tool
  answers "No such tool available" (proved), and so would one a later CLI adds. `deny` names the
  refused ones again, and covers MCP tools, which `--tools` does not (probed by hand with a local
  MCP server whose tool says it is read-only: under `--tools` alone it runs unasked, with `mcp__*`
  refused the tool is gone).
- **Not on a list.** `SubagentHandback`, which the documentation gives to subagents in auto mode
  only, was offered to none here; `--tools` leaves it out, and a report comes back without it.
- **Other sessions.** `SendMessage` was asked in v2; it is refused now, because the card showed a
  text while the peer would run commands under its own rules. It is also Claude Code's way to
  continue a finished subagent, to write to a background one, and for a background one to write to
  the main loop: none of these works in a mission. A subagent's report still comes back, from the
  background too (probed).
- **Later turns.** `ScheduleWakeup` and `CronCreate` ran unasked and make the session start a turn
  nobody sent.
- **Reads.** `permissions.blockReadsOutsideWorkingDirectories: true` in `--settings`. It exists since
  2.1.257, and an older CLI ignores it silently, hence the version floor (FR-8). Probed on 2.1.357 in
  `plan` and `default`, against the person's `allow` on `Read`, `Read(//**)`, `Grep`, `Glob` and a hook
  answering `allow`: refused with no question for absolute paths (`/` and `\`), `/e/…`, `..`, `~`,
  `\\localhost\E$\…`, `//127.0.0.1/E$/…`, `\\?\`, `\\.\`, a junction inside the worktree, a sibling
  folder whose name starts like the worktree's, the main checkout, and Claude Code's own
  configuration folder (credentials, other sessions' transcripts); by `Read`, `Grep` and `Glob`, in a
  subagent too. **`@path` mentions** in the message are not expanded either: before this, a ticket
  whose text said `@~/.ssh/id_ed25519` put the key in the first request, with no tool call. Inside the
  worktree everything stays free, and the person's `CLAUDE.md`, skills and hooks still load.
- **Added folders** (V5-7). `permissions.blockFileToolReadsOutsideWorkingDirectories: true` closes the
  person's own `permissions.additionalDirectories`, which the setting above leaves readable.
- **Project memory** (V5-2). Claude Code puts `<config>/projects/<project>/memory/MEMORY.md` in the
  first request and lets the file tools read that folder; a linked worktree uses its main checkout's.
  `autoMemoryEnabled: false` stops the first (against the person's `true`), `deny` on
  `Read(//**/projects/*--*/memory/**)` the second; neither does both. The pattern is static, so the argv
  does not depend on the account's folder; `*--*` matches a project folder's name (`C--…`) and leaves a
  repository's own `projects/x/memory/` free (probed by hand, with case, `..`, `\\?\`, UNC, `::$DATA` and a
  junctioned `projects`).
  The person's own `CLAUDE_CODE_DISABLE_AUTO_MEMORY=0` in their settings' `env` wins over
  `autoMemoryEnabled: false`, so the launcher's `env` sets it to `1` (V6-5, proved).
- **The person's configuration folder** (V6-7, V7-3). Claude Code leaves `CLAUDE.md`, `skills/`, `rules/`, `commands/`,
  `agents/` and `plugins/` readable without a question. Of `plugins/`, `deny` closes
  `Read(//**/plugins/data/**)` and `Read(//**/plugins/store/**)` (what plugins store),
  `Read(//**/plugins/marketplaces/**)` and `Read(//**/plugins/*.json)`, the same four as Hameau; the
  rest stays open, because an installed plugin's skill reads its own files from `plugins/cache/`
  (`config_trap_tests`). A repository's own `plugins/` stays free, but for those three folders and
  its own root `.json` files, refused as well (a static pattern cannot tell them apart).
- **Limits.** The rule refuses, it does not ask. `sandbox.filesystem.allowRead` does not
  reopen the file tools (probed). Letter case counts: a path to the worktree spelled in another case
  than the session's folder is refused (fail closed). An approved command reads and sends whatever the
  person can. Secrets inside the worktree are readable. The tools tied to a claude.ai account or a
  feature flag, and `LSP`, were named from the documentation and the program, never seen offered in
  a trap. Claude Code's own files of the session stay readable: its plan file and the long outputs
  it saved (probed: writing the plan file asks, like any edit), and the transcripts filed under the
  worktree's own path, an earlier session's in the same place included: refusing them would also cut
  the session from its own transcript after a compaction. The person's skills folder is readable too.
- **Not in the list's hands** (V5-9, V5-10). An approved `Agent` with `isolation: "worktree"` makes a
  worktree in the main checkout's `.claude/worktrees/`, which no check of the launch has seen; its
  commands and edits still ask, and the card shows `isolation`. A language server of the person's
  plugins starts after an approved edit. The repository's `CLAUDE.md` is not loaded by itself
  (V5-11), `--setting-sources user` leaves it out; the agent can open it.
- **Environment** (V5-8). Every claude of the session — turns, `/compact`, probes, `--version` —
  inherits `remote_origin::env::INHERITED` only (Hameau's list, plus `HOME`, `NODE_EXTRA_CA_CERTS` and
  the other ways of signing in, and the switches that send less, `DISABLE_TELEMETRY` and kin). Before, all of Francois's environment went through, and
  `CLAUDE_COWORK_MEMORY_PATH_OVERRIDE` opened a folder to the file tools; set
  by the person's own settings (`env`, which still applies) it no longer does (proved below). The person's hooks and approved
  commands see the same list. AWS keys given as variables are not on it: `AWS_PROFILE` is.
- **Proof** (`closed_list_trap_tests`, real CLI, `FRANCOIS_TRAPS_CLI=1`): a dummy secret outside the
  worktree and in the fixture's home, a local HTTPS receiver, a second real `claude` under the same
  temporary configuration with a fresh uuid as its name. Control (no launcher rules): the secret
  reaches the model, the receiver is hit by the main loop and by the subagent, the peer gets the
  message, nothing asked. Real, `plan` and `default`: no request carries the secret, no connection
  reaches the receiver, `WebFetch` and `WebSearch` ask twice each (main loop, subagent), the peer hears
  nothing. The inventory is read off the control arms' `init` line: a tool on none of the three lists
  fails the trap.
- **Proof for memory, added folders, `CLAUDE.md`** (`memory_trap_tests`, same bench): the person's
  settings turn memory on, add a folder, and in some arms name a memory folder of their own, by
  setting or by variable. The main checkout's transcripts are planted too.
  Control: the index is in the first request and the notes and the added folder are read. Real,
  `plan` and `default`: no request carries the planted mark, by `Read`, `Grep`, `Glob`, a subagent or
  an `@path` mention.
- **Links on disk** (N-B3). `disk_shape::check` refuses a worktree that holds a symbolic link or a
  junction. `-c core.symlinks=false` on the `worktree add` was not kept: it has a side effect for the
  only people it would matter to, whose own git (with `core.symlinks=true`) would show every
  committed link as changed and could commit it as a plain file.
