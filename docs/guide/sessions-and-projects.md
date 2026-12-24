# Sessions & projects

Francois runs any number of coding sessions in one window. This page covers the things that organise
them: the **session** (a conversation with a coding agent), the **project** (a folder with its own
defaults and standards), the **group** (a name over several projects) and the **profile** (a reusable
way of working).

## What a session is

A session is one conversation with a coding agent, working in one folder. It keeps its transcript,
model, settings and context usage for as long as it exists. The agent is Claude Code by default. Codex,
Grok, Gemini and OpenAI-compatible endpoints work too, depending on the
[account](/guide/accounts) you choose.

A session is always in one of these states:

| State | Meaning |
|---|---|
| Starting, Running | A turn is in progress. |
| Needs approval | The agent wants to do something that needs your permission. |
| Question | The agent asked you a question. |
| Idle | Ready for your next message. |
| Done | The session has ended and takes no more messages. |
| Failed | The session failed and takes no more messages. The message field says why. |

You can write to a running session. The message waits and is sent when the turn ends, with up to 20
messages in the queue.

## The roster

The left column lists every session, grouped by state. The order never changes, so whatever is blocked
on you is always at the top:

- **Needs you**: approvals, questions and failures. An approval shows what the agent wants to run, with
  **Allow** and **Deny** on the row, so you can answer without opening the session. A question quotes
  itself. A failure shows its first line.
- **Running**: the step in progress, a clock, and the number of running subagents.
- **Idle**: one line each, plus the line counts when there are uncommitted changes. A session that
  finished while you were elsewhere moves to the top and stays marked until you open it.
- **Archived**: ended sessions, collapsed until you open the group.

Idle keeps its five most recent sessions in view and folds the rest into one row, such as
`9 older · 3d – 3w`. Click the row to open it. The session you have open is never folded away.

A row stays short and only shows what is unusual. The project's name appears when the list covers more
than one, the account when it isn't your default, the provider when it isn't the project's usual one, and
a mark when the branch has an open pull or merge request. Hover a row for the folder, branch, model and
context usage.

An [orchestrator](/guide/orchestrator) is a card with the sessions it started listed under it. Sessions
working on the same [Jira ticket](/guide/jira) are nested together.

### Narrowing the list

The **project scope** control at the top switches between *All projects* and a single project. Its picker
has a search field, lets you pin projects, and lists the sessions of a project when you hover it.
Choosing a project with no session yet opens New task.

`/` filters what is left by name and path.

### Right-click menu

Right-click a session to open its folder in an external editor, open it in another pane, change its
settings, copy its path or remove it.

## Starting a task

Press `n`, or click `+` at the top of the roster. The New task dialog has up to three tabs: **Blank
task**, described here, **Orchestrator** ([its own page](/guide/orchestrator)) and, once Jira is
connected, **From a ticket** ([Jira](/guide/jira)).

- **What should the agent do?** Sent as the first message. Leave it empty to start an idle session.
- **Name**: how the session appears everywhere.
- **Project**: sets the folder and fills in the project's defaults. With *No project*, you choose a
  directory instead.
- **Model**: from the catalogue of the chosen account.
- **Where it works**, for a git repository: the *Current checkout*, or a *Dedicated worktree* on its own
  branch. You can also attach to a worktree that already exists. See
  [Worktree isolation](/guide/worktree-isolation).

Everything else is under **Advanced**, which sums up its values while folded and highlights the ones you
changed: effort, account, profile, permissions, response mode, git approval, the base ref of a new
worktree and, on Windows, whether the session runs natively or in WSL.

`⌘⏎` or `Ctrl+⏎` starts the task. If it can't start, the dialog stays open with the error and everything
you typed.

What you change here applies to this session only. The project's defaults stay as they are.

## Session settings

Click the session's name in the header, press `⌘,` or `Ctrl+,`, or choose **Settings…** in the
right-click menu.

You can change the **name**, **model**, **effort**, **permissions**, **response** and **git** approval at
any time, including during a turn. Changed rows show the previous value, and nothing happens until you
press **Apply**. The model, effort, permissions and response take effect from the next turn, and the
sheet says so.

The folder, worktree, runtime, account and profile are fixed when the session starts. To change one of
those, use **New session from these ↗**, which opens New task with the same values.

The line under the message field, showing the model, effort and permission mode, is a shortcut to those
three. For Claude Code sessions it also sets the advisor model.

### Renaming

Rename a session with the **Name** row of its settings. The new name shows everywhere at once. The git
branch and the folder of a worktree session keep the names they were created with.

### Permission mode

The permission mode decides what the agent may do without asking:

| Mode | Effect |
|---|---|
| Default | Follows your Claude settings and asks for risky tools |
| Plan | Reads and plans, never edits or runs commands |
| Accept edits | File edits go through, other tools follow your settings |
| Auto | Claude Code judges each action; pushes and pull requests still ask |
| Bypass | Nothing asks |

*Bypass* is shown in red wherever the mode appears. **Allow git commands** is separate and
only for Claude Code sessions: it approves direct `git`, `gh` and `glab` commands without asking, unless
one of the project's hooks asks. Other runtimes translate the mode into their own controls. A setting a runtime can't change is disabled, with the reason.

[Approving tool calls](/guide/conversation-and-permissions#approving-tool-calls) covers what happens when
the agent does ask.

### Response mode

The response mode tells the agent how to write back. It works with any model.

| Mode | Effect |
|---|---|
| Default | The agent's own style |
| Concise | The shortest useful answer, result first |
| Explanatory | Says why it made each choice that isn't obvious |
| Learning | Leaves small pieces for you as `TODO(human)` and explains as it goes |

## Removing sessions

**Remove session** in the right-click menu asks you to confirm. If the session has its own worktree, you
can remove that too: Francois warns you when it holds uncommitted or unpushed work. Uncommitted files are
lost with the worktree, but the branch is always kept.

To remove several sessions, `⌘`-click or `Ctrl`-click their rows, or `⇧`-click for a range, then use
**Remove…** at the bottom of the roster. Worktrees, and the sessions an orchestrator started, go along
unless you untick them.

## What a project is

A project is a folder Francois remembers, with the settings its sessions should start from:

- a **name** and a **root directory**;
- **session defaults**: account, profile, model, effort, permission mode, runtime and git approval, used
  to fill in New task;
- **standards**: notes and rules that Francois writes into the project's `CLAUDE.md`.

Open **Manage projects** from the palette or the project scope picker. It leads to Settings, where each
project has three tabs: *General*, *Session defaults* and *Standards*. There is no save button; an edit
is saved when you leave the field.

Defaults are copied when a session starts. Changing them later never alters a session that already
exists.

Standards live in `CLAUDE.md`, in a marked block that belongs to Francois. The rest of the file is left
alone. Because it is an ordinary file in the repository, a plain `claude` run or a teammate's clone reads
the same rules.

Removing a project only removes it from Francois. Its files, its `CLAUDE.md` and its sessions are kept.

A session doesn't need a project: choose *No project* in New task and pick a directory.

## Project groups

One product often spans several repositories. A group puts a name over their projects. Create, rename and
remove groups in the *General* tab of any project, and choose a project's group there too.

Groups then appear as headings inside each state of the roster, and in the project scope picker. They
only organise: a group has no defaults or standards of its own, and removing one keeps its projects.

## Session profiles

A profile is a role you can reuse: a name, a system prompt and extra command-line arguments. Manage them
with **Profiles…** in the palette, or **Profiles** at the bottom of the roster.

- **System prompt**: replaces the agent's own base instructions. Leave it blank to keep them. The limit
  is 16,384 characters.
- **Extra args**: passed to the agent's command line, for example `--add-dir "/some path"`. Arguments
  that Francois depends on or already controls, such as `--model`, `--resume`, `--permission-mode` or
  `--output-format`, are refused when you save, with the reason.

A profile doesn't set a model, an effort or a permission mode. Those come from the project or from New
task.

Pick a profile under *Advanced* in New task, run **New session with profile…** from the palette, or make
it a project's default. The session keeps a copy, so editing a profile never changes existing sessions.

## Adopting a cloud session

You can pull a Claude Code on the web session, started from claude.ai or your phone, into Francois. Use
the cloud button at the top of the roster or **Adopt cloud session** in the palette. Choose the Claude
account, pick a session from the list or paste its `claude.ai/code` link, then choose the project and
where it lands:

- **New worktree**: a fresh one, on the session's own branch;
- **This project's checkout**: this stashes your uncommitted changes and checks out the branch, so it
  asks you to confirm first.

The result is an ordinary local session with the conversation and the branch. A `cloud` chip in its
header records where it came from.

Adoption goes one way. From then on the session lives in Francois, and claude.ai no longer sees your
work. To follow a local session from your phone instead, use [Remote control](/guide/remote-control).

## After a restart

Quit Francois and open it again, and your sessions are still there, with their transcript, settings and
context usage. They come back idle: nothing starts on its own. Your next message continues the same
conversation with the agent, not a copy of it. A turn that was running when the app closed is not
resumed, so send the message again.

If Claude Code can no longer find the saved conversation, the turn fails and a banner says *previous
thread unavailable — start a new session to continue*. The transcript stays readable.
