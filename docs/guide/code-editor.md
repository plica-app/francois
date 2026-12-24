# Code editor

**Code**, in the app bar, turns the window into an editor over one of your projects or a session's
worktree. It uses Monaco, the editor inside VS Code. It is made for reading what an agent did, fixing a
few lines, and handing code back to a session, not for replacing your main editor: **Open in VS Code**
opens the current file there at the same line.

`⌘` in the shortcuts below is `Ctrl` on Windows and Linux.

## Files

The explorer shows one **root** at a time: a project, or the worktree of an open session. Change it with
the picker at the top. Each root keeps its own open tabs until you quit Francois.

The tree lists what git tracks plus new files that are not ignored, up to 20,000. Changed files carry
`M` or `A`, and folders that contain changes show a dot. You cannot create, rename or delete files from
the tree.

| Shortcut | Action |
| --- | --- |
| `⌘P` | Go to file |
| `⌘S` | Save |
| `⌘W` | Close the tab |
| `⌘\` | Split: open the file in a second group |
| `⌘F` | Find in the file |
| `⌘⇧F` | Search in files |
| `⌘⇧M` | Problems |
| `⌘L` | Send the selection to a session |

Good to know:

- A root holds at most 12 tabs. Opening another closes the least recently used one that has no unsaved
  changes.
- A file over 2 MB opens read-only. Over 10 MB, or binary, it is not opened.
- Markers in the margin show what differs from `HEAD`, and the current line shows who last changed it.
  *Code: Toggle inline blame* in the [command palette](/guide/command-palette) hides that.
- If a file changes on disk, it reloads quietly. If you have unsaved edits, a bar offers **Reload** or
  **Keep mine** instead.
- Closing the window with unsaved files asks first.

## Finding things

**Go to file** (`⌘P`) matches loosely on file names. `⌘⏎` opens the result to the side. Type `:42` to go
to a line of the current file, or `@name` to jump to a symbol in it.

**Search in files** (`⌘⇧F`) supports match case, whole word and regular expressions, and can be limited
to some files or folders. It stops at 2,000 matches or 500 files and tells you when it has. **Replace
all** asks for confirmation and skips files with unsaved edits.

**Source control**, in the bar on the left, lists the changed files and opens them for review. Staging
and committing stay in the session's [Changes view](/guide/diff-and-shell).

**Problems** (`⌘⇧M`) lists errors and warnings by file. On a problem in the code, a quick fix also lets
you send it to a session.

## Language servers

TypeScript, JavaScript, JSON, CSS and HTML work with what the editor ships. For completion, navigation,
references and renaming across a whole project, Francois runs a language server **you have installed**:

| Language | Server | Install |
| --- | --- | --- |
| TypeScript, JavaScript | `typescript-language-server` | `npm i -g typescript-language-server typescript` |
| Rust | `rust-analyzer` | `rustup component add rust-analyzer` |
| Python | `pyright-langserver`, or `basedpyright-langserver` | `npm i -g pyright` |
| Go | `gopls` | `go install golang.org/x/tools/gopls@latest` |

It looks in the project's `node_modules/.bin` first, then on the `PATH` of your login shell. For a root
inside WSL, it looks in that distribution and runs the server there.

The status bar shows the server of the current file. If it reads *not installed*, click it to copy the
install command, then click again once it is installed. If it reads *crashed*, click to restart it.

::: warning A language server can run code from the project
TypeScript plugins and build scripts are examples. Francois asks before starting any server in a new
root, and remembers your answer when you choose **Allow**. *Code: Revoke language servers for this
root*, in the command palette, takes it back and stops them.
:::

## Extensions from Open VSX

The **Extensions** view searches [Open VSX](https://open-vsx.org), the open extension registry. Francois
installs only the **declarative** part of an extension: syntax highlighting, language settings such as
brackets and comments, and snippets. It never runs an extension's code.

- An extension that also contains code is marked *Syntax & snippets only*.
- One that contains nothing but code shows **Needs VS Code** and cannot be installed.
- Colour themes are not applied.

Downloads are checked against the registry's checksum. Installed extensions can be switched off or
uninstalled from the same view.

These are not [Francois extensions](/guide/extensions), which add tabs of their own to the app.

## Working with agents

### Send code to a session

Select some lines and press `⌘L`, or click the `+` beside a line to write a comment. The code is attached
above that session's composer. **Nothing is sent until you send your next message**, which will include
it.

If exactly one session works in this root, it goes there. Otherwise you choose. A session holds up to
20 of these at once, and a selection is cut at 400 lines.

### See what an agent changed

When a session edits a file you have open, the changed lines flash and the file's tab shows which
session did it.

**Review** compares the file with `HEAD` in place. **Revert** on a change puts the old lines back, and
prepares a note for the session that edited the file, so that it knows.

From a conversation, clicking a file path opens it here.

::: info
Francois knows about edits made with an agent's file-editing tools. A change made by a shell command,
such as `sed` or a formatter, still reloads the file, but is not attributed to a session.
:::

### While an agent is editing

A file that a session has edited during its current turn becomes **read-only for you** until the turn
ends: *orbit-api is working on this file*. **Unlock anyway** lifts that for the rest of the turn. The
protection only applies to your typing. The agent is never blocked by the editor.
