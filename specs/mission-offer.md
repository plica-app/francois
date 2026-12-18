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
   cannot override), every git of the session then runs under `git-session-v1` (§8), the session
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
  process (turns, `/compact`, Codex, ACP, the OpenAI runtime's tool commands, the Remote Control
  host in its PTY) starts in one, with no breakaway, so whatever an agent starts is in it too. A client the system will not answer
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
  programs {tool, git, gitCore, gitVersion}, brief (SHA-256), includeJiraComments, jiraStartWrite`.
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
  2.51.2 is refused `unsupported`. The session's marker pins the tool; every claude spawn of a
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
  **Claude Code 2.1.345**, Git for Windows 2.51.2, Windows 11 (§7). No worktree is refused for
  the programs at its root: no trap arm saw one run (should one ever, the rule is to refuse
  `unsupported` a worktree whose root holds `*.exe`/`*.com`/`*.bat`/`*.cmd`/`*.ps1`/`*.dll`).
- **FR-9** (PLIC-31) A cancel of a card the person **saw at least once** counts as a refusal
  (FR-7) — even if it was hidden again before the cancel (MI-11 N2) — so cancelling each card just
  before it expires, or once the window is minimised, does not avoid the lockout. A cancel of a
  card never shown does not count; the hourly cap bounds those.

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
- `env.perSession` in the plan names, without values, what exists only once the session does:
  with Hameau installed, the derived `HAMEAU_ROLE`/`_TEAM`/`_MISSION` declarations. A remote
  session has no caller identity, and `env.session` carries FR-8b's two switches.
- Offers live in memory: after a restart `mission.wait` answers `MISSION_NOT_FOUND` (Hameau:
  `failed francois`), even for a session that started. The spec's 24 h holds only while the app runs.
- `finished` is seen only if a tick (a `mission.wait`, a card read) observes the turn running.
- Only an anonymous caller placed outside every session's job may call the `mission.*` verbs
  (FR-2), but nothing on the pipe proves it is Hameau. The job check places a process, it does
  not authenticate one. Known ways around it, each needing a command the person approved (R4):
  having a process created **outside** the job on the agent's behalf (WMI
  `Win32_Process.Create`, the Task Scheduler, a running Explorer asked to open a file, a
  service); a client that exits right after connecting and whose id is reused by an older
  process (bounded by the creation-time check). Not in a job, so not refused from there: the
  SHELL tab (the person's own terminal), the `claude --teleport` run of a cloud adoption, Cohorte
  runs, the account login, and the usage / context probes (slash commands, no tool use). A
  Hameau daemon started from inside a session would be refused too (and is killed with that
  session's job). The card remains the barrier.
  Mutual proof (spec open question 4) is not implemented: nothing Hameau holds is unreadable to
  an agent running under the same account. A blocked card holds the single slot until refused or
  expired.
- Claude Code 2.1.345 under a remote session's argv (`--permission-mode plan`,
  `--permission-prompt-tool stdio`) sends a `Bash` call to its own auto-mode permission
  classifier (one more Messages API request, on the session's account) and does **not** ask
  through the control channel: no approval card is shown for it, whether the classifier allows or
  blocks it (seen in the tool-phase trap, §7, with a fake API answering the classifier and a
  temporary configuration that sets no permission defaults). The
  read-only ceiling therefore rests, for `Bash`, on Claude Code's plan mode and that classifier,
  not on an approval by the person. Not changed here; to decide.
- Through Francois only Claude Code launches today: Codex waits on `codex-v1` being applied
  (`neutralize::CODEX.verified`), Grok is excluded on Windows.
- `AppEnv::build`, `launch::resolve` / `start` and the React card are not run end to end in tests
  (fakes only).
- `git-session-v1` (§8) binds git through its environment. A `git -c …` or `--config-env` the
  agent writes itself comes after it and wins, like any program the agent chooses to run: the
  gate there is the session's mode (and, for `Bash` in `plan`, Claude Code's classifier above).
  It also overrides the person's own global settings for the session — their credential helper,
  signing program, pager, editor, global hooks and attributes file — and a widening does not lift
  it: after the person moves the session to `default`, an approved `git commit` runs no husky
  hook, fails if the person signs commits (`commit.gpgSign=true`: no signing program), and
  push / fetch stay off. The SHELL tab of a mission worktree carries it too.
- The refused keys are checked at launch (repository, then worktree). An `include.path` that
  points into the main checkout reads that file at each git call, so a later change there (a
  pull in the person's own checkout) could bring in a refused key during the session.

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

## 8. Git during the session (`git-session-v1`, PLIC-31)

Claude Code 2.1.345 runs read-only git commands without asking, even in `plan` (its start-up, the
`Bash` tool through its classifier), and so may the person's hooks. Each reads the repository's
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
| `merge.default` | `text` | git's own merge for a path with no attribute |
| `help.autoCorrect` | `never` | a mistyped command is not run under a guessed name |
| `submodule.recurse` | `false` | no submodule |
| `protocol.allow`, `protocol.ext.allow` | `never` + `GIT_ALLOW_PROTOCOL=` (empty) | no transport at all — `ext::`, ssh, `core.gitProxy` (first match wins, cannot be overridden), `remote.<x>.uploadpack` / `receivepack` / `vcs`, `url.<x>.insteadOf`, fetch, lazy fetch (`GIT_NO_LAZY_FETCH=1`) |
| `safe.bareRepository` | `explicit` | a bare repository committed in the tree (its `config`, `info/attributes`, hooks) is not opened |

**Pattern keys, covered by a mechanism**:

- `filter.<x>.*` (`clean`, `smudge`, `process`), `diff.<x>.{textconv,command}`,
  `merge.<x>.driver` run only when an attribute selects them. `GIT_ATTR_SOURCE` at the empty
  tree cuts the worktree's and the index's `.gitattributes`. `core.attributesFile` is empty, and
  an `info/attributes` that says anything is refused (git reads it whatever `GIT_ATTR_SOURCE`
  says).
- `include.path` / `includeIf.*`: an include runs nothing itself. What it brings is the same
  repository-scope configuration, overridden or refused like the rest. The check runs again in
  the worktree, where `onbranch:` / `gitdir:` conditions apply.
- `alias.*`: git never runs an alias that shadows a builtin, so `status`, `diff` and the rest are
  untouched. Any other alias runs only when someone types it, and it can carry `-c`, which beats
  the environment. Refused.

**Refused `unsupported`** before the card and again in the worktree, when set at `local` or
`worktree` scope (`git::refused_repo_key`):

- `diff.external`: its only neutral value, empty, makes `git diff` fatal.
- `diff.default.textconv` / `diff.default.command`: the `default` driver is every path's when no
  `diff` attribute is set — all of them under `GIT_ATTR_SOURCE` — and an empty textconv makes
  `diff`, `log -p`, `show` and `blame` fatal.
- `merge.{text,binary,union}.driver`: a user driver named like a builtin shadows git's own, so
  `merge.default=text` would pick it.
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
- A sha256 repository: the session's attribute source is sha1's empty tree.

Not neutralised, because they come from outside the repository: the person's environment
(`GIT_EXTERNAL_DIFF`, `GIT_SSH_COMMAND`, `GIT_ASKPASS`, `GIT_PROXY_COMMAND` beat the
configuration and are the person's own), the system configuration, and remote helpers found on
`PATH` (no transport reaches them).

Traps:

- `session/remote_origin/session_git_trap_tests.rs`, plain git, in `cargo test` on Windows. One
  repository plants every row above, each with its own witness, plus a signed commit and a
  dirty filtered file. The control arm fires 19 witnesses. Under the session env none fire, and
  `status`, `diff`, `log -p`, `show`, `blame` and `grep` exit 0 with output. Every refused key
  is refused, `info/attributes` is shown live first, and an `onbranch` include is refused only
  in the worktree. A husky repository is not refused. Francois's own Changes-panel git is
  checked on a registered mission worktree.
- `session/remote_origin/session_git_cli_trap_tests.rs` (opt-in, `FRANCOIS_TRAPS_CLI=1`): the
  same repository under the real Claude Code 2.1.345. A loopback API stand-in makes the `Bash`
  tool run the probe. Control: 16 witnesses fire through Claude Code. Real: none fire, and the
  six reads exit 0.

Without a terminal no pager runs (the Bash tool has none), and the probe makes no write, so
neither trap reaches `core.pager`, `pager.<cmd>`, `merge.<x>.driver`,
`core.alternateRefsCommand` or `gpg.ssh.*`. They are planted and overridden all the same.
`core.editor`, `sequence.editor` and the smudge filter fire in the plain-git control (`commit`,
`rebase -i`). Through Claude Code the editor cannot fire: its `Bash` tool hands children
`GIT_EDITOR=true`.
