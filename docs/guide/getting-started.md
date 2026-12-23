# Getting started

## Install

```sh
npm i -g francois --allowed-scripts=francois
```

Keep `--allowed-scripts=francois`: recent npm no longer runs a global package's install scripts
unless they are allowed by name, and the postinstall is what downloads and registers the app.
Without it, npm installs the `francois` launcher and nothing else.

Then open Francois from the **Start Menu, Launchpad, or your applications menu** like any other
app — or type `francois` in a terminal, whichever you prefer.

This is a real install, not just a command on your `PATH`: the package's postinstall downloads
the matching platform build from the project's [GitHub releases](https://github.com/plica-app/francois/releases),
verifies it against a published sha256 digest, and registers it with your desktop.

| Platform | What gets registered |
| --- | --- |
| Windows | a Start Menu shortcut, and an entry in Settings → Installed apps |
| macOS | the app in `~/Applications` — found by Spotlight, Launchpad, and the Dock |
| Linux | a `.desktop` launcher and icon under `~/.local/share` |

Everything is **per-user** — no administrator rights, no elevation prompt. To uninstall, run
`francois uninstall`: `npm uninstall -g francois` alone does **not** clean up fully, because current
npm doesn't run the hook that removes the desktop entry. See [The francois CLI](/reference/cli) for the full command
reference.

### Why no security warnings

Windows SmartScreen and macOS Gatekeeper key off the Mark-of-the-Web / `com.apple.quarantine`
attribute that a **browser** attaches at download time. A binary fetched by npm's postinstall
never carries one — so the same unsigned build that would get blocked as a browser-downloaded
`.exe` or `.dmg` launches clean here. No certificate, no *More info → Run anyway*, no
right-click → *Open*.

Every push to the project's `main` branch cuts a new version, so installing always gets you the
newest build; `npm i -g francois@latest --allowed-scripts=francois` moves an existing install forward.

### Or use the native installers

Prebuilt installers are attached to every [GitHub release](https://github.com/plica-app/francois/releases/latest):
Windows (`.exe`/`.msi`), macOS universal (`.dmg`, Apple Silicon + Intel), Linux (`.AppImage`/`.deb`).
These are **unsigned** — the browser download marks them, so on Windows you'll need
*More info → Run anyway* in the SmartScreen prompt, and on macOS, right-click the app →
*Open* (or `xattr -cr /Applications/Francois.app`).

## Requirements

- **Node 18+** for the npm install.
- **An agent to run.** [Claude Code](https://claude.com/claude-code) is the default: install and
  authenticate it, with `claude` on your `PATH`. Codex, Grok and Gemini need their own CLI, and an
  OpenAI-compatible endpoint needs only a key. See [Accounts & usage](/guide/accounts).
- **`git`** on your `PATH` — powers Changes and worktrees.
- **Windows only**: the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/)
  (already installed on Windows 11 and current Windows 10).
- **Using WSL?** A session created with the WSL runtime runs `claude` and git *inside* your
  **default** WSL distro — so both must be installed and authenticated there too, not just on
  Windows. See [Changes & terminal](/guide/diff-and-shell).

## Build from source

```sh
# prerequisites: Node 20+, Rust stable, and the Tauri 2 platform dependencies
npm ci
npm run dev:app        # run it (dev identity — safe next to an installed Francois)
npm run build:app      # produce installers (stable identity: Francois)
npm run build:app:dev  # produce installers (dev identity: Francois Dev)
```

The dev and stable builds are **separate apps** (`com.francois.dev` vs. `com.francois.desktop`)
with separate data directories, so you can run both at once without sessions colliding — handy
if you're testing a change while the installed version keeps running your real sessions.

## Your first session

1. Open Francois and press `n`, or the **+** at the top of the roster, to open **New task**.
2. Choose **Blank task** and describe what the agent should do. Leave the prompt empty to start an
   idle session instead.
3. Name the session and pick where it runs. Without a project, choose a working directory. To reuse a
   repo with its own defaults, register it as a [project](/guide/sessions-and-projects) from
   Settings.
4. Pick a model. In a git repo, **Where it works** also lets you choose between the current checkout
   and a dedicated [worktree](/guide/worktree-isolation).
5. Open **Advanced** if you want to change the effort, the [account](/guide/accounts), the profile,
   the permission mode or the response mode. The account is fixed once the session exists.
6. Press **Start task** (`⌘⏎` / `Ctrl+Enter`). Your prompt goes out as the first message.

When the agent wants to do something that needs your approval, the session moves to **Needs you** at
the top of the roster. Answer from there, or from the transcript.

From here, `d` and `t` switch to the session's Changes and Terminal, `[` and `]` fold the roster and
the session panel, and `⌘K` / `Ctrl+K` opens the command palette for everything else. The
[Interface tour](/guide/interface-tour) walks through every part of the window.

## Staying up to date

Every push to `main` cuts a release, and Francois checks for one itself. When a newer version exists,
an **arrow button** appears next to the version in the app bar, and `⌘K` → **Check for updates**
checks on demand. The button opens the release notes and installs the update. Francois has to quit to
do that, so the button stays disabled while a turn is running.

`npm i -g francois@latest --allowed-scripts=francois` does the same thing from a terminal. If
Francois was not installed through npm, the update window shows you a command to copy instead.
On Windows the app itself lives in `%LOCALAPPDATA%\francois\app-<version>` rather than inside the npm
package, so an update never has to fight a running copy for the package directory.
