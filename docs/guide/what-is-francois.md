# What is Francois?

**Francois** is a native desktop app that turns coding agents from terminal tabs you babysit into
an actual control room. It spawns and supervises **many agent sessions** across different project
directories, streams each one's activity into a structured UI, and puts a **real terminal** next to
the AI — so you never leave the window to run something yourself.

A session is one conversation with an agent, working in one folder. It can run on
[Claude Code](https://claude.com/claude-code), Codex, Grok, Gemini or an OpenAI-compatible endpoint,
and they all share the same roster and the same transcript.

The interface is quiet graphite, in a dark or a light theme, and colour is reserved for state: cyan
is running, violet is waiting on you, green and red are success and danger. It is keyboard-first,
with full mouse support.

## The problem it solves

A coding agent stopped being one terminal tab a long time ago for anyone running it seriously.
You've got a refactor running in one repo, tests being written in another, an infra change
waiting for review in a third — and you're alt-tabbing between terminal windows like it's
air-traffic control with sticky notes. Francois gives every one of those sessions a home in one
window: its own transcript, its own changes, its own subagents, its own shells.

## What's in the window

- **The app bar** — Overview, Sessions, GitHub or GitLab, and Code, then the command palette, plan
  usage, theme, settings and account. See the [Interface tour](/guide/interface-tour).
- **The roster** — every session, grouped by state: needs you, running, idle, archived. See
  [Sessions & projects](/guide/sessions-and-projects).
- **Conversation** — the structured, streaming transcript: messages, tool steps, approvals and
  questions, with the composer below. See
  [Conversation & permissions](/guide/conversation-and-permissions).
- **Changes and Terminal** — the session's working tree, staged and committed without leaving the
  app, and real PTY-backed shells in its directory. See [Changes & terminal](/guide/diff-and-shell).
- **The session panel** — Changes, Activity and Context beside the conversation, plus Ticket when
  the session works on a Jira ticket.
- **Overview** — every project at once: what needs you, what is running, what just happened. See
  [Overview dashboard](/guide/overview-dashboard).

## What you can do with it

- Give a goal to an [orchestrator](/guide/orchestrator), approve its plan, and follow the fleet.
- Start a session from a [Jira ticket](/guide/jira) and hand the ticket back when it's done.
- Review requests, CI checks and branches on [GitHub & GitLab](/guide/repositories).
- Read and edit files in the [Code editor](/guide/code-editor), and send a selection to a session.
- Watch [subagents, MCP servers and skills](/guide/agents-mcp-skills) inside a session.
- Keep parallel work apart with [worktrees](/guide/worktree-isolation), and several
  [accounts](/guide/accounts) side by side.
- Continue a Claude Code session from your phone with [Remote control](/guide/remote-control).
- Add your own tabs with [extensions](/guide/extensions), or script the running app with
  [the francois CLI](/reference/cli).

## What Francois is not

- Not a replacement for your agent. A Claude Code session runs the real `claude` CLI underneath, and
  Codex, Grok and Gemini sessions run theirs. Only OpenAI-compatible endpoints, which have no agent
  of their own, use a loop built into Francois.
- Not a web app. It's a native Tauri 2 app — a Rust core managing sessions and PTYs, and a
  React + TypeScript frontend in the system webview.
- Not tied to one project. Sessions can span any number of working directories at once.

## Known gaps

- Only Claude Code can be an orchestrator, and the other runtimes have fewer features in general.
- Gemini sign-in and a full Gemini session have not been checked with a real account.
- A message sent while the agent works waits for the end of the turn. To redirect it sooner, use
  **Stop** in the session header, or `Ctrl+C` in the composer.

## The name

Named after **Claude François** — the French singer with the immaculate choreography. He kept a
stage full of Claudettes perfectly in sync; Francois does the same for a fleet of Claudes.
*Comme d'habitude.*
