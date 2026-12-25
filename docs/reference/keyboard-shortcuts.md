# Keyboard shortcuts

Francois can be driven from the keyboard, with full mouse support alongside every binding below.
Where a key is written `⌘` / `Ctrl`, use `⌘` on macOS and `Ctrl` on Windows and Linux.

::: info When single-key shortcuts are suspended
Plain keys such as `n`, `d` or `[` do nothing while you are typing in a text field, while a terminal
has focus, anywhere in the Code view, or while a dialog such as New task or Settings is open. So
typing "not" into the composer never opens a tab. `⌘K` / `Ctrl+K` works everywhere.
:::

## Global

| Key | Action |
| --- | --- |
| `⌘K` / `Ctrl+K` | Open or close the [command palette](/guide/command-palette) |
| `⌘,` / `Ctrl+,` | Open the settings of the focused session |
| `n` | New task |
| `a` | New agent in the focused session, if its runtime supports subagents |
| `1` | Focus the roster, unfolding it if needed |
| `2` | Focus the main pane |
| `d` | Changes view; press again to return to the conversation |
| `t` | Terminal view; press again to return to the conversation |
| `v` | Switch the transcript between Focus and Detailed (conversation view only) |
| `o` | Overview; press again to return to the conversation |
| `3` / `4` / `5` / `6` | Agents / MCP servers / Skills / Workflows; press again to return to the conversation |
| `w` | Close the active agent or workflow tab |
| `[` | Fold the roster to its rail, or unfold it |
| `]` | Show or hide the session panel |

`o` and `3`–`6` have no effect while the main pane is split.

## Split panes

These act only while two or more panes are open.

| Key | Action |
| --- | --- |
| `⌘1`–`⌘4` / `Ctrl+1`–`Ctrl+4` | Focus that pane |
| `⌥⇥` / `Alt+Tab` | Focus the next pane that is waiting on you (where the operating system does not take the chord first) |
| Arrow keys, on a focused divider | Resize the panes |
| `Home` or `⏎`, on a focused divider | Back to an even split |

## Roster

With the roster focused:

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the cursor |
| `⏎` | Open the session under the cursor, or unfold an "N older" row |
| `/` | Filter sessions by name and path |
| `esc` | In the filter: close it. With rows selected: back out of the removal, then clear the selection |
| `⌘`-click / `Ctrl`-click | Add a row to the selection, or take it out |
| `⇧`-click | Extend the selection to that row |

The roster's right edge is a handle. With it focused, `←` / `→` resize the roster and `Home` restores
the default width.

In the project scope picker, `↑` / `↓` move, `⏎` picks and `esc` closes.

## Composer

| Key | Action |
| --- | --- |
| `⏎` | Send, or queue the message if a turn is running |
| `⇧⏎` | New line |
| `↑` | Recall the previous sent message (caret on the first line, nothing selected) |
| `↓` | Move back towards the newest message, then to the draft you were writing |
| `⌃C` | Interrupt the running turn (nothing selected in the composer) |
| `/` | Open the slash menu, at the start of an empty message |

With the slash menu open:

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the selection |
| `⏎` | Run the highlighted command |
| `⇥` | Complete its name, leaving room for arguments |
| `esc` | Dismiss the menu |

## Transcript

| Key | Action |
| --- | --- |
| `⌘F` / `Ctrl+F` | Find in the transcript, folded steps included |
| `⏎` / `⇧⏎`, in the find bar | Next / previous match |
| `esc`, in the find bar | Close it |
| `⏎` or `Space`, on a focused step | Expand or collapse the step |
| `←` / `→`, in the image viewer | Previous / next image |
| `esc`, in a subagent's transcript | Back to the session |

`⌘`-click or `Ctrl`-click opens a link, path or file outside Francois. See
[Links, files and paths](/guide/conversation-and-permissions#links-files-and-paths).

## Approvals and questions

While an approval or a question is on screen in the focused session, and you are not typing in a field:

| Key | Action |
| --- | --- |
| `1`–`4`, on an approval | Take the numbered choice: allow once, always allow, deny, always deny |
| `1`–`9`, on a question | Pick the numbered option; the number after the last option jumps to the free-text field |
| `⏎`, on a question | Answer, or go to the next question |
| `esc`, in the free-text field | Clear it and leave the field |

An approval shows only the choices its runtime offers, numbered in order.

## Command palette

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the selection, wrapping at both ends |
| `⏎` | Run the command, or pick the item |
| `esc` | Back to the command list from a second step, otherwise close |
| `⌫` | In a second step with an empty query: back to the command list |

## New task and session settings

| Key | Action |
| --- | --- |
| `⌘⏎` / `Ctrl+⏎` | Start the task |
| `⏎` | Start the task from a single-line field; in the prompt it is a new line |
| `esc` | Close |

In *From a ticket*, `↑` / `↓` move through the tickets, `⏎` loads the highlighted one and `/` jumps
to the filter. In the session settings sheet, `⏎` applies your changes from a single-line field.

## Changes view

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move through the file tree |
| `→` / `←` | Expand / collapse a folder, or step into it / out to its parent |
| `⏎` | Open the file, or fold and unfold the folder |
| `/` | Filter files; `esc` clears the filter |
| `s` | Stage all |
| `c` | Open the commit field; then `⏎` commits and `esc` cancels |

## Agents and Workflows tabs

These keys work as soon as the tab is open with `3` or `6`, or after you have clicked in it.

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the selection |
| `⏎` | Unfold or fold the selected agent's last steps, or the workflow run's phases |
| `x` | Stop the selected agent, if it is running (Agents only) |

## MCP servers and Skills tabs

These keys work as soon as the tab is open with `4` or `5`, or after you have clicked in it.

| Key | Action |
| --- | --- |
| `↑` / `↓` | Move the selection |
| `⏎` | Show the MCP server's details, or run or install the skill |
| `/` | Filter skills; `esc` clears the filter |

## Terminal view

| Key | Action |
| --- | --- |
| `⌘T` / `Ctrl+Shift+T` | New shell |
| `⌘W` / `Ctrl+Shift+W` | Close the current shell |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous shell |
| `⏎`, in an exited shell | Restart it |

Everything else you type goes to the shell, `⌃C` and `esc` included.

## Code view

| Key | Action |
| --- | --- |
| `⌘P` / `Ctrl+P` | Go to file |
| `⌘S` / `Ctrl+S` | Save |
| `⌘W` / `Ctrl+W` | Close the tab |
| `⌘\` / `Ctrl+\` | Split the editor |
| `⌘⇧F` / `Ctrl+Shift+F` | Search in files |
| `⌘⇧M` / `Ctrl+Shift+M` | Show or hide the problems panel |
| `⌘L` / `Ctrl+L` | Send the selection, or the problem under the caret, to a session |

In the file explorer, `↑` / `↓` move, `→` / `←` expand and collapse, and `⏎` opens.

## Orchestrator

| Key | Action |
| --- | --- |
| `⌘⏎` / `Ctrl+⏎`, on a proposed plan | Approve the plan |
| `⌥↑` / `⌥↓` (`Alt`), on a step while editing the plan | Move the step |
| `⌫` or `Del`, on a step while editing the plan | Drop the step |
| Arrow keys, `Home`, `End`, in the fleet | Move between steps |
| `⏎`, on a fleet step | Open its session |

## Settings

`esc` closes Settings. On the Accounts page:

| Key | Action |
| --- | --- |
| `←` / `→` | Previous / next provider |
| `↑` / `↓` | Move through the provider's accounts |
| `⏎` | Make the selected account the default |
| `r` | Rename it |
| `Del` or `⌫` | Remove it, after a confirmation |
| `a` | Add an account |

## GitHub and GitLab

With the list focused, `↑` / `↓` move through the pull or merge requests, or through the commits.
