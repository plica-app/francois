---
layout: home

hero:
  name: Francois
  text: Mission control for your coding-agent fleet
  tagline: A native desktop app that runs and supervises many agent sessions in one window — Claude Code, Codex, Grok, Gemini and OpenAI-compatible endpoints — each with its transcript, its changes and real shells.
  image:
    light: /francois-mark-light.svg
    dark: /francois-mark-dark.svg
    alt: Francois
  actions:
    - theme: brand
      text: Get started
      link: /guide/getting-started
    - theme: alt
      text: What is Francois?
      link: /guide/what-is-francois
    - theme: alt
      text: GitHub
      link: https://github.com/plica-app/francois

features:
  - title: A roster sorted by what wants you
    details: Every session in one list, grouped by state — needs you, running, idle, archived. Allow or deny a request from the row itself, without opening the session.
  - title: Calm, structured transcripts
    details: Not scraped terminal output. Messages, tool calls, approvals and questions render as what they are, streaming live. Tools are one-line steps you open to see what ran.
  - title: Changes you can commit
    details: The session's working tree as a folder tree with a filter, a unified diff with word-level emphasis, stage all and commit without leaving the app.
  - title: Real shells
    details: PTY-backed terminals in the session's directory, several per session. Not a toy console — your actual shell, right next to the AI.
  - title: Orchestrator
    details: Give a goal to an orchestrator session. It proposes a plan of child sessions, you approve or edit it, and the fleet reads as a timeline within the limits you set.
  - title: Jira tickets
    details: Start a session from a ticket, follow its acceptance criteria beside the conversation, and hand it back. Four kinds of write to Jira, each one optional.
  - title: GitHub and GitLab
    details: Pull and merge requests, commits, branches, worktrees and CI logs, through the gh or glab sign-in you already have.
  - title: Code editor
    details: Monaco with a file explorer, search and language servers. Send a selection to a session, or see what an agent changed in a file.
  - title: Several runtimes and accounts
    details: Claude Code, Codex, Grok, Gemini and OpenAI-compatible endpoints in one roster, with several accounts side by side and a default per project.
---

## The window, in one picture

![A session in Francois: the roster on the left, the transcript in the middle, the session panel on the right](/screenshots/session.png)

The **app bar** runs across the top: Overview, Sessions, GitHub or GitLab, Code, and the command
palette. Below it, the **roster** lists every session, the **main column** holds the one you're
reading, and the **session panel** shows its changes, its activity and its context. Press `[` and `]`
to fold the two sides, and `⌘K` / `Ctrl+K` for everything else. Up to four sessions fit side by side.
See the [Interface tour](/guide/interface-tour) for the full walkthrough.

## Install in one line

```sh
npm i -g francois --allowed-scripts=francois
```

Then open it from the Start Menu, Launchpad, or your applications menu like any other app. See
[Getting started](/guide/getting-started) for requirements, building from source, and what gets
registered where.
