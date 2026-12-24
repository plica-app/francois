# Agents, MCP & skills

A session is more than its conversation: it starts subagents, runs workflows, and can use MCP servers and
skills. Each has a compact view beside the transcript and a full one in the main pane.

| | Beside the transcript | Full view |
| --- | --- | --- |
| **Subagents** | session panel, **Activity** tab | `3`, or **⌘K → Agents** |
| **MCP servers** | session panel, **Context** tab | `4`, **MCP** in the roster footer, or **⌘K → MCP servers** |
| **Skills** | session panel, **Context** tab | `5`, **Skills** in the roster footer, or **⌘K → Skills** |
| **Workflows** | session panel, **Activity** tab | `6`, or **⌘K → Workflows** |

`]` shows or hides the session panel. In a full view, press the same key again to return to the
conversation. All of them follow the focused session. While the window is split, use the roster footer or the
palette: the `3`–`6` keys do nothing there.

The keys inside a full view (`↑`/`↓`, `⏎`, `/`) work as soon as you open it with its number key, or click in it.

::: info What each agent supports
Claude Code sessions have all four. Codex sessions have subagents, MCP servers and skills, but no
workflows. OpenAI-compatible sessions have the installed skills only. Grok and Gemini sessions have none
of these yet; the view says so instead of showing an empty list.
:::

## Subagents

The **Activity** tab lists the session's subagents and workflow runs together: **Running** first, the
longest-running on top, then **Finished**. Each row shows a live clock and what the agent is doing now, or
how it ended. From a row you can:

- **Click** it to read the agent's own conversation.
- **Jump to step** to find where the transcript started it.
- **Stop** it while it runs. **Stop all** at the bottom stops every running subagent.

::: warning Stopping a Claude Code subagent
For Claude Code sessions, stopping marks the subagent as stopped in Francois but does not interrupt it
inside Claude Code. If it keeps working, its row goes back to running. To really stop everything, use
**Stop** in the session header.
:::

In the transcript, a group of subagents is one line with a count; **View →** opens their conversations.

### Reading an agent's conversation

A subagent opens as a tab in the session header, after Conversation, Changes and Terminal. Its chip also
appears there by itself when the agent starts. The view reads like the main transcript: the task it was
given, then its messages and tool calls, live. Subagents take no input; they report back to the session.

- `Esc` or the back button returns to the conversation; `w` closes the tab.
- A session keeps up to **6** of these tabs, workflow runs included. Opening another closes the oldest
  one that isn't on screen.
- The view keeps the last 400 blocks and says how many earlier ones it left out.
- **Stop turn** in this view interrupts the **parent session's whole turn**, not just this subagent.

### The full view

`3` shows one card per subagent with its status, task and elapsed time. Press `a` to dispatch a new one:
describe the task and press `⏎`. `↑`/`↓` select a card, `⏎` unfolds its last 200 steps, and `x` stops it.
**⌘K → Kill agent** does the same for any running agent.

Many subagents run **in the background**: the session gets an acknowledgement at once while the agent
keeps working. Francois doesn't mistake that for the end. The clock runs until the agent completes, is
stopped, or the turn ends, and the card is marked `async`.

## MCP servers

The **Context** tab lists the session's servers with their state and tool count. A server that is down
gets a banner with the reason, **Retry** and **Detach**. **Attach a server to this session** starts the
attach flow. The same tab shows what fills the context window, and the skills and `CLAUDE.md` the session
runs with.

The full view (`4`) adds each server's scope: `project` (the repository's `.mcp.json`), `local`, or `user`
(your global configuration). Click a server for its transport, command or URL, tool count and full error
text, and to **Reconnect** or **Detach** it. For Claude Code, attaching and detaching only change the
project's `.mcp.json`, so servers from other scopes can't be detached here.

**Settings → MCP servers** shows the same servers as a table for a whole project, read from one of its
sessions.

### Approving a project's servers

Claude Code asks before it runs a server declared by a repository, or before it works in a folder it
hasn't seen. Those servers read **needs approval**, and a banner offers **approve all**. To decide one by
one, open a server and choose **Approve** or **Reject**. The decision takes effect on the session's next
turn.

### Attaching a server

Use the `+` in the full view, **⌘K → Attach MCP server**, or **Add server** in Settings:

1. **Pick a server** from the built-in list, or choose **custom…**.
2. **Fill in its parameters.** Secret fields are masked. A custom server needs a name, a transport
   (`stdio` or `http`), and a command or URL.

The new server appears as connecting, then connected.

## Skills

The **Context** tab lists the first installed skills; the full view (`5`) lists them all, slash commands
included:

- **Installed** entries come from the project (`.claude/skills` and `.claude/commands`), from your user
  folder (`~/.claude`) and from enabled plugins. When a name exists twice, the project wins over the user,
  and the user over the plugin.
- **Available** entries belong to plugins you have but haven't enabled. They carry an **enable** label.

Click an installed skill, or press `⏎` on it, to run it with optional arguments. This sends
`/<name> <arguments>` to the session, as if you had typed it. **⌘K → Run a skill** runs one directly.

Choosing an available skill offers to **Enable plugin**. This turns on the whole plugin, including its
hooks and MCP servers, for every Claude Code session on your machine, from the next turn.

Press `/` to filter by name or description, and `Esc` to clear.

## Workflows

Claude Code's `Workflow` tool runs a script that coordinates many subagents in phases, in the background.
Each run appears in the **Activity** tab and in the full view (`6`) with its name, elapsed time, last
activity and the phases its script declares.

Click a run to open it as a tab in the session header:

- On the left, the run and its agents, each with its status and time.
- On the right, the selected agent's conversation and the result it returned, or the script itself.
- At the top, any approval or question that blocks the run, which you can answer there.

Francois shows the declared phases but not live progress through them; the agent list tells you where the
run really is. Runs are started by the agent, and you can't start or stop one from these views.
