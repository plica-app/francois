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

**Windows only, Claude Code only, in V1.** Missions are refused on macOS and Linux until the launch
is proven there. Through Francois only Claude Code launches. Codex waits until its neutralisation
is proven inside Francois. Grok is excluded on Windows.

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
An agent session Francois runs, and anything that agent starts, is refused, token or not.

**What the repository and the request cannot do:**

- The request carries only a ticket key, a tool and a folder that must already be a Francois
  project. It cannot carry a prompt, a mode, a model, an account or a path to run.
- The session starts read-only (`plan`). Only the person can widen it, locally, and never to
  `acceptEdits`, `auto` or `bypassPermissions`. Project and profile settings that would widen it
  are ignored.
- The repository's Claude Code settings, hooks and MCP servers are turned off for the session.
- Francois's git runs with hooks, filters, LFS, fsmonitor and submodules off, never fetches, and
  never reuses an existing branch.
- **During the session**, too, the repository's git configuration runs nothing. Every git the
  session starts — Claude Code's own, its tools', your hooks', Francois's Changes panel — runs with
  every repository setting that names a program overridden through the environment. Its
  `.gitattributes` drivers are not read, and no transport is allowed. Reads (`status`, `diff`,
  `log`, `show`, `blame`, `grep`) work as usual. A repository whose own configuration sets what
  the environment cannot override (`diff.external`, an alias, a difftool/mergetool/viewer
  command, a non-empty `info/attributes`…) is refused before the card. For the session, this
  also sets aside your own global credential helper, signing program, pager, editor and global
  hooks. Proven with Claude Code 2.1.345 and Git for Windows 2.51.2.
- The programs Francois starts run from their known install paths (`~/.local/bin/claude.exe`,
  Git for Windows: its `cmd\git.exe` launcher and the `bin\git.exe` it runs), never from a `PATH`
  lookup or a `.cmd` shim. Their identity is part of what the card confirms, and git older than
  2.51.2 is refused. The tools themselves still find their own helpers (Claude Code runs `git`,
  for instance) through your `PATH`.
- Nothing in a mission session looks a program up in its working folder: Francois sets
  `NoDefaultCurrentDirectoryInExePath=1` for it, so a hook or status line of yours that goes
  through `cmd.exe` cannot run a `node.exe` or `git.com` committed at the repository's root.
  Claude Code's self-update is off for the session (`DISABLE_AUTOUPDATER=1`), so the version you
  confirmed stays the one running. Proven with Claude Code 2.1.345.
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
- **R4: your own rules still apply.** The "allow" rules, hooks and settings in your own user-level
  `~/.claude` stay active in a mission session. The card says so. Review them if they allow more
  than you want for a session started on someone else's request. Your own git configuration
  (filters, for example) also applies to the git the agent runs itself.

- **R5: asking for a read-only command does not always reach you.** In the read-only mode a
  mission starts in, Claude Code 2.1.345 (seen with a configuration that sets nothing about it)
  has its own permission classifier, a model call on your account, decide on shell commands
  instead of asking you. Plan mode and that classifier, not
  your click, are what keep such a command read-only.

**Out of scope.** A malicious program already running under your own Windows account. It can do
what you can, including talk to Francois's local pipe as if it were Hameau. An agent session
whose command you approved is such a program: it can have Windows start a process outside its
own tree (a scheduled task, for example) and offer a mission from there. The confirmation card
is still required for any launch.
