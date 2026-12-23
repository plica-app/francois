# Security

## Reporting a vulnerability

Please report security issues privately, through GitHub's **Report a vulnerability** button on
this repository (Security → Advisories). Do not open a public issue for them. You will get an
answer, and credit if you want it, once a fix ships.

## Missions: sessions started from a remote request

Francois can take a **mission**: a request, relayed by Hameau from a team server, to start a
session on a Jira ticket on *this* machine. It is the only path by which something outside the
machine can cause Francois to start an agent, so it is the boundary this section describes.

**Off by default.** Missions are turned on only on the machine, with `"missions": true` in
`remote-origin.json` in Francois's app data folder. No remote party, IPC call or pipe request can
turn them on.

**V1: Windows, Claude Code only; Codex and Grok excluded.** Missions are refused on macOS and
Linux. The only tool a mission can start is Claude Code: Codex and Grok are excluded from V1,
with or without Francois (Antoine's decision, D1).

**A person confirms every launch, on this machine.** An offer starts nothing. Francois shows a
card built from what it resolves locally: the project and folder, the exact commit, the branch
and worktree it will create, the tool and the program it will run (by absolute path), the account,
the model, the read-only mode, and the ticket text it read itself with its own Jira credentials,
shown as untrusted data. Refuse is the default; Start needs a pointer click after the card has been
visible for 2 seconds. The launch uses exactly what the card showed: everything is resolved again
before it starts, and any difference cancels it.

**Local limits.** One card at a time, at most 6 cards per hour. After 3 refusals in a row (or
cards left to expire, or cards you saw that the requester then withdrew), missions turn
themselves off. These counts survive a restart of Francois. A local setting can lower these
limits; it cannot raise them.

**Who may ask.** Only a program that presents no session token and that Windows shows running
**outside** every process tree Francois supervises can offer a mission on Francois's local pipe.
An agent session Francois runs, and anything that agent starts, is refused, token or not: every
agent session's process is created suspended inside its job and only then resumed, and the ones a terminal
layer (PTY) creates are put in a job right after. This places a process; it does not prove who
it is (R6).

**What the repository and the request cannot do:**

- The request carries only a ticket key, a tool and a folder that must already be a Francois
  project. It cannot carry a prompt, a mode, a model, an account or a path to run.
- The session starts read-only (`plan`). Only the person can widen it, locally, and never to
  `acceptEdits`, `auto` or `bypassPermissions`. Project and profile settings that would widen it
  are ignored.
- The repository's Claude Code settings, hooks and MCP servers are turned off for the session.
- Francois's git runs with hooks, filters, LFS, fsmonitor and submodules off, never fetches, and
  never reuses an existing branch.
- **First barrier: every command asks you.** In a mission session, no command the agent wants to
  run starts before you approve it — in the read-only mode and after you widen it. Francois gives
  Claude Code its own settings for the session (never the repository's): every tool that runs a
  command asks — the shell (`Bash`, `PowerShell`), background commands and monitors, skills (whose
  `` !`…` `` lines run commands), subagents and workflows (their own commands ask too), and messages
  to another Claude session on this machine. File edits (`Edit`, `Write`, `NotebookEdit`) ask
  too: in the read-only mode Claude Code would otherwise let its classifier approve a write to the
  worktree's own `.git` pointer, which would send the next git elsewhere. Switching to another
  worktree is refused, with no question: a mission stays in the worktree the card showed (an
  agent that asks for another worktree gets an error). Reading, searching and listing files
  (`Read`, `Grep`, `Glob`) do not ask. Your own "allow" rules, a
  skill's `allowed-tools`, an agent of yours in `bypassPermissions` and a hook of yours answering
  "allow" do not skip the question (your hooks still run). Francois answers none of these questions
  by itself: the Git switch, an orchestrator's rule and *Always allow* do not apply to a mission
  session, whose cards offer *Allow once* and *Deny* only. A question you leave unanswered runs
  nothing. Proven with Claude Code 2.1.357 against a stand-in for the API whose own permission
  check answered "allow" every time. The card says that every command will ask.
- **Second barrier: the repository's git configuration is neutralised.** Every git the session
  starts — Claude Code's own, the commands you approve, your hooks', Francois's Changes panel —
  runs with every repository setting that names a program overridden through the environment. Its
  `.gitattributes` drivers are not read, the filters defined in any of your git configurations
  are emptied (so `git archive`, which reads the archived tree's attributes, runs none), and no
  transport is allowed. Reads (`status`, `diff`, `log`, `show`, `blame`, `grep`) work as usual. A
  repository whose own configuration sets what the environment cannot override
  (`diff.external`, the `default` diff driver, an alias, a merge driver, a config-defined hook, a
  difftool/mergetool/viewer command, `core.unsetEnvVars`, a non-empty `info/attributes`, an
  include of a file inside a working tree…) is refused before the card. So is a commit whose tree
  holds a git directory (a committed bare repository, for one) or a file that points git at one
  (`gitdir: …`, a symbolic link included): opened explicitly (`git --git-dir=…`), git would read
  that directory's own configuration. The worktree is checked again **on disk** after it is
  written and before the agent starts, by the folders' real names, because Windows can join paths
  a commit writes apart (8.3 short names, letter case); if it fails, the worktree and its branch
  are removed and nothing starts. For the session, this also sets aside your own global
  credential helper, signing program, pager, editor and global hooks. Proven with Claude Code
  2.1.357 and Git for Windows 2.51.2 for the cases the traps plant; this is a list, and a git
  setting no one has listed yet is not covered.
- **What an approval still lets through.** A command you approve runs with your rights — in the
  read-only mode too: plan mode does not stop a command you allowed from writing files or using the
  network. The second barrier still applies to the git it starts, but a command that gives git
  another configuration itself (`-c …`, `GIT_CONFIG_GLOBAL=…`, `HOME=.`, `--git-dir=…` on a folder
  it points at) runs what that configuration names, and a command that runs a program of the
  repository (`npm test`, `make`, `node script.js`, a `.cmd` file) runs that program. Read each
  command before you allow it.
- The programs Francois starts run from their known install paths (`~/.local/bin/claude.exe`,
  Git for Windows: its `cmd\git.exe` launcher and the `bin\git.exe` it runs), never from a `PATH`
  lookup or a `.cmd` shim. Their identity is part of what the card confirms, and git older than
  2.51.2 is refused. The tools themselves still find their own helpers (Claude Code runs `git`,
  for instance) through your `PATH`.
- Nothing in a mission session looks a program up in its working folder: Francois sets
  `NoDefaultCurrentDirectoryInExePath=1` for it, so a hook or status line of yours that goes
  through `cmd.exe` cannot run a `node.exe` or `git.com` committed at the repository's root.
  Claude Code's self-update is off for the session (`DISABLE_AUTOUPDATER=1`), so the version you
  confirmed stays the one running. Proven with Claude Code 2.1.345, again with 2.1.357.
- Nothing is written to Jira unless the person allowed it in the local settings.

## Residual risks

These remain, by design or until a later version. Read them before turning missions on.

- **R1: the agent can be steered.** The ticket text and the repository's instruction files
  (`CLAUDE.md`, `AGENTS.md`) reach the model. A ticket or a commit written to mislead it can make it
  propose or do the wrong thing within its mode. Read-only by default and the "untrusted data"
  framing reduce this risk. They do not remove it.
- **R2: a compromised server can propose a plausible launch, and you might accept it.** The card,
  the local limits and the lockout are the defence. Read the card, especially the ticket key, the
  folder and the commit.
- **R3: write mode.** Once you widen a session yourself, the agent can change files in the mission
  worktree, within that tool's own permission rules.
- **R4: your own rules still apply, except to commands.** The hooks and settings in your own
  user-level `~/.claude` stay active in a mission session, and its "allow" rules still apply to
  what neither runs a command nor edits a file (a web fetch, for one). They no longer skip the
  question for a command or an edit. The card says so. Review them if they allow more than you want for a session
  started on someone else's request. Your hooks run whatever they name, on every tool call. Your
  own git configuration also applies to the git the agent runs, minus what the second barrier
  overrides.

- **R5: what you approve runs.** Every command asks you (first barrier), so your reading of
  the command is the gate. A command can look harmless and still run what the repository names
  (see *What an approval still lets through*), and a misleading ticket or commit can make the agent
  propose one (R1). Before PLIC-31's change, Claude Code's own permission classifier decided on
  shell commands in the read-only mode without asking you; it no longer does for the tools above.
  A tool a later Claude Code adds is not on Francois's list until it is classified: the version
  you confirm on the card is pinned and does not update itself during the session.

- **R6: an agent can get a process started outside its job, and offer a mission from there.**
  *Open: this risk is not accepted yet. Antoine has still to decide whether to accept it.* The
  check on who may ask places a process in or out of Francois's jobs; it is not a proof of
  identity. An agent whose shell command you allow can ask a
  broker that is not in its job to start a program — WMI (`Win32_Process.Create`), the Task
  Scheduler (`schtasks`), Explorer or a shell asked to open a file, a service — and that program
  passes the check. A program terminal (PTY) Francois opens for an agent is put in its job a few
  instructions after Windows creates it. What still holds: the card, labelled "by the pipe, not
  identified", a Start that only your pointer click gives, 6 cards per hour, and the lockout
  after 3 refusals. Programs you run yourself in a SHELL tab are outside every job on purpose
  (your terminal), so a Hameau you start there can offer missions. **Cohorte's launches are
  outside every job**: the runs Francois starts for Cohorte and the background drives they start
  (which must outlive the run) are in no job, so an agent Cohorte drives is outside every job and
  passes this check.

**Out of scope.** A malicious program already running under your own Windows account. It can do
what you can, including talk to Francois's local pipe as if it were Hameau. The confirmation card
is still required for any launch.
