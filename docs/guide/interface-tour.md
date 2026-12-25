# Interface tour

One window, in four parts: an app bar across the top, the roster of sessions on the left, the session
you are working in at the centre, and a panel about that session on the right.

![A running session in Francois: the roster on the left, the conversation in the centre and the session panel on the right](/screenshots/session.png)

```
┌───────────────────────────────────────────────────────────────────────────────┐
│ Francois  Overview Sessions GitHub Code   [ search ⌘K ]   usage · layout · …  │
├──────────────────┬──────────────────────────────────────┬─────────────────────┤
│ Sessions       + │ name · Running · 04:12               │ Changes · Activity  │
│ ▬▬▬▬▬▬▬▬▬▬▬▬▬    │ branch    Conversation|Changes|Term. │ · Context           │
│ All projects   ▾ ├──────────────────────────────────────┤                     │
│                  │                                      │  src/               │
│ NEEDS YOU        │  transcript                          │    auth.ts   +11 −6 │
│   approval       │                                      │    retry.ts     +48 │
│   [Allow] [Deny] │                                      │                     │
│ RUNNING          │                                      │                     │
│ IDLE             ├──────────────────────────────────────┤                     │
│ ARCHIVED         │  composer                            │  Context            │
│ MCP Skills Prof. │  model · effort · permissions        │  Review files       │
└──────────────────┴──────────────────────────────────────┴─────────────────────┘
```

## The app bar

The app bar concerns the whole app, never a single session.

- **Left**: the four views. **Overview** is the [cross-project dashboard](/guide/overview-dashboard),
  **Sessions** is the layout above, **GitHub** or **GitLab** is the
  [repository page](/guide/repositories), and **Code** is the [editor](/guide/code-editor). A badge on
  Overview counts the sessions waiting on you; click the badge to jump to the one that has waited
  longest.
- **Centre**: the search field, which opens the [command palette](/guide/command-palette).
- **Right**: [plan usage](/guide/command-palette#the-usage-bar), the app version with an update button
  when a newer one exists, the pane layout, the theme, Settings, and the account of the current
  session. A chip appears here when you have muted notifications or sounds.

## The roster

The left column lists your sessions, grouped by what they ask of you: **Needs you**, **Running**,
**Idle** and **Archived**, always in that order. Archived starts collapsed.

Above the list:

- The icons beside the title filter the list, adopt a cloud session and start a new task.
- The **fleet pulse** is a thin bar showing what share of your sessions need you, are running, have
  finished since you last looked, or are idle. Click a part to scroll to its group.
- The **project scope** reads *All projects* or the name of one project, and narrows the list to it.
  When a session in another project needs you, a count appears here.

Rows say more the more they need you. A session waiting on an approval is a tinted card with the
command and its **Allow** and **Deny** buttons. A running one shows its current step and a clock. An
idle one takes a single line, plus its line counts if it has uncommitted changes. Each row carries a
small tile with its project's initials. [Sessions & projects](/guide/sessions-and-projects#the-roster)
covers the details.

The strip at the bottom opens MCP servers, Skills and Profiles.

Drag the roster's right edge to resize it, and double-click the edge to restore the default width. Drag
it far enough to the left, or press `[`, and the roster folds to a rail with one tile per session.
Sessions that need you stay tinted there. Press `[` again to bring the roster back.

## The session header

The top of the centre column describes the session you are looking at. On the left: its name, its state
with a running clock, and under them its folder, or its branch when it runs in a worktree. Click the
name to open the session's settings. A session started from a Jira ticket shows the ticket's key first.
Small chips mark a WSL session, one adopted from the cloud, and [remote control](/guide/remote-control).

On the right:

- The **view switcher**: *Conversation*, *Changes* (`d`) and *Terminal* (`t`). A dot on Changes means
  there are uncommitted changes.
- The [extensions](/guide/extensions) menu, and the extension tabs you have pinned.
- A tab for each subagent or workflow run you have opened. `w` closes the active one.
- **Stop**, while a turn is running. An [orchestrator](/guide/orchestrator) has *Pause fleet* and
  *Stop all* instead.
- The button that shows or hides the session panel.

In a narrow window, pinned extension tabs shrink to their icons and then fold into the menu.

## The main column

The view switcher decides what fills the centre:

- **Conversation**: the transcript, with the composer under it. The model, effort and permission mode
  sit just below the message field, and clicking them changes them. See
  [Conversation & permissions](/guide/conversation-and-permissions).
- **Changes**: the uncommitted diff, with staging and commit. See
  [Changes & terminal](/guide/diff-and-shell).
- **Terminal**: real shells in the session's folder, on the same page.

Agents, MCP servers, Skills and Workflows open in the same place, with `3` to `6` or from the palette.
See [Agents, MCP & skills](/guide/agents-mcp-skills).

## The session panel

The right-hand panel keeps the facts about the session in view while you read. `]` shows or hides it.

- **Ticket**: only for a session working on a [Jira ticket](/guide/jira).
- **Changes**: the changed files as a tree. Click one to open its diff. The pull or merge request open
  on the branch appears here too, and *Create PR* asks the agent to open one.
- **Activity**: the session's subagents and workflow runs, running first. Click one to read its
  transcript, stop it, or jump to the step that started it.
- **Context**: what fills the context window, tokens and cost per model, MCP servers, skills, and the
  project's `CLAUDE.md`.

An orchestrator session starts with the panel closed, to leave room for its fleet.

## The command palette

`⌘K` or `Ctrl+K` lists every command from anywhere in the app, with the shortcut if it has one. It is the
quickest way to learn what Francois can do. See [Command palette](/guide/command-palette).

## Split panes

In the Sessions view, the layout control in the app bar shows one, two or four panes side by side. New panes fill with your
most recently active sessions; any pane left over is empty, ready for a new session or a terminal. You
can also right-click a session and choose **Open in right pane**.

Each pane has its own session and its own Conversation, Changes and Terminal tabs, which replace the view
switcher in the session header. The outlined pane is
the focused one: it receives what you type, and it is the one the session header, the session panel and
your roster clicks apply to. `⌘1` to `⌘4` (`Ctrl` on Windows and Linux) move the focus. Drag the space
between panes to resize them.

With three or four panes, only the focused one shows its composer.

A pane can also hold a terminal at a project's root, with no session at all. Use the pane's menu, or
**Open shell pane…** in the palette.

## Settings

The gear opens Settings in place of the session. The project pages hold each project's name, folder,
session defaults and standards, and its MCP servers. The app pages hold Accounts, Jira and Appearance.
Links there also open Skills, Profiles, Permissions, Extensions and Updates.

## Visual language

The interface is deliberately grey. Colour is reserved for state, so anything coloured is telling you
something:

| Colour | Meaning |
|---|---|
| Cyan | Running |
| Violet | Waiting on you: an approval, a question, a plan |
| Green | Success, added lines |
| Red | Failure, removed lines, danger |
| Blue | Modified files |

The one exception is the project tile, whose tint only helps you tell projects apart. The strongest
button in a view is ivory in the dark theme and ink in the light one.

Text is set in Geist; code, paths and figures are in Geist Mono. Dark is the default theme. The moon or
sun in the app bar switches between dark and light, and Francois remembers your choice.

![The same session in the light theme](/screenshots/session-light.png)
