# Command palette

The command palette is one list of everything Francois can do, a few keystrokes away. Press `⌘K` on
macOS or `Ctrl+K` on Windows and Linux, from anywhere in the app, a terminal or the code editor
included. Clicking the search field in the middle of the app bar opens it too.

It always opens fresh: an empty query and the first row selected. Closing it puts the focus back
where it was, unless the command took you to another view.

## Finding a command

Type any letters of a command's name, in order. They don't have to be next to each other: `swm` finds
"**Sw**itch **m**odel". Case doesn't matter. Matches that start earliest in the name come first.

With nothing typed, commands are grouped under **Session**, **Go to**, **App** and **Commands**. Once
you type, the two strongest results sit on top under **Best match**.

Each row shows an icon, the name, a live hint and, when there is one, the single key that does the
same thing outside the palette. The hints are worth reading: *Review changes* says how many files
changed, *Switch model* the model in use, *Overview* how many sessions need you. The name on the right
of the search field is the session your command will act on.

A command that can't run right now is left out of the list. *Kill agent* only appears while a subagent
is running, and *Compact context* only on a runtime that supports it.

## Commands

### Session

| Command | What it does |
|---|---|
| New task | Opens the New task dialog |
| New session with profile… | Pick a [profile](/guide/sessions-and-projects#session-profiles), then New task opens with it selected |
| New session in worktree… | New task, set to a [dedicated worktree](/guide/worktree-isolation) |
| Adopt cloud session | Brings a Claude Code on the web session [into the local fleet](/guide/sessions-and-projects#adopting-a-cloud-session) |
| Session settings… | Name, model, effort, permissions, response mode and git approval of the current session |
| Switch model | Pick a model from the session's catalogue |
| Attach MCP server | Opens the MCP servers tab on its attach form |
| Run a skill | Pick an installed skill and run it |
| Compact context | Asks the runtime to summarise the conversation and free context |
| New agent | Describe a task for a new subagent |
| Kill agent | Pick a running subagent to stop |
| Clear project attachments | Deletes the attached files of the project's sessions, after a confirmation |
| Shell: new, Shell: next, Shell: rename, Shell: close | Manage the session's terminals |
| Open shell pane… | Opens a terminal at a project's root, in its own pane |

### Go to

| Command | What it does |
|---|---|
| Overview | The [cross-project dashboard](/guide/overview-dashboard) |
| Review changes | The session's Changes view |
| Agents, MCP servers, Skills, Workflows | The matching [tab](/guide/agents-mcp-skills) in the main pane |
| Open Code tab, Go to file… | The [code editor](/guide/code-editor), or its file picker |
| Manage projects | Settings, on the project pages |
| Profiles… | The Profiles dialog |
| Accounts | Settings, on the [Accounts](/guide/accounts) page |
| Manage permissions | The [rules editor](/guide/conversation-and-permissions#the-rules-editor) (Claude Code sessions) |
| Extensions | Turn [extensions](/guide/extensions) on and off |

The commands that open a view are toggles: run one again and you are back in the conversation.

### App

| Command | What it does |
|---|---|
| Toggle sessions column | Folds or unfolds the roster |
| Toggle theme | Switches between dark and light |
| Transcript: toggle Focus / Detailed | Changes the density of the current transcript |
| Add account | Starts a sign-in for a new Claude Code account |
| Refresh usage limits | Fetches the plan limits again |
| Check for updates | Looks for a newer release and offers to install it |
| Notifications: approvals & questions | Turns those [notifications](/guide/notifications) on or off |
| Notifications: turn finished | Turns those notifications on or off |
| Sound: audio cues | Turns the notification sounds on or off |

### Commands

| Command | What it does |
|---|---|
| Pick up a ticket | New task on *From a ticket*, once [Jira](/guide/jira) is set up |
| Open GitHub / Open GitLab | The [repository page](/guide/repositories), named after the current repository's provider (*Open Repository* if it is neither) |
| Create pull request / Create merge request | Asks the agent to commit, push and open the request |
| Code: Toggle inline blame | Shows or hides blame beside the current line in the editor |
| Code: Allow language servers for this root | Trusts the open folder to run language servers |
| Code: Revoke language servers for this root | Withdraws that trust |
| Code: Restart language server | Restarts the server behind the open file |

## Second steps

Some commands need one more choice: a model, a skill, a running agent, a project. The palette stays
open and shows that second list, filtered the same way. `esc`, or `⌫` on an empty query, takes you back
to the commands. Picking an item runs the command and closes the palette.

If a command fails after the palette has closed, a small message says why. It goes away after four
seconds, or when you click it.

The palette's keys are listed in the
[keyboard reference](/reference/keyboard-shortcuts#command-palette).

## Plan usage {#the-usage-bar}

The usage icon on the right of the app bar opens **Plan usage**: how much of the plan's limits the
current account has spent, and when each one resets.

Usage belongs to an [account](/guide/accounts), not to a session. The popover follows the account of
the session you are looking at and names it at the top, so switching between two sessions on the same
account changes nothing.

Every limit reported for the account gets its own row: the label, the percentage used, a bar, and the
time left, such as `resets in 4h 12m`. If the reset time can't be read as a date, it is shown word for
word instead.

You don't have to open it to spot a problem. At 80% on any limit the icon turns red and gains a dot,
and its tooltip sums up every limit on one line.

Francois refreshes the figures every five minutes and shortly after a turn ends. The foot of the popover
says how fresh they are, next to a **Refresh** button. If a refresh fails, the last known
figures stay on screen under the error.

A session that isn't billed against a plan Francois can read shows the reason in place of the limits.
An OpenAI-compatible endpoint, for instance, bills per token.
