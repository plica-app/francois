<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/public/francois-mark-dark.svg" />
  <img src="docs/public/francois-mark-light.svg" width="96" alt="Francois logo" />
</picture>

# Francois

**Model-agnostic mission control for your coding-agent fleet.**

One window: every session, its transcript, its diff, its agents — and a real shell.

[![build](https://github.com/plica-app/francois/actions/workflows/release.yml/badge.svg)](https://github.com/plica-app/francois/actions/workflows/release.yml)
[![install](https://img.shields.io/badge/npm_i_--g-francois-eceae5)](https://www.npmjs.com/package/francois)
[![platforms](https://img.shields.io/badge/Windows_·_macOS_·_Linux-24262d)](https://github.com/plica-app/francois/releases)
[![stack](https://img.shields.io/badge/Tauri_2-Rust_core_·_React-24262d)](#under-the-hood)
[![license](https://img.shields.io/badge/license-AGPL--3.0-24262d)](LICENSE)

</div>

![Francois in use](docs/public/screenshots/francois.gif)

**[Read the documentation](https://plica-app.github.io/francois/)**

## Why

A coding agent stopped being one terminal tab a long time ago. You've got a refactor running in one repo, tests being written in another, an infra change waiting for review in a third — and you're alt-tabbing between them like it's air-traffic control with sticky notes.

Francois turns that into an actual control room. It spawns and supervises many agent sessions across project directories, streams their activity into a structured UI, and puts a **real terminal** next to the AI — so you never leave the window to run something yourself. A session can run on [Claude Code](https://claude.com/claude-code), Codex, Grok, Gemini or any OpenAI-compatible endpoint.

It's a **native desktop app** (Tauri 2: Rust core, system webview — no Electron). The interface is quiet graphite, and colour is reserved for state: cyan is running, violet is waiting on you. Dark or light, keyboard-first, full mouse support.

## What you get

![A session: the roster on the left, the transcript in the middle, the session panel on the right](docs/public/screenshots/session.png)

### Sessions

**A roster sorted by what wants you** — every session in one list, grouped by state: needs you, running, idle, archived. A blocked session is never the fourth row down, and you can allow or deny its request from the row itself. Scope the list to one project, or put up to four sessions side by side.

**A calm transcript** — not scraped terminal output. Francois reads each runtime's structured event stream, so messages, tool calls and subagents render as what they are, live. Tools are a thread of one-line steps you can open to see what ran; approvals and questions are steps too. `v` switches between Focus, which folds the work, and Detailed, which leaves it open.

**A session panel** — `]` shows what surrounds the conversation: **Changes** (the working tree), **Activity** (subagents and workflow runs) and **Context** (what fills the context window, MCP servers, skills). A session started from a Jira ticket gets a **Ticket** tab as well.

**Changes you can commit** — a folder tree with a filter, a unified diff with word-level emphasis, stage all and commit, without leaving the app.

**Real shells** — PTY-backed terminals in the session's directory, several per session. Not a toy console — your actual shell.

**Durable sessions, isolated when you want** — quit, reopen, and your fleet is still there: transcripts, model, context usage. Run a session in its own `git worktree`, or attach it to one that already exists.

### Bigger pieces of work

**Orchestrator** — give a goal to an orchestrator session and it proposes a plan of child sessions. By default you approve, edit or deny that plan before anything starts, and you set the limits: projects in scope, sessions at once, total sessions, token budget. The fleet reads as a timeline with one card per step. An orchestrator never merges, and never answers a child's approval for you. See [Orchestrator](https://plica-app.github.io/francois/guide/orchestrator).

![An orchestrator session and its fleet timeline](docs/public/screenshots/orchestrator.png)

**Jira tickets** — connect one or several Jira accounts and start a session from a ticket: name, branch and first message come from it, and you can edit them. Follow the acceptance criteria in the Ticket tab, then hand the ticket back. Francois writes to Jira in four ways only — move at start, move at hand-back, comment, log time — and each one can be switched off. See [Jira tickets](https://plica-app.github.io/francois/guide/jira).

**GitHub and GitLab** — pull and merge requests, commits, branches and worktrees, with CI checks and their logs in the app. It reuses the authentication of the `gh` / `glab` CLI, so there is nothing to sign in to twice.

**A code editor** — Monaco over a file explorer, with split editors, quick open, search in files and a problems panel. Language servers for TypeScript, Rust, Python and Go, when you have them installed, and grammars and snippets from Open VSX. Send a selection to a session, or see what an agent changed in a file. See [Code editor](https://plica-app.github.io/francois/guide/code-editor).

### Your setup

**Several runtimes, several accounts** — Claude Code, Codex, Grok and Gemini sign in through their own CLI; OpenAI-compatible endpoints take a key. Keep several accounts side by side, set a default per project, and check a plan's limits and reset times from the app bar. See [Accounts](https://plica-app.github.io/francois/guide/accounts).

**Projects, groups and profiles** — register a repo once with its session defaults and coding standards, group related checkouts under one name, and save a way of working as a named profile. **Overview** shows every project at once: what needs you, what is running, what just happened.

**Approvals and permission rules** — allow or deny once or always, change a session's permission mode along the way, and edit the standing rules in Claude Code's own `settings.json`.

**Notifications you'll actually notice** — a desktop banner and a short tone when a session is blocked or its turn lands. Mute each kind separately; sounds stay silent under OS Do Not Disturb.

**Away from the desk** — hand a Claude Code session to its native Remote Control and continue it from your phone or claude.ai, or adopt a Claude Code on the web session into Francois.

**Extensions** — drop an `extension.json` in `~/.francois/extensions/` and get a tab fed by commands you already have, rendered as tables, stat tiles, key-value lists or a live log. A manifest only declares commands, and nothing runs until you've read them and agreed. Change the manifest and it asks again.

**The `francois` command** — query the running app from any terminal: `francois sessions`, `francois agents --status`, `francois session wait`. See the [CLI reference](https://plica-app.github.io/francois/reference/cli).

## Keyboard

| Key | Action |
|---|---|
| `⌘K` / `Ctrl+K` | Command palette |
| `n` | New task |
| `1` / `2` | Focus the roster / the main pane |
| `↑` `↓` `⏎` | Move through the roster · open the session |
| `/` | Filter sessions (or files, in Changes) |
| `d` / `t` | Toggle Changes / Terminal |
| `o` | Toggle Overview |
| `3`–`6` | Open agents / MCP servers / skills / workflows (again returns to the conversation) |
| `v` | Switch the transcript between Focus and Detailed |
| `[` / `]` | Fold the roster / show or hide the session panel |
| `a` | New agent in the current session |
| `w` | Close the open agent or workflow tab |
| `s` / `c` | Stage all / commit (in Changes) |
| `⌘,` / `Ctrl+,` | Session settings |
| `⌘1`–`⌘4` / `Ctrl+1`–`Ctrl+4` | Focus a pane, when split |
| `↑` `↓` | Recall previous messages (in the composer) |
| `Ctrl+C` | Stop the running turn (in the composer) |

Single-key bindings stand down while you type in an input or a terminal, and in the Code view; `⌘K` always works. The [full list](https://plica-app.github.io/francois/reference/keyboard-shortcuts) is in the docs.

## Install

```sh
npm i -g francois --allowed-scripts=francois
```

`--allowed-scripts=francois` lets npm run the package's postinstall — the step that actually downloads and registers the app. Recent npm skips a global package's install scripts unless they are allowed by name, and without the flag you get a `francois` command with no app behind it.

Then open it from the **Start Menu, Launchpad or your applications menu** like any other app — or type `francois` in a terminal, whichever you prefer.

**No installer, and no security warnings.** SmartScreen and Gatekeeper key off the Mark-of-the-Web / `com.apple.quarantine` attribute that a *browser* attaches at download time — a binary fetched by npm never carries one, so the same unsigned build launches clean. No certificate, no *More info → Run anyway*, no right-click → *Open*.

It really is installed, not just a command on your `PATH`:

| | |
|---|---|
| **Windows** | Start Menu shortcut, and an entry in Settings → Installed apps |
| **macOS** | the app in `~/Applications`, found by Spotlight, Launchpad and the Dock |
| **Linux** | a `.desktop` launcher and icon under `~/.local/share` |

All per-user — no admin rights, no elevation prompt. The download is checked against a published sha256. To remove everything, run `francois uninstall`: a plain `npm uninstall -g francois` does not clean up the app and its desktop entry.

Every push to `main` cuts a new version, so installing is always the newest build. When there is a newer one, an update button appears next to the version in the app bar — or run `npm i -g francois@latest --allowed-scripts=francois` yourself.

<details>
<summary>Or use the native installers</summary>

**[Grab the latest release](https://github.com/plica-app/francois/releases/latest)** — Windows (`.exe`/`.msi`), macOS universal (`.dmg`, Apple Silicon + Intel), Linux (`.AppImage`/`.deb`). Every version ever shipped is in [releases](https://github.com/plica-app/francois/releases).

> These are **unsigned**, and the browser download marks them: on Windows, SmartScreen → *More info → Run anyway*; on macOS, right-click the app → *Open* (or `xattr -cr /Applications/Francois.app`).

</details>

**You need:**
- [Node 18+](https://nodejs.org) for the npm install
- An agent to run: [Claude Code](https://claude.com/claude-code) installed and authenticated, with `claude` on your `PATH`, is the default. Codex, Grok and Gemini need their own CLI; an OpenAI-compatible endpoint needs only a key
- `git` on your `PATH` (powers Changes and worktrees)

### Build from source

```sh
# prerequisites: Node 20+, Rust stable, and the Tauri 2 platform deps
npm ci
npm run dev:app        # run it (dev identity — safe next to an installed Francois)
npm run build:app      # produce installers (stable identity: Francois)
npm run build:app:dev  # produce installers (dev identity: Francois Dev)
```

Dev and stable are separate apps (`com.francois.dev` vs `com.francois.desktop`) with
separate data directories — run both at once, sessions never collide.

## Under the hood

- **Core**: Rust — session lifecycle, one adapter per runtime (Claude Code over `stream-json`, Codex over its app server, Grok and Gemini over the Agent Client Protocol, and a built-in agent loop for OpenAI-compatible endpoints), PTY management, git via the system CLI.
- **Frontend**: React 18 + TypeScript (`strict`), zustand, xterm.js, Monaco, plain CSS design tokens with per-feature stylesheets, self-hosted Geist and Geist Mono.
- **Contract-first**: frontend↔core payload shapes live in [`contract/`](contract/) — the Rust core mirrors them with serde.
- **Spec-driven**: features are built from a frozen spec in [`specs/`](specs/). Stack, conventions and design rules are in [`CONVENTIONS.md`](CONVENTIONS.md).
- **CI**: typecheck + vitest + cargo test on every PR. Every push to `main` cuts a version — the next semver is derived from the conventional commits since the last tag, built for all three OSes, attached to a GitHub release, and published to the [`francois` npm package](packaging/npm). No manual step at any point.

More in [Architecture](https://plica-app.github.io/francois/guide/architecture).

## Known gaps

- Only Claude Code can be an orchestrator, and an orchestrator cannot run under WSL. The other runtimes have fewer features in general.
- Gemini sign-in and a full Gemini session have not been checked with a real account.
- A message sent while the agent works waits for the end of the turn. To redirect it sooner, stop the turn.
- The window goes down to 720px wide, but not every screen is tuned for it.

## The name

Named after **Claude François** — the French singer with the immaculate choreography. He kept a stage full of Claudettes perfectly in sync; Francois does the same for a fleet of Claudes. *Comme d'habitude.*

## License

[AGPL-3.0](LICENSE) © 2026 Antoine Gimenez. Use it, study it, fork it — but if you distribute or host a modified version, your version must stay open under the same license.
