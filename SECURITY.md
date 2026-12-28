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
- **First barrier: a closed list of tools, and every command asks you.** Francois gives Claude Code
  its own settings for the session (never the repository's). They name the few tools that are
  free; every other tool of the version proven asks you or is refused, and a tool on no list is
  not offered at all. In a mission session, no command the agent wants to
  run starts before you approve it — in the read-only mode and after you widen it: every tool that
  runs a command asks — the shell (`Bash`, `PowerShell`), background commands and monitors, skills
  (whose `` !`…` `` lines run commands), subagents and workflows (their own commands ask too), and
  the language-server tool (named by Francois's rule; no trap saw it offered). The language server
  of a plugin of yours is another matter: Claude Code can start it, with no question of its own, after
  an edit you approve. File edits (`Edit`, `Write`, `NotebookEdit`) ask
  too: in the read-only mode Claude Code would otherwise let its classifier approve a write to the
  worktree's own `.git` pointer, which would send the next git elsewhere. The session itself
  cannot switch to another worktree: that is refused, with no question. A **subagent** can work in
  another one: if you approve an `Agent` call whose card shows `isolation: worktree`, Claude Code
  makes a new worktree of your repository (`.claude/worktrees/` in your main checkout), which none
  of the checks of the launch has seen. What the subagent wants to run or edit there still asks
  you, call by call. Your own "allow" rules, a
  skill's `allowed-tools`, an agent of yours in `bypassPermissions` and a hook of yours answering
  "allow" do not skip the question (your hooks still run). Francois answers none of these questions
  by itself: the Git switch, an orchestrator's rule and *Always allow* do not apply to a mission
  session, whose cards offer *Allow once* and *Deny* only. A question you leave unanswered runs
  nothing. **You answer in one place, the approval zone** (in every
  Francois session, not only a mission): a panel at the foot of the window, outside the conversation,
  which nothing the agent writes can scroll, lengthen or cover. It shows one request at a time, the
  oldest first, and says how many wait behind it. What would run stands in a box of a bounded height:
  the full command, every line of it, the text given to a subagent with its options, the script of a
  workflow, a skill's arguments, the whole edit, with the number of unchanged lines it leaves out.
  Right under it come the warning, then the name of the tool and who asks (the session, or a
  **subagent** of it, whose folder may not be the session's) in the row of the buttons. The reason of the ask, if any, comes under them in its own box, to be
  read too. What the agent
  says of its call comes last, in a small box of its own, as the agent's words. The card in the
  conversation, the session list, the Fleet and the overview lead to the zone and cannot allow
  anything; *Deny* stays there. The start of a mission and the consent of an extension keep their own
  window, under the same rule. **The exceptions**, each one click with no wait, and
  neither in a mission session: the **MCP servers** a repository declares (Settings › MCP and the
  session's MCP tab: *Approve*, *Approve all*), and **Remote Control**'s *approve & start*, which names
  the servers without their commands. Read the commands on the MCP page first: an approved server runs
  with your rights.
  **The rule**, the same for a click, the keys `1`, `2`…, Enter and Space, and checked again as you act:
  the box, the warning, the name and the buttons are whole on screen together, uncovered in Francois's
  window, and have not moved (2 px) for 0.8 s; the window has the focus; and every line of the box was
  on screen, so a long command is scrolled through in its box, its middle too. While that box is
  scrolled, a line under the buttons says how many lines are above and repeats the first one. A held key
  answers nothing. **Keys answer only when the zone has the focus**: click in it, or press *Review*.
  Elsewhere its digits do nothing while a request waits, not even as shortcuts, and any key typed
  elsewhere, or that came to nothing, starts the wait again. **An agent can take a request back and ask
  something else in its place**, by stopping a subagent you approved, in some 30 ms: the zone then says
  "This is no longer the same request" and waits 2 s instead of 0.8 s. While a request waits, Francois
  shows no tooltip, whose text could be the agent's. A character that draws nothing, looks like a space or
  reverses the text is written out (`⟨U+202E⟩`), and so is every accent piled on a letter past the second;
  no letter draws outside its own line. When the agent asks **several questions**, each one is
  answered on its own, the preview of the option you choose is part of it, and a link is followed by
  its address and its title. A request too large to show (over 1 MB) cannot be allowed, by the zone or
  by Francois's core.
  **What the 0.8 s are worth.** They stop a click or a key meant for something else, and they prove
  that the request was displayed. **They do not prove that you read it**: 0.8 s is not the time to
  read a command, and Francois cannot know whether you did. A long command you scroll quickly
  to its end counts as shown, and a line in its middle is no longer in sight when you allow it. Nor does Francois see what is outside its own window: another program
  that stays on top of it, or a window partly off the screen, can hide the request while Francois
  still has the focus. What it does is tested in a headless Chrome, not in the web view of the
  installed app. Proven with Claude Code 2.1.357 against a stand-in for the API whose own permission
  check answered "allow" every time. The card says that every command will ask.
- **Reading stays in the mission's folder, and web requests ask you.** The agent's file tools
  (`Read`, `Grep`, `Glob`) read the mission's worktree without asking and are refused everywhere
  else — your home folder, your keys, your main checkout, a network share, through `..`, `~` or a
  junction, subagents and `@path` mentions in the ticket's text included. `WebFetch` and `WebSearch`
  ask you every time, with the address or the query on the card: an address alone can carry a secret
  out. The folders of your own `permissions.additionalDirectories` are closed to a mission too, as
  are the transcripts of your sessions elsewhere, your main checkout included, and Claude Code's
  **memory of your project** (the notes it keeps from your other sessions on that repository) is
  neither put in the conversation nor readable. Proven with Claude Code 2.1.357, main loop and
  subagent. **Still readable without a question**: of your Claude Code configuration, your own `CLAUDE.md` (Claude Code
  loads it by itself as well) and the folders
  `skills/`, `rules/`, `commands/`, `agents/` and `plugins/` (installed plugins, so that their skills
  keep working), so do not keep a secret there. What your plugins store (`plugins/data/`, `plugins/store/`), the copies of
  their marketplaces (`plugins/marketplaces/`) and the `.json` files at the root of `plugins/` are refused; so are the
  same places of a `plugins` folder in the repository. Also Claude Code's
  own files for the mission's folder — its plan, its saved long outputs and the transcripts filed
  under that folder's path, those of an earlier session in the same place included. This holds the
  agent's file tools, not a command you approve (below).
- **No other session, no service, no later turn.** The agent cannot list or message your other
  Claude sessions (a message there would run under that session's rules, unseen by you), send
  notifications, publish to claude.ai, use an MCP server, or schedule work for later: these are
  refused with no question. One thing this breaks: Claude Code uses the same tool to continue a
  subagent that has finished, so in a mission a subagent is started again instead of continued.
  Its report still comes back.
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
  are removed and nothing starts. A symbolic link or a junction in the worktree is refused there
  too, because it can lead git outside what was checked (Git for Windows writes links as plain
  files unless you turned `core.symlinks` on). **Only the mission's own commit is checked**: if
  you approve a command that brings another branch or commit into the worktree (`git checkout`,
  `git switch`, `git restore --source`), nothing checks what that one holds. For the session, this also sets aside your own global
  credential helper, signing program, pager, editor and global hooks. Proven with Claude Code
  2.1.357 and Git for Windows 2.51.2 for the cases the traps plant; this is a list, and a git
  setting no one has listed yet is not covered.
- **What an approval still lets through.** A command you approve runs with your rights — in the
  read-only mode too: plan mode does not stop a command you allowed from writing files or using the
  network. The second barrier still applies to the git it starts, but a command that gives git
  another configuration itself (`-c …`, `GIT_CONFIG_GLOBAL=…`, `HOME=.`, `--git-dir=…` on a folder
  it points at) runs what that configuration names, and a command that runs a program of the
  repository (`npm test`, `make`, `node script.js`, a `.cmd` file) runs that program. It can also
  read any file you can read and send it anywhere: the limits on reading and on web requests above
  hold the agent's own tools, not your approved commands. Read each command before you allow it.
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
- **Its environment is a fixed list.** Claude Code gets from Francois's own environment only the
  variables Francois names: the system's folders, `PATH`, your user folders, the proxy, and how you
  sign in to Claude Code (its keys and tokens included). Any other variable you set on the machine
  stops there; those your own Claude Code settings set (`env`) still apply (R4). A hook of yours or a command you approve that needs
  one (`JAVA_HOME`, `GH_TOKEN`, AWS keys given as variables) does not find it in a mission.
- Nothing is written to Jira unless the person allowed it in the local settings.

## Residual risks

These remain, by design or until a later version. Read them before turning missions on.

- **R1: the agent can be steered.** The ticket text reaches the model. The repository's
  instruction files (`CLAUDE.md`, `AGENTS.md`) are not loaded by themselves in a mission, but the
  agent can open them like any file there. A ticket or a commit written to mislead it can make it
  propose or do the wrong thing within its mode. Read-only by default and the "untrusted data"
  framing reduce this risk. They do not remove it.
- **R2: a compromised server can propose a plausible launch, and you might accept it.** The card,
  the local limits and the lockout are the defence. Read the card, especially the ticket key, the
  folder and the commit.
- **R3: write mode.** Once you widen a session yourself, the agent can change files in the mission
  worktree, within that tool's own permission rules.
- **R4: your own settings still apply, except your "allow" rules.** The hooks and settings in your
  own user-level `~/.claude` stay active in a mission session. Its "allow" rules skip no question
  for a command, an edit or a web request, and open no folder; its
  `permissions.additionalDirectories` open none either. Your hooks run whatever they name, on every
  tool call. Your skills, your own `CLAUDE.md` and your plugins, their language servers included,
  are there too. Review them if they allow more than you want for a session started on someone
  else's request. Your own git configuration also applies to the git the agent runs, minus what the
  second barrier overrides.

- **R5: what you approve runs.** Every command asks you (first barrier), so your reading of
  the command is the gate. A command can look harmless and still run what the repository names
  (see *What an approval still lets through*), and a misleading ticket or commit can make the agent
  propose one (R1). Before PLIC-31's change, Claude Code's own permission classifier decided on
  shell commands in the read-only mode without asking you; it no longer does for the tools above.
  A tool a later Claude Code adds is not offered to a mission until Francois classifies it, and
  a Claude Code older than 2.1.357 is refused, because it could ignore these settings without
  saying so. What this does not prove: the tools tied to a claude.ai account were refused by name
  from Claude Code's documentation and program, not seen offered and then refused.

- **R7: secrets inside the project stay readable.** The agent reads the mission's worktree without
  asking, so a secret committed in the repository reaches the model like any other file. It cannot
  leave by the agent's own web tools without your yes, but whatever the model reads is sent to the
  model's provider, as in any session.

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
  (your terminal), so a Hameau you start there can offer missions. For Cohorte, only what Francois
  reads (the ticket watch and the ticket details) is in a job. What you start from the Cohorte
  view is not: the actions on a ticket or an epic, the answers and the conversations, which must
  outlive Francois, and a ticket's terminal. The agents Cohorte runs from there are therefore
  outside every job too, and pass the check.

**Out of scope.** A malicious program already running under your own Windows account. It can do
what you can, including talk to Francois's local pipe as if it were Hameau. The confirmation card
is still required for any launch.
