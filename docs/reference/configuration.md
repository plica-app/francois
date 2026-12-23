# Configuration

Most of what Francois configures belongs to Claude Code, and stays in Claude Code's own files. Francois
adds a few files of its own for what Claude Code has no notion of: projects, accounts, profiles, Jira.
This page says what each setting does and where it is stored.

## Where Francois keeps its data

The application data directory is:

| System | Directory |
| --- | --- |
| Windows | `%APPDATA%\com.francois.desktop` |
| macOS | `~/Library/Application Support/com.francois.desktop` |
| Linux | `$XDG_DATA_HOME/com.francois.desktop`, or `~/.local/share/com.francois.desktop` |

| In it | Holds |
| --- | --- |
| `sessions.json` | The sessions and their settings, orchestrators and their fleets included. |
| `transcripts/` | One conversation file per session, and the details of its steps. |
| `threads/` | The conversations of API-key sessions, as sent to the provider. |
| `projects.json` | Projects, their defaults, and groups. |
| `profiles.json` | Session profiles. |
| `accounts.json`, `accounts/<id>/` | The accounts, and one directory per added account with its credentials. |
| `extensions.json` | Which Francois extensions are enabled. |
| `jira.json`, `jira-work.json` | Jira settings; the criteria you ticked and the sessions on each ticket. |
| `orchestrators/<id>/` | The scratch directory an orchestrator runs in. |
| `*.log` | Diagnostics — see [Troubleshooting](/reference/troubleshooting#where-the-logs-are). |

A second directory, `~/.francois/`, holds what you install or approve by hand:

| In it | Holds |
| --- | --- |
| `extensions/<id>/` | [Francois extensions](/guide/extensions). |
| `vsx/` | Editor extensions installed from Open VSX. |
| `lsp-trust.json` | The directories where [language servers](/guide/code-editor#language-servers) may run. |

## Accounts

A session runs under one account. Each added login has its own directory under `accounts/<id>/`, and
Francois points the CLI at it with that CLI's own variable:

| CLI | Variable |
| --- | --- |
| `claude` | `CLAUDE_CONFIG_DIR` |
| `codex` | `CODEX_HOME` |
| `grok` | `GROK_HOME` |
| `gemini` | `GEMINI_CLI_HOME` |

The built-in Claude account sets nothing and uses `~/.claude`. An API key is stored in a file named
`endpoint-key` in its account's directory. What is shared between accounts is described in
[Accounts & usage](/guide/accounts#what-accounts-share).

## Permission modes

A session runs in one of five modes, chosen when you create it and changeable later:

| In the app | Claude Code's name | What it does |
| --- | --- | --- |
| Default | `default` | Asks before a risky tool runs, unless a rule covers it. |
| Plan | `plan` | Read-only; proposes a plan. |
| Accept edits | `acceptEdits` | File edits run; shell commands ask. |
| Auto | `auto` | Claude Code judges each action instead of asking you. |
| Bypass | `bypassPermissions` | Nothing asks. |

These are Claude Code's modes. The other agents map them to their own controls, and treat **Auto** as
**Accept edits**.

**Allow git** is a separate switch. Turned on, commands that start with `git`, `gh` or `glab` run
without asking in a session that would otherwise ask. Only the first word counts, so
`cd x && git push` still asks, and so does a command that a hook wants confirmed.

With **Auto** and allow git off, Francois adds rules that keep asking before `git push` and before the
`gh` and `glab` commands that publish something, such as creating or merging a pull request. *Always
allow* does not silence those; the allow git switch does. This is best effort: a script that pushes, or
`gh api`, is left to Claude Code's judgement. Where these rules cannot be passed on — in WSL, or with a
profile that sets its own `--settings` — the session runs in **Accept edits** instead.

## Permission rules

When a tool call isn't covered by a rule, Francois shows it as a step to approve. **Allow once** and
**Deny** decide that call only. **Always allow** and **Always deny** also write a rule, such as
`Bash(git commit:*)`, into Claude Code's own `settings.json`. From then on Claude Code applies it itself,
and matching calls no longer reach you.

### Where a rule is written

| Scope | File |
| --- | --- |
| **This project** (default) | `<session directory>/.claude/settings.local.json` |
| **All projects** | `~/.claude/settings.json` — in the distribution's home for a WSL session |

You choose the scope beside the buttons, before clicking an *Always* one.

Only `permissions.allow` and `permissions.deny` are changed. Everything else in the file is kept, and a
file that cannot be parsed is never overwritten. `permissions.ask` rules are shown, and can be moved,
switched off or deleted, but an approval never writes one.

Claude Code cannot switch a rule off without deleting it. When you do that in Francois, the rule moves to
`francois-permissions.json`, next to the settings file, and moves back when you switch it on again.

### Managing rules

**Manage permissions**, in the command palette, lists the rules of both scopes, those that deny first.
Each can be switched off, moved to the other scope or deleted. The list is read from disk every time you
open it. Other keys, such as `permissions.defaultMode` or `additionalDirectories`, are left alone.

## Session profiles

A **profile** is a named way of working you can pick when you start a session. It has a name (up to 60
characters) and:

| Field | Effect |
| --- | --- |
| System prompt | Up to 16,384 characters. **Replaces** Claude Code's own prompt for the session. |
| Extra args | Added to the `claude` command line. Up to 4,096 characters. |

Some arguments are refused when you save, with the reason. They are the ones Francois depends on
(`--output-format`, `--input-format`, `-p`, `--print`, `--include-partial-messages`, `--resume`, `-c`,
`--continue`, `--permission-prompt-tool`) and the ones a session already has a control for (`--model`,
`--permission-mode`, `--dangerously-skip-permissions`, `--system-prompt`, `--append-system-prompt`,
`--advisor`).

A session keeps a **copy** of its profile. Editing or deleting the profile later does not change it.

## Projects

A project is a directory you registered, with defaults for new sessions and standards for the code. Edit
one in **Settings**, or with *Manage projects* in the command palette. Two projects cannot share a
directory. If the directory disappears, the project cannot start sessions until you fix its path.

### Session defaults

Each is optional. Left on *inherit*, it changes nothing.

| Default | Preselects |
| --- | --- |
| Account | The [account](/guide/accounts). If it was removed, the default one is used. |
| Profile | The session profile. |
| Model, effort | The model, and an effort level it supports. |
| Permission mode | One of the five modes above. |
| Runtime | Native or WSL, on Windows. |
| Allow git | The switch described above. |

They fill in the **New task** form, where you can still change them. A session keeps the values it
started with: changing a project's defaults affects only the sessions you create next.

### Standards written to CLAUDE.md

A project can also carry free-form **notes** and an ordered list of **rules** — short, single-line
statements like "No source file over 1000 lines" or "Tests before implementation." Francois writes them
into the project's own `<root>/CLAUDE.md`, inside a block it manages:

```
<!-- francois:standards:start -->
## Coding standards
...
<!-- francois:standards:end -->
```

Claude Code reads `CLAUDE.md` again on every turn, so unlike the session defaults, a change here also
reaches the sessions already running, from their next turn.

Everything outside the block is kept exactly as it is. Don't edit inside it by hand: anything there other
than the heading, the notes and the rules is lost the next time you save from the app.

A rule holds up to 500 characters, a project up to 200 rules, and notes up to 8,000 characters. Clearing
all of them removes the block. If the markers in the file are damaged, Francois refuses to write rather
than guess how to repair it.

### Groups

A group is a name over several projects, for example the checkouts of one product. It holds nothing
else: no defaults, no standards. Removing a group keeps its projects.

### What a project does not configure

Removing a project never touches its directory, `CLAUDE.md` included, and its sessions keep running. MCP
servers and skills are not project settings either: they are read from the session's directory, as in
Claude Code.

## Jira

Set up in **Settings › App › Jira** and described in [Jira tickets](/guide/jira). Mappings, queries, name
templates, statuses and switches are in `jira.json`, in the application data directory.

The connections are in a `jira/` folder of the application *configuration* directory. On Windows and
macOS that is the same directory as the data; on Linux it is a separate one, normally
`~/.config/com.francois.desktop`. `connections.json` lists the accounts, without any secret, and each
token is alone in `<id>.token`, readable only by your user.

## Orchestrators

An [orchestrator](/guide/orchestrator) has no configuration file. Its scope, limits and defaults are
chosen when you create it and saved with its session. Of these, only the three limits can change
afterwards.

## Environment variables in sessions

Every turn an agent runs receives `FRANCOIS_SOCKET`, `FRANCOIS_SESSION_ID` and `FRANCOIS_SESSION_TOKEN`,
which let the [`francois` CLI](/reference/cli#how-it-connects) know which session is calling. Names
starting with `FRANCOIS_` are reserved.

If a `hameau` command is on your `PATH`, sessions also tell Hameau what they are. Francois never runs it.
Without it, none of these is set:

| Variable | Value |
| --- | --- |
| `HAMEAU_CONTROL` | `observed` |
| `HAMEAU_HOST` | `francois` |
| `HAMEAU_ROLE` | `orchestrator`, for an orchestrator |
| `HAMEAU_TEAM` | `fr-<orchestrator id>`, for an orchestrator and the sessions it spawned |
| `HAMEAU_MISSION` | The Jira key of the session's ticket, otherwise its name |

The variables that affect installation are listed with [the CLI](/reference/cli#environment-variables).
