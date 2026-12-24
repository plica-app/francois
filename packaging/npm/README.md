# francois

**Model-agnostic mission control for your coding-agent fleet** — installed without an installer.

Francois is a desktop app that runs and supervises many coding-agent sessions from one window:
Claude Code, Codex, Grok, Gemini and OpenAI-compatible endpoints. Each session gets its own
transcript, changes and terminals, and the ones waiting on you come first.

```sh
npm i -g francois --allowed-scripts=francois
```

`--allowed-scripts=francois` lets npm run this package's postinstall, which is
what installs the app — without it npm installs only the launcher.

Then launch it **from the Start Menu, Launchpad or your applications menu** like
any other app — or type `francois` in a terminal, whichever you prefer.

This package ships no binaries. Its postinstall downloads the platform build from
the matching [GitHub release](https://github.com/plica-app/francois/releases),
verifies it against a sha256 digest baked in at publish time, and registers it
with your desktop.

## What gets installed where

| | |
|---|---|
| **Windows** | a Start Menu shortcut, plus an entry in Settings → Installed apps |
| **macOS** | the app bundle in `~/Applications` — Spotlight, Launchpad and the Dock all find it |
| **Linux** | a `.desktop` launcher and icon under `~/.local/share` |

All per-user: no administrator rights, no elevation prompt. On Windows the app
itself lives in `%LOCALAPPDATA%\francois\app-<version>`, outside the npm package.

Run `francois uninstall` to remove it all again — current npm (v7+) doesn't run
the `preuninstall` hook a plain `npm uninstall -g francois` would need, so that
alone leaves the app and its Start Menu entry behind on Windows, the bundle in
`~/Applications` on macOS, and the `.desktop` entry on Linux.

## Why install this way

Windows SmartScreen and macOS Gatekeeper key off the Mark-of-the-Web /
`com.apple.quarantine` attribute that a **browser** attaches at download time.
Binaries fetched by a CLI never carry one — so the same unsigned build that gets
blocked when downloaded as a `.dmg` or `.exe` launches clean from here. No
certificate, no *More info → Run anyway*, no right-click → Open.

## Requirements

- Node 18+
- An agent to run. [Claude Code](https://claude.com/claude-code) is the default: `claude` on your `PATH`, authenticated. Codex, Grok and Gemini need their own CLI; an OpenAI-compatible endpoint needs only a key
- `git` on your `PATH` — powers the Changes view and worktrees
- Windows only: the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (preinstalled on Windows 11 and current Windows 10)

Prebuilt for macOS (universal), Windows x64 and Linux x64. On anything else,
[build from source](https://github.com/plica-app/francois#build-from-source).

## Usage

| Command | Effect |
|---|---|
| `francois` | launch the app and return to the shell |
| `francois --attach` | launch it in the foreground with its output attached |
| `francois --version` | print the app + package versions |
| `francois shortcut` | re-register the desktop entry (after deleting it, or a headless install) |
| `francois shortcut --remove` | unregister it; on Windows and macOS this also deletes the app, so reinstall to get it back |
| `francois uninstall` | unregister the desktop entry, then remove the npm package — the supported way to uninstall |
| `francois --help` | usage |

These manage extensions on disk, and work with the app closed:

| Command | Effect |
|---|---|
| `francois ext install <name\|path\|git-url>` | install an extension; it stays disabled until you enable it in the app |
| `francois ext list` | list installed extensions |
| `francois ext remove <id>` | delete one |

And these talk to the running app (add `--json` for machine-readable output):

| Command | Effect |
|---|---|
| `francois version` | the running app's version |
| `francois sessions` | list its sessions |
| `francois agents --status` | list a session's agents |
| `francois session status [<id>]` | one session's state |
| `francois session wait <id>…` | wait until sessions stop or need you |
| `francois session spawn` | spawn sessions; for orchestrator sessions only |

Environment: `FRANCOIS_SKIP_DOWNLOAD=1` skips the postinstall download,
`FRANCOIS_DOWNLOAD_BASE` overrides the release host (mirrors, air-gapped setups).

## An update installed, but the app still shows the old version

Node version managers keep global npm packages in separate directories. After
switching Node versions, a shortcut or taskbar pin can still open the previous
copy even though `npm i -g francois@latest --allowed-scripts=francois` updated the active one.

Finish your sessions and quit Francois, then run `francois` in the terminal where
you installed the update. Run `francois shortcut` there to refresh the desktop
entry. On Windows, replace an old taskbar pin if it still opens the previous copy.
Windows desktop shortcuts use the installation's resolved executable path, so
switching NVM's active Node version does not change which copy they open. Terminal
launches still follow the active Node installation. To select a particular copy
for desktop launches, run that copy's `francois shortcut` command.

[Documentation](https://plica-app.github.io/francois/) ·
[Source](https://github.com/plica-app/francois) ·
[AGPL-3.0](https://github.com/plica-app/francois/blob/main/LICENSE)
