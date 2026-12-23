# Changes & terminal

The session header switches between three views of a session: **Conversation**, **Changes** and
**Terminal**. This page covers the last two, the Changes tab of the session panel, and how they adapt when
a session's directory lives inside WSL.

| Key | Does |
| --- | --- |
| `d` | Opens or leaves the Changes view |
| `t` | Opens or leaves the Terminal |
| `]` | Shows or hides the session panel |

![The Changes view: the file tree, a unified diff, Stage all and Commit](/screenshots/changes.png)

## The Changes tab

The session panel, on the right, has a **Changes** tab: the working tree at a glance, next to the
conversation. It shows the totals (`+97 −31 in 7 files`) over a folder tree, with buttons to fold every
folder, filter files and refresh the git status. The tab's count is the number of uncommitted files.

Click a file to open it in the Changes view. `Ctrl`/`Cmd`-click opens it in your editor instead.

When the session's branch has an open pull or merge request, a card shows its state, its checks and
whether it can be merged, with a **Merge** button and **Details**, which opens it on the
[repository page](/guide/repositories).

At the bottom:

- **Review N files** opens the Changes view.
- **Create PR** (**Create MR** on GitLab) asks the agent to commit, push and open the request, or to
  update the one that already exists. It goes out as an ordinary message, so it is unavailable while a turn
  is running. It needs the `gh` or `glab` CLI signed in.

## The Changes view

The Changes view is where you read the diff and commit.

### File tree

Changed files are in a collapsible folder tree on the left. Each one carries a letter: `M` modified,
`A` added, `U` untracked, `D` deleted, `R` renamed.

`↑`/`↓` move the cursor, `→` expands a folder or steps into it, `←` collapses it or goes to its parent, and
`⏎` opens the file under the cursor.

`/` focuses the filter box and `Esc` clears it. Filtering only changes what you see: if it hides files that
are part of the commit, the bar at the top says how many.

### Reading a diff

The body shows one file at a time as a unified diff, with old and new line numbers. When a line was
edited rather than replaced, the **changed words** inside it are emphasised, so a one-character rename
doesn't read as a whole red line beside a whole green one. Lines with too little in common get no emphasis.

Binary files and changes with no content, such as a pure rename, show a short placeholder. There is no
side-by-side view, and conflicted files have no special treatment.

**Mark reviewed** ticks off a file, and the bar at the top counts your progress. If the agent then changes
the file's line counts, the tick falls off, because it needs a second look. Marks are not kept after you
quit.

### Stage and commit

- **Commit…** (`c`) commits the files that are **included in the tree**, which is all of them by default.
  Hover a file and untick its box to leave it out. The button then reads **Commit 3…**. Type a message and
  press `⏎`; `Esc` cancels. If git refuses, for example because a hook failed, the error is shown and your
  message is kept.
- **Stage all** (`s`) runs `git add -A`. You don't need it before committing from here, since the included
  files are staged for you.

Everything else — branching, pushing, resetting, discarding — is done by the agent or from the Terminal.

### Staying up to date

The view refreshes when the agent edits a file, when something else changes the folder, and after you
commit. Changes inside build and dependency folders (`node_modules`, `target`, `dist`…) don't trigger a
refresh. If something looks stale, use the refresh button in the Changes tab.

## The terminal

The Terminal is a real shell in the session's working directory: `pwsh` (or Windows PowerShell) on Windows,
your `$SHELL` on macOS and Linux, started as a login shell. The agent can't see it unless you paste output
into the conversation.

### Several shells

A session can have up to **6** shells, shown as tabs above the terminal:

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| New shell | `⌘T` | `Ctrl+Shift+T` |
| Close shell | `⌘W` | `Ctrl+Shift+W` |
| Next / previous | `⌃⇥` / `⌃⇧⇥` | `Ctrl+Tab` / `Ctrl+Shift+Tab` |

Double-click a tab to rename it. The same actions are in the command palette (**Shell: new**, **Shell:
close**, **Shell: next**, **Shell: rename**). A dot on a tab means it has output you haven't seen.

Shells keep running when you switch view or session, and their recent output is back when you return.
They stop when you close them, remove the session or quit Francois.

**⌘K → Open shell pane…** opens a terminal at a project's root in a pane of its own, without a session.

### Keyboard

While the terminal has focus, everything you type goes to the shell, `⌃C` and `⌃L` included. Only the
shortcuts above and the command palette (`⌘K` / `Ctrl+K`) are kept by Francois, along with the few that
switch panes and open session settings.

When a shell exits, a line in the terminal tells you. Press `⏎` to start a fresh one in its place.

## WSL support

On Windows, a session can run its agent inside WSL, and a repository can live in the WSL filesystem
(`\\wsl$\<distro>\…` or `\\wsl.localhost\<distro>\…`). Francois follows one rule:

> **Git follows the filesystem. The shell and the agent follow the runtime.**

### Git

| Working directory | Git runs as |
|---|---|
| `\\wsl$\<distro>\…` or `\\wsl.localhost\<distro>\…` | `wsl.exe -d <distro> --cd <linux-path> -- git …` |
| A drive-letter path (e.g. `D:\acme-api`) | ordinary Windows `git …` |

So a WSL session on a Windows drive still gets full-speed Windows git, and commits in a WSL repository use
the distro's own git identity.

File-change notifications are unreliable across that boundary, so Francois doesn't watch WSL folders. Those
sessions still refresh when the agent edits a file and when you open the view or commit; for anything else,
use the refresh button.

### Shells

| Session runtime | Shell | Starts in |
|---|---|---|
| `native` | The Windows shell | The session's directory |
| `wsl` | The distro's default shell | The same directory, as a Linux path |

### Paths

WSL directories are shown as `<distro>:/path`, such as `Ubuntu:/home/u/api`. When the directory names a
distro, that is the one Francois uses.

If you pick a WSL directory for a session that runs natively, the New task dialog warns that git will be
slow and that changes won't update live. It doesn't stop you.
