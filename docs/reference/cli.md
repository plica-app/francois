# The francois CLI

Installing the npm package puts a `francois` command on your `PATH`. It does three things: it launches
and uninstalls the app, it manages extensions on disk, and it talks to the app while it is running.

## Launching and installing

| Command | Effect |
| --- | --- |
| `francois` | Launch the app and return to the shell. |
| `francois --attach` | Launch it in the foreground with its output attached. |
| `francois --version` | Print the app and package versions. Works with the app closed. |
| `francois shortcut` | Re-register the desktop entry — useful after deleting it by hand, or after a headless install. |
| `francois shortcut --remove` | Unregister just the desktop entry, without touching the npm package. |
| `francois uninstall` | Unregister the desktop entry, then remove the npm package. This is the supported way to uninstall. |
| `francois --help` | Usage. |

Anything the command does not recognise is passed on to the app.

## Talking to the running app

These commands need the app to be open. They print a short table, or JSON with `--json`.

| Command | Effect |
| --- | --- |
| `francois version [--json]` | The version of the running app, and of its protocol. |
| `francois sessions [--parent <id>] [--json]` | Every session: name, status, model, directory. With `--parent`, only the sessions that orchestrator started. |
| `francois agents --status [--session <id>] [--json]` | The subagents of a session. Without `--session`, the one that contains the current directory. |
| `francois session status [<id>] [--json]` | One session: status, model, context used, and whether it is waiting on you. |
| `francois session wait <id>… [--timeout <s>] [--json]` | Return when every listed session has stopped or needs you. Up to 16. |
| `francois session wait --request <id> [--timeout <s>] [--json]` | Return when a submitted plan is approved or denied. |
| `francois session spawn …` | Start sessions. Reserved for orchestrators — see [below](#starting-sessions). |

Sessions are named by **id**, never by name; `francois sessions --json` gives the ids. `session status`
can only leave the id out when it runs inside a session, where it means that session.

`--timeout` is in seconds: 110 by default, 540 at most. A wait that runs out prints `timed out` and still
exits with 0, so a script can simply wait again.

`francois sessions --parent <id>` prints an empty list when that session has started none, and fails
with `no such session` when the id is unknown. Sessions whose orchestrator was removed keep its id in
the `parentId` field of `francois sessions --json`.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, including a wait that timed out. |
| 1 | Francois is not running. |
| 2 | An error: wrong usage, unknown session, refused request. |
| 3 | The plan was denied. |

## Starting sessions

```
francois session spawn --task <text|@file> [--name <n>] [--project <p>] [--model <m>]
                       [--permission <mode> | --accept-edits] [--worktree] [--branch <b>]
                       [--base-ref <ref>] [--parent <name|id>] [--json]
francois session spawn --plan <file|-> [--parent <name|id>] [--json]
```

Only an [orchestrator](/guide/orchestrator) session can do this. From a plain terminal, an ordinary
session or an orchestrator's child, the request is refused.

- `--permission` takes `default`, `plan`, `acceptEdits`, `auto` or `bypassPermissions`.
- `--task @file` reads the task from a file. `--name` is derived from the task when you leave it out.
- `--parent` only checks that the caller is the session you name. It cannot act for another one.
- `--plan` reads a JSON **array** of 1 to 16 steps, from a file or from standard input with `-`:

```json
[
  { "name": "api", "project": "orbit", "task": "Add the retry endpoint…" },
  { "name": "ui", "project": "orbit", "task": "Call it from settings…", "after": [1] }
]
```

A step needs a `name` (lowercase letters, digits, `.`, `_` and `-`, up to 48 characters, unique in the
plan) and a `task` (up to 32 KiB). `project`, `model`, `permissionMode`, `worktree`, `branch` and
`baseRef` are optional and fall back to what the orchestrator was created with. `after` lists the
numbers of earlier steps to wait for.

The answer is `awaiting approval · request <id>`, `spawned · <name> <session id>` or
`queued · <name> after 1`. Your approval, the scope and the limits all apply: the command asks, the app
decides.

## How it connects

The command and the app talk over a channel private to your user account. Nothing listens on the
network.

| System | Address |
| --- | --- |
| Windows | `\\.\pipe\com.francois.desktop-<username>` |
| macOS, Linux | `com.francois.desktop.sock` in `$XDG_RUNTIME_DIR` when it is usable, otherwise in `~/.francois/` |

When a session's agent runs `francois`, the app knows which session is calling. It gives each turn three
variables: `FRANCOIS_SOCKET`, `FRANCOIS_SESSION_ID` and `FRANCOIS_SESSION_TOKEN`. The token is random,
kept in memory only, and stops working when the app closes. A wrong token is refused outright. The
Terminal view does not receive these variables, so a command you type there is anonymous: it can read,
but it cannot start sessions.

## Managing extensions

These three verbs work **directly on `~/.francois/extensions/`**: they don't need the app to be running,
and they never enable anything. Enabling is the app's job, behind the consent dialog —
see the [Extensions guide](/guide/extensions).

| Command | Effect |
| --- | --- |
| `francois ext install <name\|path\|git-url>` | Copy a local directory, or clone a git URL, into `~/.francois/extensions/<id>/`. Validates the manifest before writing. Installs **disabled**. |
| `francois ext install … --force` | Overwrite an existing install. This is also how you update one. |
| `francois ext list` | List every installed extension: id, label, path, and `enabled` / `disabled` / `invalid manifest`. |
| `francois ext remove <id>` | Delete an installed extension and its consent record. Asks for confirmation. |
| `francois ext remove <id> --yes` | Skip the confirmation. |
| `francois ext --help` | Usage. |

The install source can be four things, resolved most-explicit-first:

| You type | Francois uses |
| --- | --- |
| `./my-plugin` | that directory, copied |
| `https://…` or `git@host:path` | that repository, cloned shallow |
| `thing` | `github.com/plica-app/francois-plugin-thing` |
| `someone/thing` | `github.com/someone/francois-plugin-thing` |

An **existing local directory always wins** over the bare-name form, so a bare name never silently
reaches the network when a local answer exists. The bare-name form is a naming convention resolved
by string substitution — there is no registry index, nothing to search, and no version resolution.

The extension's **id is the directory name** it lands under (with any `francois-plugin-` prefix
stripped), never a field the manifest declares. It must match `^[a-z][a-z0-9-]{0,31}$`.

::: warning Updating flips it back off
Consent is bound to the manifest's sha256. Reinstalling with `--force` — or editing the manifest by
hand — reverts the extension to **disabled**, and you re-enable it in the app after reviewing the
new commands.
:::

## Why `francois uninstall` and not `npm uninstall -g francois`

Current npm (v7+) doesn't run a package's `preuninstall` hook on a plain
`npm uninstall -g francois` — so that alone leaves the installed app behind (in
`~/Applications` on macOS, or the Start Menu / `.desktop` entry elsewhere). `francois uninstall`
runs the desktop de-registration itself before removing the package, so nothing is left behind.

## Environment variables

| Variable | Effect |
| --- | --- |
| `FRANCOIS_SKIP_DOWNLOAD=1` | Skips the postinstall's binary download — useful for CI or a scripted install where the binary is provided another way. |
| `FRANCOIS_DOWNLOAD_BASE` | Overrides the release host the postinstall downloads from — for mirrors or air-gapped setups. |
| `FRANCOIS_SOCKET` | Address of the running app to talk to, instead of the default. |

## What actually gets installed

[Getting started](/guide/getting-started) describes what the installation registers with your desktop on
each system.
