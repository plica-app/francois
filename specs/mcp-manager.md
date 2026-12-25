---
id: mcp-manager
feature_id: mcp-manager
title: MCP manager — servers per project and account, sign-in, add, edit, turn off
status: draft
branch: feat/FRAN-118-mcp-base
created: 2026-12-20
depends_on: [mcp-panel, session-engine, multi-account, projects, durable-sessions, claude-project-health, wsl-filesystem, conversation-view, command-palette, webview-hardening, app-shell]
reviewed_base:
reviewed_digest:
design_files:
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=498-62549 — M2 · MCP manager, 80–84 (section)"
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=498-62550 (light L80 499-64279) — 80 · Settings / MCP servers"
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=499-62691 (light L81 499-64502) — 81 · Server page"
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=499-63039 (light L82 499-64601) — 82 · Sign in"
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=499-63295 (light L83 499-64846) — 83 · Add a server"
  - "https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=499-63861 (light L84 499-65110) — 84 · Session"
---

# MCP manager

> **Status: draft (2026-12-20)**, from Jira FRAN-121 (MC-3), epic FRAN-118. It amends `mcp-panel`
> (§10); where the two disagree, **this one wins**. Every FR names the ticket that builds it, and §11
> gives the files of each ticket.
>
> Facts marked **[V]** were observed on Claude Code 2.1.353, macOS, with disposable config folders, a
> simulated keychain and a fake OAuth server: the MC-1 report (comment on FRAN-119) and the MC-3 tests
> (§12). Facts marked **[H]** are hypotheses nobody has checked; §13 lists them all.

## 1. Summary

Today a server that asks for a sign-in sends the user to a terminal, the MCP page is empty without a
session, plugin servers show up only after a first turn, and adding a server can write a secret into
`.mcp.json`. This feature manages MCP servers inside Francois, for **a project and a Claude account, with
no session open**: see every server Claude Code sees, sign in and out, turn one off, add, edit, remove.
Claude Code does the OAuth exchange and keeps the token; Francois opens the link and shows the state.

## 2. Goals & non-goals

- **Goals**
  - One list per project and account, plugins and claude.ai connectors included, with no model call.
  - Sign in from the app, with a manual way that always works when the browser cannot come back.
  - Add, edit, turn off and remove in the local, project and user scopes, with no secret in `.mcp.json`.
  - Looking at the list never starts a server the user refused or has not approved.
  - No token, sign-in link, pasted address, code or `state` in a log, an event or the interface.
- **Non-goals**
  - Francois as an OAuth client, or reading Claude Code's keychain entries.
  - Adding claude.ai connectors, or signing in to them: a link to claude.ai does that.
  - Editing a plugin's servers; managing managed-policy servers.
  - Per-tool permissions (they stay in `permission-guardrails`).
  - Changing which servers a session's turn starts (§14, question 1).

## 3. User stories / flows

1. **Sign in.** Settings › MCP servers. `linear` says *Needs sign-in*. **Sign in** opens the browser and
   window 82. You approve; the window closes by itself and the row says *Connected · signed in*. The next
   message of every session has its tools.
2. **Browser on another machine, or a page that fails.** In window 82 you paste the address of the last
   page and press **Finish**.
3. **Close and wait.** You close window 82. The row keeps *Waiting for your browser…* with **Cancel**.
   Meanwhile you sign in to `figma` too; each keeps its own state.
4. **Add.** *Add server* › Address, paste `https://mcp.linear.app/mcp`. The form says the server asks you to
   sign in; **Add and sign in** adds it and opens window 82. If you give up, the server stays, *Needs sign-in*.
5. **Client ID.** `acme-crm` says *Needs a client ID*. **Set up** opens 82c: you paste the ID of an app you
   created there, then **Save and sign in**.
6. **Turn off.** You flip `github`: *Off in this project*, worktrees included, from each session's next message.
7. **In a session.** Claude starts without `linear`. A card says so; the turn goes on. **Sign in** there
   opens the same window 82.

Keyboard: the table is one tab stop per control, in reading order; `⏎`/`Space` activate, `Esc` closes the
top window only and **never cancels a sign-in**. Windows trap the focus and give it back to the control that
opened them (`src/ui/focus-trap.ts`). In window 82 `⏎` in the address field is **Finish**.

## 4. Functional requirements

### 4.1 The control client — MC-4 (FRAN-122)

- **FR-1 Context.** A target (§5) resolves in the core to a **context**: folder, account, native or WSL, and
  distro. A `project` target uses the project's root and `defaults.runtime` (native when absent); a `session`
  target uses the session's own cwd, account and runtime. Two targets that resolve alike share a context.
- **FR-2 One list process per context.** The client runs
  `claude -p --input-format stream-json --output-format stream-json --verbose --settings <FR-5>` in the
  folder, through the same spawn path as a turn: login-shell PATH, `claude_invocation`, `account_env`
  (`CLAUDE_CONFIG_DIR`, `WSLENV`). It writes `control_request` lines and **never a user message**, so no model
  is called. It is opened by the first `mcp_watch` of the context and closed by the last `mcp_unwatch`.
  Commands on a context nobody watches open one, use it and close it.
- **FR-3 One process per sign-in.** A sign-in runs in a process of its own. No request cancels a sign-in:
  after `mcp_reconnect`, `mcp_toggle` and `mcp_clear_auth` the return port still listens **[V]**, so ending
  the process is the only clean cancel, and it must not end another sign-in or the list. This refines
  FRAN-122's "one process per folder and account".
- **FR-4 Closing.** Closing means: close stdin, wait up to 2 s for the exit, then kill the whole process
  tree. `mcp_toggle` answers before it writes, so a direct kill loses the choice **[V]**. Quitting Francois
  closes every control process the same way, in parallel. No process outlives the page, its sign-in or the app.
- **FR-5 Nothing unapproved starts.** In `-p` mode Claude Code starts every `.mcp.json` server without a
  decision **[V]**. So, right before **each** spawn, the core reads the decisions
  (`mcp_approval::classify`) and every `.mcp.json` the CLI will read: the folder's **and each parent's, up to the
  root of the disk**, even above the repository **[V]**. It accepts a leading BOM, as the CLI does **[V]**. It then
  passes on the command line:

  ```json
  {"disabledMcpjsonServers": ["<every name that is undecided or refused>"], "disableAllHooks": true}
  ```

  Tested **[V]**: the named servers never start, even when a file says `enabledMcpjsonServers` or
  `enableAllProjectMcpServers`; the list adds to the one on disk; approved servers start; a user server of
  the same name still starts; nothing is written to disk; project and plugin hooks do not run. A name is
  approved if its own decision or `enableAllProjectMcpServers` says so, and a refusal always wins. **In doubt,
  nothing starts**: if one of these files exists and Francois cannot parse it, no process is opened, with the
  notice `projectFileUnreadable`. Today's `read_mcp_json` reads the folder's file only, so MC-4 cannot reuse it as is.
  A sign-in process (FR-3) also lists every **other** `.mcp.json` server, to start less.
- **FR-6 Untrusted folder.** In a folder that is not trusted, `claude -p` starts the project's servers **and
  runs its hooks** **[V]**. So when `mcp_approval::trust_accepted` is false, **no control process is opened**:
  the list comes from the files (FR-9) with the notice `folderNotTrusted`, and the page shows *This folder is
  not trusted yet, so Francois only reads its files.* with **Trust this folder**. That click writes the same
  key as `session_trust_folder` (`mcp_trust_folder`), then the list goes live.
- **FR-7 Version.** Minimum **2.1.63** for everything **[V]**. Before the first process of a context the
  core reads `claude --version` in the context's runtime, cached for the app's life and dropped by
  `mcp_refresh`. Below the minimum nothing is spawned: notice `cliTooOld`. An unreadable version is tried
  anyway. A refusal (`unsupported_request`, `Unsupported control request subtype`) gives `cliUnsupported`.
- **FR-8 Deadlines.** Up to 2.1.14 an unknown request gets no answer at all **[V]**, so every request has a
  deadline: `mcp_status` 10 s, `mcp_toggle` and `mcp_clear_auth` 10 s, `mcp_authenticate` and
  `mcp_oauth_callback_url` 30 s, `mcp_reconnect` 35 s. A missed deadline or a dead process gives the notice
  `noAnswer`; the process is closed and **not** restarted by itself. A missing field never fails the read:
  2.1.63 gives only `name`, `status`, `config` and `scope` **[V]**.
- **FR-9 Fallback.** With any notice of this section (`cliTooOld`, `cliUnsupported`, `cliMissing`, `noAnswer`,
  `folderNotTrusted`, `projectFileUnreadable`) the snapshot has `source: 'files'`: the local, project and user
  servers read from the files of **the account's** config, status `needsApproval`, `refused`, `off` (from
  `disabledMcpServers`) or else `notChecked`. Plugins and connectors are missing, and the page says so. Add, edit,
  remove and decide work (they touch files); sign-in, sign-out, on/off and reconnect do not. There is **no second
  sign-in path** through `claude mcp login --no-browser`: it would mean parsing a text meant for people, and the
  right answer to an old CLI is *Update Claude Code*.
- **FR-10 Reading until settled.** The CLI's `pending` is a check in progress. The core re-reads
  `mcp_status` every 500 ms while a server is `pending`, for at most 30 s, and publishes a snapshot each time
  something changed. After 30 s such a server reads `failed`, *Still starting after 30 s.*, with **Retry**.
  Then one read every 60 s while watched: the CLI emits no event **[V]**. `mcp_refresh` re-reads at once; if
  the process is gone or the approvals changed, it opens a new one.
- **FR-11 Reconnect.** `mcp_reconnect_server` sends `mcp_reconnect` to the list process. The existing
  session command `mcp_reconnect` does the same for a Claude session instead of repainting `connecting`.
  `mcp_server_needs_auth` is not an error: it is the state `needsSignIn` **[V]**.

### 4.2 The snapshot — MC-4 (FRAN-122)

- **FR-12 Content.** Every server of `mcp_status`, plus the `.mcp.json` servers held back by FR-5, which the
  CLI does not list **[V]**. `id` is the CLI's full name. For `plugin:<plugin>:<server>` the UI shows
  `<server>` and the plugin's name. Scopes: `user`, `project`, `local` as they are; `source: plugin` →
  `plugin`; `claudeai` → `claudeai`; anything else → `other`.
- **FR-13 Status.** First match wins:

  | Condition | `McpManagerStatus` |
  |---|---|
  | `.mcp.json`, effective, refused | `refused` |
  | `.mcp.json`, effective, undecided | `needsApproval` |
  | `pending` (within FR-10's 30 s) | `checking` |
  | `connected` | `connected` |
  | `disabled` | `off` |
  | `needs-auth` | `needsSignIn` |
  | `failed` with `CLIENT_REGISTRATION_UNAVAILABLE` | `needsClientId` (local, project, user), else `failed` |
  | `failed`, or any unknown status | `failed` |

  The CLI's `pending` is therefore never `McpStatus.pending`, which keeps meaning "to approve".
- **FR-14 Error text.** `NETWORK_UNREACHABLE` → *Could not reach `<host>`.*; a plugin or read-only server that
  needs a client ID → *Needs a client ID, which only its plugin can set.*; otherwise the CLI's own sentence,
  as plain text, masked (FR-17), one line, 300 characters at most. It is never parsed as markup or a link.
- **FR-15 Sign-in knowledge.** The CLI does not say whether a connected server uses a sign-in, nor whether a
  missing one expired. The core keeps `<app config dir>/mcp/sign-ins.json`:
  `{ version: 1, entries: [{ accountId, serverId, root, at }] }`, with `root` the main repository root, or null
  for a user or plugin server. **No token, no address.** An entry is added when a server goes from
  `needsSignIn` to `connected`, and deleted by a sign-out, a removal, or the account's removal. Then: stdio →
  `none`; connected with an entry → `signedIn`, without → `unknown`; `needsSignIn` with an entry →
  `expired`, without → `signedOut`. A missing or broken file only costs the words *signed in* and *expired*.
- **FR-16 Rights.** `actions` is the scope's right **and** the state's:

  | Scope | Sign in, sign out | On/off, reconnect | Edit, remove |
  |---|---|---|---|
  | Local, project, user | Yes | Yes | Yes |
  | Plugin | Yes | Yes | No: *Managed by the `<plugin>` plugin.* |
  | claude.ai connector | No: link *Manage on claude.ai* | No (§14, question 2) | No |
  | Other | No | No | No |

  | Action | Only when the status is |
  |---|---|
  | `signIn` | `needsSignIn`; `needsClientId` goes through 82c first. **Never `connected`**: starting one there erases the token even if it is abandoned **[V]** |
  | `signOut` | `connected`, http or sse, `auth` not `none`, and no `Authorization` header configured |
  | `reconnect` | `connected`, `failed`, `needsSignIn` |
  | `toggle` | any except `needsApproval`, `refused`, `checking`, `notChecked` |
  | `decide` | `needsApproval`, `refused`; scope `project` |
  | `edit`, `remove` | any |

  The core checks the same table again on every command and answers `notAllowed`.
- **FR-17 Filter.** `mcp_status` returns clear secrets: headers, expanded `${VAR}`, stdio arguments and
  `oauth.clientId` **[V]**. Its `config` is read inside the parser and dropped there: it is in no struct that
  derives `Serialize` or a printing `Debug`, and the raw line is never logged, kept or put in an error. The
  same holds for the process's stderr, which is discarded. `launch` comes from the **config file** when there
  is one, where `${VAR}` is not expanded, and otherwise from `config`. In both cases it is masked with `••••`:
  - address: user and password, every query value, the fragment, and any path segment of 24 characters or
    more that mixes letters and digits;
  - command: the value after, or joined by `=` to, a flag or variable whose name contains `key`, `token`,
    `secret`, `pass`, `auth` or `credential`; any address, by the rule above; and any argument of 24
    characters or more that mixes letters and digits and holds neither `/` nor `\`;
  - a stdio line known only from `config`: the program name, then `…`.

  Headers and variables are never listed outside the edit form, and there by name only.

### 4.3 Accounts and runtimes

- **FR-18 A sign-in belongs to an account (MC-7).** Each account has its config folder, so its own sign-ins,
  user servers, local servers and on/off choices; `.mcp.json` is shared. The page opens on the project's
  default account if it is a Claude account, else the default one. **Account: `<label>`** lists the Claude
  accounts. Changing it is a page choice: it edits nothing in the project. The list is then the other
  account's, never a mix; a late answer is dropped by `contextId` and `revision`.
- **FR-19 Claude sessions (MC-5, MC-6).** A turn is a new process, so it sees every change at the next
  message **[V]** (new process connected after a sign-in). After a change, the core tells each open Claude
  session **of the same account** that shows this server, through the existing `mcp.update`: for a user or
  plugin server in every folder, otherwise in the same main repository. Signed in or turned on → `approved`
  (*Starts next turn*); signed out → `needsAuth`; turned off → `disabled`. A turn in progress is left alone.
  The same contexts, if watched, get `mcp_reconnect` then a fresh read, because another process does not see
  the new sign-in by itself **[V]**.
- **FR-20 Codex (MC-11).** Until MC-11, a target with a non-Claude account gives an empty list and the notice
  `runtimeLimited`; the session's MCP tab keeps working as today. MC-11 fills the same snapshot from the Codex
  inventory: sign-in goes through window 82 where the native login can wait for its answer (a live turn
  thread today), and otherwise the row says *Start a message in a Codex session, then sign in.*, or uses
  `codex mcp login` if a test shows it respects `CODEX_HOME` **[H]**. Sign-out uses `codex mcp logout` under the
  same condition. Until then those actions are absent, not greyed. The `authorizationUrl` stays in the core.
- **FR-21 Grok and the others (MC-11).** They show what they can list and one sentence saying what is not
  available. An action that cannot work is absent.
- **FR-22 WSL.** The process, the files and the version are those of the distro. The browser is Windows'.
  Whether it reaches the return port inside WSL is unknown **[H]**, so nothing depends on it: the paste field
  of window 82 is **always** visible, on every platform, and in a WSL context its title reads *If the browser
  cannot come back, paste the address here.*

### 4.4 The table — MC-7 (FRAN-125), MC-8 (FRAN-126)

- **FR-23 Screen 80 · page.** Title *MCP servers*, *Servers the sessions in `<project>` start with, from this
  project, your own config and your plugins. Sign-ins are kept per Claude account.*, the account picker and
  **Add server**. It needs a project, not a session. The process starts when this page opens, not with
  Settings; the nav shows the count of the last snapshot, or none. The footnote says *Signing in, turning a
  server off or editing it applies from each session's next message. Nothing needs a restart.*
- **FR-24 Screen 80 · filters and summary.** *All*, *Needs you*, *Project*, *User*, then *Local*, *Plugin* and
  *claude.ai* when they are not empty. *Needs you* is `needsSignIn`, `needsClientId` and `needsApproval`,
  without the servers already waiting for a browser. The summary counts only what is present: *3 connected ·
  2 need sign-in · 1 failing · checked just now*; while settling it ends with *checking…*.
- **FR-25 Screen 80 · rows.** Switch, name over launch line, scope tag, transport, tool count or `–`, status,
  action, `···`. **Violet is only for a server waiting on the user.**

  | Status | Text | Action |
  |---|---|---|
  | `checking` | Checking… | — |
  | `connected` | Connected, or Connected · signed in | — |
  | `needsSignIn` | Needs sign-in, or Sign-in expired (violet) | **Sign in** |
  | sign-in in progress | Waiting for your browser… | **Cancel** |
  | `needsClientId` | Needs a client ID (violet) | **Set up** → 82c |
  | `needsApproval` | Needs approval (violet) | **Approve**; *Refuse* in `···` |
  | `refused` | Not approved (faint) | **Approve** |
  | `failed` | the error, on the danger tint | **Retry** |
  | `off` | Off in this project (faint) | — |
  | `notChecked` | Not checked (faint) | — |

  A click on *Waiting for your browser…* reopens window 82. A connector's action is *Manage on claude.ai*
  (`https://claude.ai/settings/connectors`, fixed in the code). Status changes are announced in one polite
  live region: *linear: connected*.
- **FR-26 Screen 80 · notices.** Above the table, one line and at most one action: `cliTooOld` → *Claude Code
  `<found>` is too old to manage MCP servers. Update to `<minimum>` or later.* with **Update**, which runs the
  `account_install_cli` command of Accounts (`npm i -g`; Accounts itself only offers it when the CLI is missing); `cliUnsupported` → *This Claude Code version does not let Francois manage MCP servers.*;
  `cliMissing` → *Claude Code is not installed.*; `noAnswer` → *Claude Code did not answer.* with **Try again**;
  `folderNotTrusted` → FR-6; `projectFileUnreadable` → *Francois cannot read `<file>`, so it starts no server.*
  Each adds *Showing your config files, without plugins.* Empty list: *No MCP
  servers yet.* and **Add server**.
- **FR-27 Screen 80a · row menu.** *Open details*, *Reconnect*, *Edit…*, *Sign out*, *Remove…* (danger), each
  only if its `actions` flag is true; *Refuse* with `decide`. A menu is never empty: *Open details* is always
  there. `↑`/`↓`, `⏎`, `Esc`.
- **FR-28 On/off.** The switch sends `mcp_toggle` with the full name. The choice is written by Claude Code in
  the account's `.claude.json`, `projects[<main repository root>].disabledMcpServers`: it holds for that
  account in the whole project, subfolders **[V]** and linked worktrees **[V]** included, and not for other
  projects. The switch moves at once and comes back with a message if the command fails. Turning on a server
  that needs a sign-in answers `mcp_server_needs_auth` although it did turn on **[V]**: it is a success, then a
  read. Switch label: *`<name>`, on in `<project>`*.

### 4.5 The server page — MC-8 (FRAN-126)

- **FR-29 Screen 81.** Breadcrumb, name, scope tag, status line, **Reconnect**, the switch, then three cards.
  *Sign-in*: status (*Signed in. Renews by itself.* · *Connected. Francois did not see a sign-in.* · *Not
  signed in.* · *The sign-in expired.*) with **Sign out** or **Sign in**; *Claude account: `<label>`. Other
  accounts sign in separately.*; *Stored by: Claude Code, on this machine. Francois never sees the token.* The
  card is absent for stdio. *Configuration*: URL or Command (masked) with **Edit**; *Defined in* (*.mcp.json,
  shared with everyone on the repo* · *your Claude config, for this project* · *your Claude config, for every
  project* · *the `<plugin>` plugin*); *Remove* with **Remove…**. Headers and variables are not shown.
- **FR-30 Screen 81 · tools.** Name, and a *read-only* tag when the server says so. `mcp_status` carries **no
  description** **[V]**, so the description column of the mock stays empty for Claude; `McpTool.description` is
  there for a runtime that has one. Four rows, then *N more*, which opens the full list; past 20 tools it
  gets a filter field and its own scroll. Not connected: *Tools appear once it is connected.*
- **FR-31 Screen 81 · approval.** A `needsApproval` server says *Declared by this repo. Francois does not start
  it here until you approve it. Your sessions start it unless you refuse it.*, which is what Claude Code does
  **[V]**, with **Approve** and **Refuse**. `mcp_decide_server` writes through `mcp_approval`, then opens a new
  list process (FR-5 is fixed at spawn).
- **FR-32 Sign out.** `mcp_clear_auth`, then a read: the row goes back to *Needs sign-in*. No confirmation, as
  signing in again undoes it. The provider may still list the access on its own side; the page promises nothing
  about that.
- **FR-33 Screen 81a · remove.** *Remove `<name>`?* with Cancel, focused, and **Remove**. Project: *It leaves
  .mcp.json, so everyone on `<project>` loses it once you commit. You are also signed out.* Local: *It leaves
  your Claude config for `<project>`.* User: *It leaves your Claude config, so every project loses it.* The
  sign-out sentence is there only for http and sse. The mechanism is FR-51.

### 4.6 Signing in: the core — MC-5 (FRAN-123)

- **FR-34 Start.** `mcp_sign_in` opens a process (FR-3) and waits for the server to leave `pending`. If it is
  **already `connected`** there (signed in elsewhere since), the sign-in ends at once as `connected` and
  `mcp_authenticate` is **not** sent. If it is `needs-auth`, `mcp_authenticate` is sent. A second call for the
  same server and context returns the sign-in in progress. Different servers, and the same server in two
  contexts, run side by side **[V]**.
- **FR-35 The link.** Opened only if it is `https`, or `http` to `localhost`, `127.0.0.0/8` or `[::1]`; no user
  or password in it, no other scheme. Otherwise the sign-in ends as `linkBlocked` and nothing is opened. The
  core opens it itself, with an API that takes the address as one value: not `cmd /c start`, which cuts it at
  `&`.
- **FR-36 Following.** Every second the core reads `mcp_status` in that process. `connected` → phase
  `connected`, then FR-19, and only **then** is the process closed: closing it between the browser's return
  and `connected` loses the sign-in **[V]**. The wait is 5 minutes, as in the CLI.
- **FR-37 Telling a refusal from a timeout.** Neither gives an event, and both leave `needs-auth`. Every 2 s the
  core also sends `mcp_oauth_callback_url` with the constant `http://localhost/callback`, which holds no code.
  This leaves a sign-in in progress untouched **[V]**. Its answer tells the two apart:

  | Answer | Meaning |
  |---|---|
  | *…missing authorization code…* | Still waiting |
  | *No active OAuth flow…* with `mcp_sign_in_failed`, less than 4 min 55 s after the start | `refused` (82a) |
  | *No active OAuth flow…* without that code, less than 4 min 55 s after the start | Wait 10 s for `connected`; then `stopped` |
  | *No active OAuth flow…* later than that, or 5 minutes elapsed | `timedOut` (82b) |

  The CLI gives the **same code** for a timeout as for a refusal **[V]**, so only the time elapsed tells them
  apart: it is checked first. A refusal in the last 5 seconds therefore reads as a timeout. What stays impossible:
  telling the **user's refusal** from the **server rejecting the code**, which give the same code **[V]**, hence
  the wording of 82a; and seeing a browser tab that was closed, which waits until the timeout. On 2.1.63 the code
  is missing **[V]**, so a refusal reads `stopped` there.
- **FR-38 Pasting.** `mcp_sign_in_finish` sends the address as it is, trimmed, then `mcp_reconnect`, because
  the server otherwise stays `needs-auth` **[V]**, then FR-36. *missing authorization code* → `noCode`; *belongs
  to a different sign-in attempt* → `otherSignIn`, and the wait goes on; *No active OAuth flow* → `signInEnded`.
  The messages shown are Francois' own, never the CLI's, which may quote the address.
- **FR-39 Cancel.** Ends the process. The server keeps the state it had, other sign-ins go on, and a sign-in
  that just reached `connected` stays connected: cancel then does nothing.
- **FR-40 Account changed.** The page's account picker cancels the sign-ins it started, with `accountChanged`.
  The core does the same by itself when the account is removed, signed out, or signed in as someone else.
- **FR-41 App closed.** FR-4. Nothing is resumed at the next start: the server reads *Needs sign-in*.

### 4.7 Signing in: the windows — MC-7 (FRAN-125), MC-9 for 82c (FRAN-127)

- **FR-42 Screen 82.** *Sign in to `<name>`*; *`<Name>` opened in your browser. Approve the access there and
  this window closes by itself.*; *Waiting for `<host>`* and the elapsed time; **Open again**, **Copy link**;
  *The browser shows an error, or is on another machine?*, the field, **Finish**, *Paste the full address of the
  last page.*; **Cancel sign-in**. **Copy link** asks the **core** to write the clipboard and says *Copied*. The
  field is cleared as soon as it is sent, and kept in the component's state only: in no store, no draft, no
  history. Its errors go under it: `noCode` → *This address has no sign-in code. Copy the whole address.*;
  `otherSignIn` → *This address is from another attempt.* `✕`, `Esc` and a click outside **close without
  cancelling**. On success the window closes by itself and the row announces it. Phases `starting` and
  `finishing` read *Asking for the link…* and *Finishing…*.
- **FR-43 Final states.** Each replaces window 82, or opens from the row if it was closed: then the row reads
  *Needs sign-in* with the title below as its tooltip, and nothing pops up by itself.

  | Screen | Reason | Title and text | Buttons |
  |---|---|---|---|
  | 82a | `refused` | *`<Name>` refused the sign-in* · *The access was declined, or the server rejected the answer. Nothing changed.* | Close · **Try again** |
  | 82b | `timedOut` | *No answer from the browser* · *The sign-in to `<name>` stopped after 5 minutes.* | Close · **Try again** |
  | 82c | `clientIdRequired` | FR-44 | Cancel · **Save and sign in** |
  | 82d | `accountChanged` | *Sign-in to `<name>` stopped* · *The Claude account changed while the browser was open. Start again for the account you want.* | Close · **Sign in**, for the account now shown |
  | 82a layout | `stopped` | *The sign-in to `<name>` stopped* · *Claude Code did not say why.* | Close · **Try again** |
  | 82a layout | `linkBlocked` | *Francois did not open this link* · *`<name>` gave an address that is neither https nor on this machine.* | Close |

- **FR-44 Screen 82c.** *`<name>` needs a client ID*; *This server does not register apps by itself. Create an
  OAuth app there, then paste its details.*; Client ID (required), Client secret (optional, hidden as it is
  typed), Callback port (`8080`, 1024–65535) with *Redirect address to give the app:
  `http://localhost:<port>/callback`*. It opens from `needsClientId`, and when a sign-in ends with
  `mcp_client_registration_unavailable`, which also happens to a `needs-auth` server whose registration is
  refused **[V]**. **Save and sign in** runs `mcp_update_server` (FR-49), then `mcp_sign_in`. A plugin server
  never gets this window (FR-14).

### 4.8 Add, edit, remove — MC-6 (FRAN-124) core, MC-9 (FRAN-127) UI

- **FR-45 How entries are written.** Francois writes the file itself: read, touch the one entry, write atomically
  (`write_json_atomic`), one lock per file, with nothing written when nothing changed. Local: `.claude.json` →
  `projects[<main repository root>].mcpServers`, with the key of `project_health::trust_key`. User: the account's
  `.claude.json` → `mcpServers`. The account's file is the one `mcp_approval::claude_json_path` gives:
  `~/.claude.json` for the built-in account (the WSL home under WSL), `<config dir>/.claude.json` for the others.
  Project: the `.mcp.json` that declares the server, or `<folder>/.mcp.json` for a new one. `claude mcp add-json`
  was compared and rejected: it drops the keys it does not know, refuses a name that exists, and reads stdin only
  in recent versions, so older ones need the secret in the process arguments **[V]**. A file that does not parse
  is never written: `unreadableFile`.
- **FR-46 Secrets.** In the local and user scopes a typed value goes into the account's `.claude.json`, where
  Claude Code itself keeps it. In the **project** scope a `secret` value is refused (`secretInProject`) whatever
  the form did, and so is a `plain` one for the headers `Authorization`, `Proxy-Authorization` and `Cookie`. The
  form offers *Use a variable* (writes `${NAME}`; *Each person sets NAME on their machine.*) or *Only me, in
  `<project>`*. No value is ever written to `.mcp.json` without the user saying it is not a secret.
- **FR-47 Checks.** Name: 1 to 64 letters, digits, `-` or `_`; taken if the snapshot shows it in any scope,
  ignoring case. Address: `http` or `https`, with a host, without user or password. Command: not empty, quotes
  closed. Nothing is written when a check fails, and the form keeps what was typed.
- **FR-48 Command line.** Split into `command` and `args` by its own parser: spaces separate, `'` and `"`
  group, and a backslash is an ordinary character except in `\"` inside double quotes, so `C:\tools\srv.exe`
  survives. `profiles::parse_extra_args` removes backslashes and must not be used here. Writing the line back
  and parsing it again gives the same arguments.
- **FR-49 Client secret.** Only Claude Code can store it (in its keychain entry). Core: keep the entry in
  memory, `claude mcp remove -s <scope> <name>`, `claude mcp add-json -s <scope> --client-secret <name> -` with
  the JSON on stdin and the secret in `MCP_CLIENT_SECRET` (and `WSLENV` under WSL), then write back the keys the
  CLI dropped, which does not undo the sign-in **[V]**. If any step fails the original entry is written back.
  If the CLI does not read stdin (2.1.63 **[V]**), the JSON goes in the arguments only when it holds no header
  value; otherwise *Update Claude Code to save a client secret.* Without a client secret, `oauth.clientId` and
  `oauth.callbackPort` are written as any other key. In the project scope the client ID goes into `.mcp.json`
  and the secret stays with this account: the form says both.
- **FR-50 Edit.** `mcp_edit_form` gives names, never values: a stored value shows *Saved. Leave empty to keep
  it.*, a client ID too. A field left alone is not sent; a masked address or command must be typed again in
  full, and one still holding `••••` is refused. Unknown keys stay. Name, scope and transport are read-only:
  *To change these, remove it and add it again.* Changing the address or the headers makes Claude Code forget the
  sign-in **[V]**: the form says *You will have to sign in again.*, the core sends `mcp_clear_auth` **before**
  writing, and answers `signInLost`. Changing the callback port does not **[V]**.
- **FR-51 Remove.** `mcp_clear_auth` when the server is signed in, then `claude mcp remove -s <scope> <name>` in
  the folder of the `.mcp.json` concerned, or the context's: it also erases the token and the client secret, and
  leaves the other entries as they are **[V]**. Then the name leaves `disabledMcpServers`, `enabledMcpjsonServers`
  and `disabledMcpjsonServers`, so that the same name added later starts afresh. If another scope had the same
  name, it appears in its place.
- **FR-52 Screen 83 · form.** *Add an MCP server*, three tabs: *Catalog* (today's `mcp_registry` list, which
  prefills the Command or Address form), *Address*, *Command*. Name is suggested from the address
  (`mcp.linear.app` → `linear`) until it is typed. *Who gets it*: **Only me, in `<project>`** (*Kept in your
  Claude config*, local, the default), **Everyone on `<project>`** (*Written to .mcp.json, each person signs in
  for themselves*, project), **Only me, in every project** (*Kept in your Claude config*, user). *Headers, client
  ID and callback port*, or *Environment variables*, is folded. Values are hidden as they are typed, with a
  *Not a secret* box. Errors go under their field.
- **FR-53 Screen 83 · sign-in ahead.** When the address field is left, the core sends **one** request to it:
  an MCP `initialize` without any header the user typed, no redirect followed, 5 s, 64 KiB, only `https` or
  `http` to this machine. A 401 → *This server asks you to sign in. Your browser opens next.* and **Add and sign
  in**. Otherwise **Add server**. If the server asks for a sign-in after all, its row says so; the browser is
  **never** opened unannounced. In a WSL context a local address answers `unknown`.
- **FR-54 Add, then sign in.** The entry is written, the list process is reopened, then `mcp_sign_in` runs and
  window 82 takes the form's place. A server added to the project scope by this form is recorded as approved,
  for this user. Giving up leaves the server, *Needs sign-in*.
- **FR-55 Same form for editing**, titled *Edit `<name>`*, with **Save**, and **Save and sign in** when
  `signInLost` is certain. `⌘K › Attach MCP server` and the `+` of the session's MCP tab open screen 83 for
  the session's project and account; a session without a project uses its own target. For a non-Claude session
  they keep today's overlay until MC-11.
- **FR-56 The old commands.** For a Claude session, `mcp_attach` and `mcp_detach` go through this code. Until
  MC-9 replaces the overlay, `mcp_attach` with `secretParams` writes to the **local** scope, never to
  `.mcp.json`. `mcp_detach` accepts the local, project and user scopes.

### 4.9 Security — all tickets

- **FR-57 What never leaves the core.** Tokens, `authUrl`, `state`, the code, the return port, header and
  variable values, client IDs and secrets. `Copy link` and `Open again` name a sign-in by id. The clipboard is
  written from Rust (`tauri-plugin-clipboard-manager`, **without** giving the webview its permission). After a
  copy the link is in the system clipboard, by the user's choice.
- **FR-58 What enters, once.** The pasted address and typed secrets cross frontend → core in one command. They
  are in no response, event, error, store, draft or persisted file of Francois.
- **FR-59 Logs.** None of the values above, masked or not, in `diagnostics`, `eprintln!`, a panic message or an
  error's `detail`. Types that hold one have a hand-written `Debug` that prints `<redacted>`. Control lines are
  logged by subtype, outcome and duration only. The opener and the spawn helper must not log their arguments.
  Known limit: while the browser opens, the link is in the arguments of the system's opener, as with any
  desktop app; PKCE makes the link useless without the process that asked for it.
- **FR-60 Remote text.** Names, errors and tool names come from a third party: rendered as text, never as
  markup, links or instructions.

### 4.10 In a session — MC-10 (FRAN-128)

- **FR-61 Screen 84 · card.** When a server of the session goes to `needsAuth`, a card sits in the transcript
  under the current turn: *`linear` needs you to sign in* · *Claude is working without its tools.*, with **Sign
  in** and **Turn off in `<project>`**. The mock says *Turn off here*, but the choice holds for the whole
  project (FR-28) and the button must not suggest the session. The turn is never paused, and the session does
  not move to *Needs you*, send a notification or play a sound for this.
- **FR-62 Several servers.** One card: *linear and figma need you to sign in* · **Review**, which opens the MCP
  tab. It grows and shrinks with the servers concerned.
- **FR-63 After.** Signing in opens window 82; the card follows: *Waiting for your browser…*, then *`linear` is
  connected. Its tools arrive with your next message.*, which folds after 5 s. *Turn off* folds it too.
- **FR-64 Closing.** `✕` hides it for the servers it names, until one of them **leaves** `needsAuth` and comes
  back. A new turn that finds the same state shows nothing.
- **FR-65 Not a transcript block.** The card is derived from the session's live MCP state and kept in memory.
  It is never persisted, so reopening the app shows none until a turn reports `needsAuth` again. A context that
  reconnects the server elsewhere (FR-19) removes it.
- **FR-66 Same action in the MCP tab and the Context tab**: **Sign in** on a `needsAuth` Claude server, window
  82, `session` target. Codex keeps its *Connect · sign in* until MC-11.

## 5. API contract

`contract/mcp-manager.ts` is canonical. Physical binding: `francois:mcp:<verb>` → command `mcp_<verb>` with one
`input` argument, and `francois:mcp:event` → `francois://mcp/event`. Every command returns `Result<T>`, and may
answer `PROJECT_NOT_FOUND`, `SESSION_NOT_FOUND`, `ACCOUNT_NOT_FOUND` or `INTERNAL`. No new `ErrorCode`: the
reason is in `detail` (`McpInputErrorDetail` with `INVALID_INPUT`, `McpErrorDetail` with `MCP_ERROR`).

| Command | Input → data | `MCP_ERROR` reasons, `INVALID_INPUT` | Ticket |
|---|---|---|---|
| `mcp_watch` | `McpWatchInput` → `McpWatch` | none: trouble is a notice in the snapshot | MC-4 |
| `mcp_unwatch` | `McpUnwatchInput` → `null` | none: an unknown id is a success | MC-4 |
| `mcp_refresh` | `McpTargetInput` → `McpSnapshot` | none, same as `mcp_watch` | MC-4 |
| `mcp_server_page` | `McpServerInput` → `McpServerPage` | `serverNotFound` | MC-4 |
| `mcp_reconnect_server` | `McpServerInput` → `McpSnapshot` | `unavailable`, `notAllowed`, `serverNotFound`, `cliFailed` | MC-4 |
| `mcp_decide_server` | `McpDecideServerInput` → `McpSnapshot` | `notAllowed`, `unreadableFile`, `writeFailed` | MC-4 |
| `mcp_trust_folder` | `McpTargetInput` → `McpSnapshot` | `unreadableFile`, `writeFailed` | MC-4 |
| `mcp_sign_in` | `McpServerInput` → `McpSignIn` | `unavailable`, `notAllowed`, `serverNotFound`, `alreadyConnected`, `cliFailed` | MC-5 |
| `mcp_sign_in_open`, `mcp_sign_in_copy_link` | `McpSignInRef` → `null` | `signInEnded`, `cliFailed` | MC-5 |
| `mcp_sign_in_finish` | `McpSignInFinishInput` → `McpSignIn` | `signInEnded`; `callbackUrl`: `required`, `noCode`, `otherSignIn` | MC-5 |
| `mcp_sign_in_cancel` | `McpSignInCancelInput` → `null` | none: an ended sign-in is a success | MC-5 |
| `mcp_sign_out` | `McpServerInput` → `McpSnapshot` | `unavailable`, `notAllowed`, `serverNotFound`, `cliFailed` | MC-5 |
| `mcp_set_enabled` | `McpSetEnabledInput` → `McpSnapshot` | `unavailable`, `notAllowed`, `serverNotFound`, `cliFailed` | MC-6 |
| `mcp_probe_address` | `McpProbeAddressInput` → `McpProbeAddressResult` | `url`: `required`, `invalid` | MC-6 |
| `mcp_add_server` | `McpAddServerInput` → `McpAddServerResult` | `unreadableFile`, `writeFailed`, `cliFailed`; every field | MC-6 |
| `mcp_edit_form` | `McpServerInput` → `McpEditForm` | `notAllowed`, `serverNotFound`, `unreadableFile` | MC-6 |
| `mcp_update_server` | `McpUpdateServerInput` → `McpUpdateServerResult` | as `mcp_add_server`, plus `notAllowed`, `serverNotFound` | MC-6 |
| `mcp_remove_server` | `McpServerInput` → `McpSnapshot` | `notAllowed`, `serverNotFound`, `unreadableFile`, `cliFailed` | MC-6 |

**Events.** `snapshot` on every change of a watched context; `signIn` on every phase change, its end included.
Both name their `contextId`. A subscriber subscribes, then calls `mcp_watch`, and keeps the highest `revision`.

**Sensitive values.**

| Value | Path | Never |
|---|---|---|
| Token | none: Claude Code only | in Francois at all |
| Sign-in link | CLI → core memory → browser or clipboard | in the webview, an event, a log, a file |
| Pasted address | field → `mcp_sign_in_finish` → CLI stdin | back to the frontend |
| Header, variable | field → `secret` → the account's `.claude.json` | in `.mcp.json`, or back |
| Client secret | field → `clientSecret` → `MCP_CLIENT_SECRET` → Claude Code | in a config file or the arguments, or back |

**Rust mirror.** Hand-written serde structs in `src-tauri/src/mcp/mod.rs`, `camelCase`, tagged unions on `kind`,
`type`, `transport` or `reason`, with a round-trip test per type (CONVENTIONS §contract). `McpScope` and
`McpStatus` in `common.ts` do not change: the added scopes live in `McpManagerScope`.

## 6. Data & state

- **Core, memory:** contexts (process, watchers, last snapshot, revision), sign-ins (process, link, deadline).
- **Core, disk:** `<app config dir>/mcp/sign-ins.json` (FR-15). Everything else is Claude Code's own files.
- **Frontend:** `src/lib/mcpManagerStore.ts` (zustand): snapshots and sign-ins by `contextId`. Page filter,
  account, open window and card dismissal are local state. Nothing is persisted. Typed secrets and the pasted
  address are in component state only.

## 7. Edge cases & errors

- **The account is removed while its page is open** → the page goes to the default account; its sign-ins end
  as `accountChanged`.
- **`.mcp.json` changes on disk while watched** → seen at the next open or `mcp_refresh`: the CLI reads it once.
- **A server comes from a parent folder's `.mcp.json`** → scope `project`; *Defined in* shows that file. Removing
  it edits that file, after 81a has named it.
- **Two windows or sessions show one context** → one process, one snapshot, both updated.
- **Two sign-ins with the same fixed callback port** → the second ends as `stopped` **[H]**; its retry works.
- **The clock jumps or the machine sleeps** → the deadline uses a monotonic clock; after a sleep the next
  answer decides (FR-37).
- **The process dies while waiting** → `stopped`. **Try again** opens a new one.
- **The server is turned off, edited or removed while it waits** → its sign-in is cancelled first.
- **Removing fails after the sign-out** → the error says so; the server stays, *Needs sign-in*.
- **No browser can be opened** → the wait goes on: *Francois could not open the browser. Copy the link.*
- **An `Authorization` header is configured and refused** → `failed`, and Claude Code does not offer a sign-in
  **[V]**: *The configured Authorization header was refused.*, with **Retry**; *Edit…* is in the menu.
- **Cost.** Opening the page starts the project's approved servers once, like a session does, and a sign-in
  starts the user's and plugins' servers a second time. Accepted for a clean cancel (FR-3).

## 8. Design brief

Screens, states and light twins are the frames listed above, on the Figma page *M2 · MCP manager*; both themes
come from the tokens (`src/styles.css`), never from a fixed colour. State frames: 80a `499:64187`, 82a
`499:64198`, 82b `499:64211`, 82c `499:64224`, 81a `499:64249`, 82d `499:64262`; note `499:64276`.

Reused from `src/ui/`: `SettingsHeader`, `SettingsCard`, `SettingsNote`, `TabGroup`, `Tag`, `Switch`, `StateIcon`,
`Button` (`attention` for **Sign in**, `primary` for the window's one strong action), `IconButton`, `Modal`,
`Radio`. Attention violet is for sign-in, client ID and approval. Moving parts: the waiting ring only.

**Where this spec leaves the mock**, all for a fact found by a test:

| Mock | Spec | Why |
|---|---|---|
| 81 shows tool descriptions | Name and *read-only* | `mcp_status` has none (FR-30) |
| 82a *You or your workspace declined the access* | *…or the server rejected the answer* | Not told apart (FR-37) |
| 84 *Turn off here* | *Turn off in `<project>`* | The choice is the project's (FR-28) |
| No state for checking, approval, client ID row, old CLI, untrusted folder | FR-25, FR-26 | They exist |

## 9. Acceptance criteria

- [ ] A project with no session lists its servers, plugins included, and no message reaches the model (FR-2, FR-12).
- [ ] An undecided or refused `.mcp.json` server is never started by the manager, nor any hook; an untrusted
      folder opens no process (FR-5, FR-6). Test with a server and a hook that leave a mark.
- [ ] With a fake `claude`: reply, error, silence and sudden exit each give the stated notice (FR-7–FR-9).
- [ ] No process is left after the page, a sign-in or the app closes, and a toggle made just before is kept (FR-4).
- [ ] Canary values in headers, arguments, `${VAR}`, client ID, link, `state` and pasted address appear in no
      snapshot, event, error or log (FR-17, FR-57–FR-59).
- [ ] Each scope offers exactly its rights, and the core refuses the others (FR-16).
- [ ] End to end with a fake OAuth server: sign-in, refusal, timeout, cancel, paste, sign-out; never with the
      real `~/.claude` or keychain (FR-34–FR-39).
- [ ] Two sign-ins side by side keep their own state, and cancelling one leaves the other (FR-3, FR-39).
- [ ] Closing window 82 does not cancel; changing the account does, with 82d (FR-40, FR-42).
- [ ] After a sign-in, the next turn has the server's tools, and the sessions of that account say so (FR-19).
- [ ] No typed secret is ever in `.mcp.json`; unknown keys, quoted arguments and Windows paths survive an edit;
      an unreadable file is left alone (FR-45–FR-50).
- [ ] An OAuth server is added and signed in to in one go; giving up leaves it (FR-52–FR-54).
- [ ] Screens 80, 80a, 81, 81a, 82, 82a–82d, 83 and 84 match their frames in both themes, work from the keyboard,
      and announce their changes (§8).
- [ ] The card never blocks the turn, comes back only after a change, and is not there after a restart (FR-61–FR-65).

## 10. Amendments to `mcp-panel`

- **§0** *"Writes stay project-only"* and **FR-26**: replaced by FR-45–FR-51. `mcp_attach` and `mcp_detach` by FR-56.
- **§0b**, first symptom: *"the per-turn `claude -p` spawn skips both dialogs, so an unapproved server never
  starts"* is **wrong**. It starts. Only a refusal stops it. The code already knows
  (`src-tauri/src/session/mcp_approval.rs`, module doc). FR-A1 to FR-A9 stand; `pending` means *no decision
  yet*, not *stopped*.
- **§0d FR-A12** *"there is no sign-in action yet"*: replaced by FR-66.
- **§2 non-goals** on user scope, OAuth and editing in place: lifted by this spec.
- The MCP tab, its `mcp_list` / `mcp_detail` and the `mcp.update` event stay.

## 11. Tickets and files

Rule: **MC-4 and MC-7 lay out every shared file**, with stubs, so that the tickets that follow in parallel each
fill files nobody else opens.

| Ticket | FRs | Files it owns |
|---|---|---|
| **MC-4** FRAN-122 | 1–17, 31 (core) | `src-tauri/src/mcp/mod.rs` (the whole contract mirror, `pub mod` of every child), `context.rs`, `control.rs`, `snapshot.rs`, `files.rs`, `mask.rs`, `rights.rs`, `sign_in_record.rs`, `notify.rs`, `testutil.rs` (the fake `claude`); **stubs** of MC-5's and MC-6's commands; `pub mod mcp` in `lib.rs`, where the modules are declared; all registrations in `main.rs`; `src/lib/mcp-api.ts` (not `api.ts`, already 875 lines); `session/mcp.rs` (`mcp_reconnect` moves out) |
| **MC-5** FRAN-123 | 19, 32 (core), 34–41 | `src-tauri/src/mcp/sign_in.rs`, `sign_in_tests.rs`, `sign_out.rs`, `browser.rs`, `clipboard.rs`; `Cargo.toml` and the plugin line in `main.rs` |
| **MC-6** FRAN-124 | 28 (core), 45–51, 53 (core), 56 | `src-tauri/src/mcp/edit.rs`, `write.rs`, `command_line.rs`, `client_secret.rs`, `toggle.rs`, `remove.rs`, `probe.rs`; `session/mcp.rs` (`mcp_attach`, `mcp_detach`) |
| **MC-7** FRAN-125 | 18, 23–26, 42, 43 | `src/lib/mcpManagerStore.ts`; `src/features/mcp/McpServersPage.tsx`, `mcp-settings.ts`, `mcp-settings.css`, `McpServerRow.tsx`, `SignInDialog.tsx`, `sign-in.ts`, `sign-in.css`, `useMcpManager.ts`; `src/app/settings/SettingsView.tsx`; **stubs** `McpRowMenu.tsx`, `McpServerPage.tsx`, `McpServerForm.tsx`, `ClientIdDialog.tsx`, mounted with their final props |
| **MC-8** FRAN-126 | 27, 28 (UI), 29–33 | `McpRowMenu.tsx`, `McpServerPage.tsx`, `RemoveServerDialog.tsx`, `server-page.ts`, `server-page.css` |
| **MC-9** FRAN-127 | 44, 52–55 | `McpServerForm.tsx`, `server-form.ts`, `server-form.css`, `ClientIdDialog.tsx`, `CatalogTab.tsx` (replaces `RegistryStep.tsx`, `ParamsStep.tsx`, `useAttachFlow.ts`); `paletteCommands.ts`; the `+` and overlay in `McpPanel.tsx` |
| **MC-10** FRAN-128 | 61–66 | `src/features/mcp/McpSignInCard.tsx`, `sign-in-card.ts`, `sign-in-card.css`; `ConversationView.tsx` (one mount); `ContextSection.tsx`; the detail popover in `McpPanel.tsx` |
| **MC-11** FRAN-129 | 20–22 | `src-tauri/src/mcp/codex.rs`, `session/adapter/codex/native/resources.rs`, `docs/guide/agents-mcp-skills.md` |

- **MC-5 and MC-6** share only `main.rs` (one plugin line from MC-5) and call `notify.rs` without changing it.
  `sign_out.rs` belongs to MC-5; MC-6 calls it, and until it lands uses MC-4's stub through the same function.
- **MC-8, MC-9 and MC-10** share only `McpPanel.tsx`: MC-9 touches the header and the overlay, MC-10 the popover.
- `src/app/settings/SettingsView.tsx` is MC-7's alone.
- **Module direction:** `mcp/` uses `session`, `account`, `project` and `permissions`; nothing uses `mcp/` except
  `main.rs`, the bin crate over `lib.rs`. That is why `mcp_reconnect`, `mcp_attach` and `mcp_detach` **move** instead of calling it: no new cycle.

**Every ticket's criteria, and where they are answered**

| Ticket | Criterion → requirement |
|---|---|
| FRAN-121 | every screen 80–84 → FR-23–33, 42–44, 52–55, 61–66 · old CLI → FR-7, 9, 26 · no token in a type → §5, FR-57 · `frozen` → after the user's approval |
| FRAN-122 | no session, plugins → FR-1, 12 · no model call → FR-2 · no process left → FR-4 · `config` filtered → FR-17 · fake `claude` → FR-7–9, §9 |
| FRAN-123 | end-to-end test → FR-34–39, §9 · real store untouched → §9 · tools at the next turn → FR-19 · app closed → FR-4, 41 |
| FRAN-124 | no secret in `.mcp.json` → FR-46 · unknown keys → FR-45, 50 · unreadable file → FR-45 · quotes and Windows paths → FR-48 · plugin read-only → FR-16 |
| FRAN-125 | no terminal → FR-34–38, 42 · two at once → FR-3 · keyboard, announcements → §3, FR-25 · themes → §8 · vitest → `sign-in.ts`, `mcp-settings.ts` |
| FRAN-126 | actions by scope → FR-16, 27 · off at the next message → FR-19, 28 · over 50 tools → FR-30 · no secret shown → FR-17, 29 · themes → §8 |
| FRAN-127 | one flow → FR-53, 54 · errors under the field → FR-47, 52 · giving up → FR-54 · secret in the project → FR-46 |
| FRAN-128 | the turn goes on → FR-61 · card closed → FR-64 · not *Needs you* → FR-61 · reopening → FR-65 |
| FRAN-129 | epic criteria, gaps, guide → FR-20–22, §13 |

## 12. What MC-3 tested

20 December 2026, Claude Code 2.1.353 on macOS unless noted, in disposable folders outside the repository, with a
file in place of the keychain and no model call. It adds to the MC-1 report.

| Question | Observed |
|---|---|
| Undecided `.mcp.json` server, trusted folder | Starts. Refused one: does not |
| Same with `--settings {"disabledMcpjsonServers":[…]}` | Does not start, 2.1.353 and 2.1.63. Files unchanged. Wins over `enabledMcpjsonServers` and `enableAllProjectMcpServers`; a user server of that name still starts |
| Project `SessionStart` hook in a control-only process | Runs, in an untrusted folder too. Not with `disableAllHooks`, which also stops a plugin's hook but not its servers |
| `mcp_status`, tools | `name` and `annotations`; no description |
| Cancelling one sign-in | `mcp_reconnect`, `mcp_toggle` off and `mcp_clear_auth` leave its port open |
| Refusal in the browser | `No active OAuth flow`, `mcp_sign_in_failed`; same when the token exchange fails; no code on 2.1.63 |
| No answer | The wait ends at 300 s: port closed, `needs-auth`, and the same `mcp_sign_in_failed` as a refusal. Some 150 probes without a code did not disturb it |
| `.mcp.json` in a parent folder | Read and started, even above the repository's root. The inline list stops it |
| `.mcp.json` with a BOM; with a comment or a trailing comma | Started; ignored |
| `mcp_toggle` on, server without a sign-in | `mcp_server_needs_auth`, yet turned on |
| Linked worktree | Same `disabledMcpServers` and local servers as the main folder |
| Editing a signed-in server | An unknown key or the callback port: still connected. Headers or address: `needs-auth` |
| `claude mcp add-json` | Drops unknown keys; refuses an existing name; leaves a broken file alone; `-` (stdin) refused by 2.1.63 |
| `--client-secret` with `MCP_CLIENT_SECRET` | Stored in the keychain entry, not in the config; sign-in works |
| `claude mcp remove` | Erases the token and the client secret; keeps the other entries' unknown keys |
| `mcp_toggle` on a **made-up** connector | Accepted, kept by a new process. No real connector was tried |

## 13. Hypotheses, not verified

1. A full sign-in with a real provider (Linear, Notion, Figma): approval, expiry, renewal. MC-5 must do it once.
2. WSL: the browser reaching the return port; `WSLENV` carrying `MCP_CLIENT_SECRET`; `--settings` through `wsl.exe`.
3. Native Windows: closing stdin, killing the tree, opening a link with `&`, `--settings` through a `claude.cmd`.
4. `mcp_authenticate` and `mcp_toggle` on a real claude.ai connector.
5. `codex mcp login` and `logout` under a per-account `CODEX_HOME`.
6. Two sign-ins on the same fixed callback port (§7).
7. The control requests are not documented: a version may change them. FR-7 and FR-9 are the safety net.

## 14. Open questions

1. **Should a session's turn also hold back undecided servers?** Today a turn starts them, while the app says
   *Needs approval*. The same `--settings` would stop them. *Recommendation: yes, in a ticket of its own*, since
   servers people use today would stop until approved. Until then FR-31 says what happens.
2. **On/off for claude.ai connectors?** It worked on a made-up one only. *Recommendation: leave it out, and turn
   on `actions.toggle` after one try on a real connector in MC-11.* The contract does not change.
3. **`tauri-plugin-clipboard-manager`, a new dependency, for Copy link?** *Recommendation: yes.* Without it the
   link has to go through the webview.

## Remediation

(Empty until a review returns findings.)
