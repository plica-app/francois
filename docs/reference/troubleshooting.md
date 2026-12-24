# Troubleshooting

This page covers the problems most likely to come up around installing, launching, and running
Francois day to day — and what's actually happening under the hood in each case, so the fix
makes sense rather than being a blind incantation.

## `npm i -g francois` fails, or nothing installs

Francois ships as an npm package with no bundled binaries: the postinstall script downloads the
matching platform build from the project's GitHub releases, verifies it against a sha256 digest
baked in at publish time, and registers it with your desktop (Start Menu shortcut on Windows,
app bundle in `~/Applications` on macOS, `.desktop` launcher on Linux). If the install itself
fails, check:

- **The install scripts were skipped.** If `npm i -g francois` finishes but `francois` says the
  app payload is missing, npm did not run the postinstall. Recent npm only runs a global
  package's install scripts when they are allowed by name — reinstall with
  `npm i -g francois@latest --allowed-scripts=francois`.
- **Windows: `EBUSY: resource busy or locked, rename …\francois`.** Something still holds a
  handle inside the package directory — usually a copy of Francois (or a terminal it
  started) that is still running. Quit Francois, close its terminals, and run the install again.
- **Node version.** Francois requires **Node 18+**. Check with `node --version` and upgrade if
  needed.
- **Network access to GitHub releases.** The postinstall downloads from
  `https://github.com/plica-app/francois/releases`. On a locked-down network or CI box, set
  `FRANCOIS_DOWNLOAD_BASE` to point at a mirror, or `FRANCOIS_SKIP_DOWNLOAD=1` to skip the
  download step entirely (for example in an air-gapped setup where the binary is provisioned
  another way).
- **Unsupported platform.** Prebuilt archives only exist for macOS (universal), Windows x64, and
  Linux x64. On anything else, the postinstall has nothing to fetch — build from source instead.

## The app won't launch, or sessions won't start

If `npm i -g francois` completed but something doesn't start, check in order:

- **The agent's CLI on `PATH`, and signed in.** A session runs on `claude`, `codex`, `grok` or
  `gemini`, depending on its account. If that CLI isn't found or isn't signed in, the app opens
  fine but the session fails. **Settings › App › Accounts** shows which ones are missing.
- **`git` on `PATH`.** Required for the Changes view and for worktree-isolated sessions.
  Without it, git-backed features fail even if everything else is fine.
- **Windows: the WebView2 runtime.** Francois's UI is a webview rendered by WebView2. It's
  preinstalled on Windows 11 and current Windows 10, but a stripped-down or older Windows install
  may be missing it — install it from Microsoft's WebView2 runtime page if the app fails to
  render at all.
- **Re-register the desktop entry.** If the Start Menu shortcut / Dock icon / `.desktop` launcher
  is missing or broken (for example after a headless install, or if the entry was deleted by
  hand), run `francois shortcut` to re-register it without touching the underlying npm package.
- **Run attached for diagnostics.** `francois --attach` launches the app in the foreground with
  its output attached to your terminal, which is the quickest way to see why it's failing rather
  than silently not appearing. A crash also leaves a trace — see
  [Where the logs are](#where-the-logs-are).

## No SmartScreen / Gatekeeper warning — is that expected?

Yes. Windows SmartScreen and macOS Gatekeeper key off the Mark-of-the-Web / `com.apple.quarantine`
attribute that a **browser** attaches at download time. Because Francois's postinstall fetches
the binary via a CLI (npm) rather than a browser, the download never carries that attribute — so
the same unsigned build that would get blocked as a `.dmg` or `.exe` download launches clean
here, with no certificate prompt and no *More info → Run anyway* / right-click → Open step. This
is the reason the package installs this way at all, not a sign that verification was
skipped — the sha256 digest check still runs during postinstall regardless.

## "Previous thread unavailable — start a new session to continue"

Francois saves each session's conversation and the identifier of the agent's own thread, and resumes
that thread when you send the next message after reopening the app.

Sometimes the agent no longer has it. The message then fails and this banner appears. Francois does not
quietly carry on in an empty thread, because the agent would answer without knowing anything of what
came before.

The conversation stays readable. To continue, start a new session and copy over what matters.

## Orphaned worktree directories

Sessions can run in a dedicated `git worktree`, created at
`<repo-parent>/.francois-worktrees/<repo-name>/<branch-slug>`. A directory can be left there without a
session in two cases:

- the app was killed while it was creating the worktree;
- you removed the session and kept its worktree.

When you remove a session, its confirmation offers to remove the worktree too. If the worktree has
uncommitted files or unpushed commits, a warning says so, but you can still go ahead: **uncommitted
changes are then lost**. The branch, and so every commit on it, is always kept.

**To clean up by hand**, work from the **source repository**, not from the worktree:

```sh
git worktree list            # what git considers a live worktree
git worktree remove <path>   # refuses if there are uncommitted changes
git worktree prune           # after deleting a directory yourself
```

If you only want to go back to work in one, there is nothing to clean: start a session on that branch,
and Francois offers to open the existing worktree instead of creating another.

## A WSL session misbehaves (spawn fails, no diff, wrong git identity)

A session created with the **WSL runtime** runs its agent, git and its terminals inside a WSL
distribution, so what is installed on Windows doesn't count.

Which distribution depends on the session's directory. A WSL path (`\\wsl.localhost\<distro>\…`) uses
the distribution it names. A Windows path uses your **default** one: `wsl -l -v` shows which that is,
and `wsl --set-default <name>` changes it.

Check inside that distribution (`wsl -d <name>`):

- The agent's CLI is installed there, for example with `claude --version`.
- `git` is installed there, and its identity (`git config user.name` / `user.email`) is what you
  expect. Commits made from a WSL session use the distribution's git config, not Windows'.
- The repository is on the WSL filesystem (`~/...`) rather than a mounted Windows drive
  (`/mnt/c/...`), which works but can make the Changes view noticeably slower.

An orchestrator cannot run under WSL.

## An orchestrator doesn't start its sessions

- **It is in NEEDS YOU.** Its plan is waiting for your approval.
- **The fleet is paused.** It always is after a restart if steps were still queued. Click **Resume**.
- **The token budget is spent, or every parallel slot is taken.** Raise them with **Limits** in the
  fleet header.
- **A step waits on one that failed.** It will not start by itself. **Start now** starts it anyway.
- **A step failed at once.** Its card gives the reason. A branch already in use by another worktree is
  one: drop the step and ask for another plan.

More in [Orchestrator](/guide/orchestrator).

## Jira refuses the token, or a ticket is missing

- **Jira refused the saved token.** It has probably expired. Create a new one, **without scopes**, and
  use **Replace token** in Settings › App › Jira.
- **A ticket isn't in the list.** Its Jira project must be mapped, it must match the query, and the app
  must not be narrowed to another project. Each query lists 50 tickets at most.
- **"No Jira account covers …".** The project's mapping, or the account it used, was removed. Map it
  again.
- **The ticket didn't move.** Either no status is chosen in Settings, or the ticket's workflow has no
  transition to it from where it is now.

## `francois` says the app isn't running

`francois sessions` and the other commands that talk to the app need it to be open, under the same user
account. They look for the installed app; `FRANCOIS_SOCKET` points them at another one, such as a
development build. See [The francois CLI](/reference/cli).

## Where the logs are

In the application data directory
([where that is](/reference/configuration#where-francois-keeps-its-data)):

| File | Holds |
| --- | --- |
| `panic.log` | One entry per crash. The first place to look when the app "just closed". |
| `sessions.log` | Written when `sessions.json` could not be read. The unreadable file is set aside, not overwritten. |
| `stream.log` | Agent output Francois did not recognise, and ignored. |

## Uninstalling cleanly

Use the app's own uninstall command rather than a bare npm uninstall:

```sh
francois uninstall
```

This unregisters the desktop entry (Start Menu shortcut, `~/Applications` bundle, or `.desktop`
launcher) and then removes the npm package — the supported, complete way to remove Francois.

A **bare `npm uninstall -g francois`** is not equivalent: current npm (v7+) doesn't run the
package's `preuninstall` hook that a plain uninstall would need to clean up the desktop
integration. The npm package itself is removed, but the app bundle, Start Menu shortcut, or
`.desktop` entry is left behind on disk.

If you only want to remove the desktop shortcut without touching the npm package (for example to
re-register it fresh), use:

```sh
francois shortcut --remove
```

followed by `francois shortcut` to re-create it, if needed — this pair never installs or removes
the underlying package, only the desktop registration.
