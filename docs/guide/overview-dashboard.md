# Overview dashboard

The Overview answers one question across every project: does anything need me? Open it from
**Overview** in the app bar, with `o`, or from the command palette (**Overview**). Pressing `o` again
returns you to the conversation. While the window is split into several panes, the `o` key does nothing;
use the app bar.

It shows the same sessions as the [roster](/guide/sessions-and-projects), arranged for reading rather
than for navigating. You can answer an approval from it, and everything else opens the session.

## When it opens by itself

Francois starts on the Overview when the roster is scoped to **All projects**. Widening the scope from
one project back to **All projects** also returns you here, because there is no longer one project in
view.

Picking a project in the roster's scope control does the opposite: it takes you into that project's
first session.

## The headline

The headline counts what is waiting: *3 sessions need you*, or *Nothing needs you*. A session counts
when it is one of these:

- blocked on an approval,
- asking a question,
- an [orchestrator](/guide/orchestrator) with a plan to approve,
- finished, with uncommitted changes to review.

The line under it covers the rest, leaving out anything at zero, for example *2 running with 3 subagents
· 3 idle · 1 failed — across orbit, docs and infra*.

On the right are a project filter, the **By state** / **By project** switch and **New task** (`n`). The
filter narrows the dashboard and leaves you on it, unlike the roster's scope control. It is the same
project scope, though, so the roster narrows with it.

## Session cards

**By state** is the default. It shows a card for every session that is asking or doing something, most
urgent first:

| Card | Meaning | Action |
| --- | --- | --- |
| **Needs approval** | A tool call waits for permission | **Allow** · **Deny**, once only |
| **Plan to approve** | An orchestrator wants to spawn sessions | **Open** |
| **Asked a question** | The agent is waiting for an answer | **Answer** |
| **Finished** | Settled, with uncommitted files | **Review** |
| **Running** | A turn is in flight | **Open** |
| **Failed** | The last turn failed | **Open** |

Idle sessions with a clean working tree get no card here; the line under the headline counts them.

**By project** shows every session, idle ones included, under its project. Projects with no session are
listed too, a project whose folder is gone is marked **missing**, and sessions outside any project go in
an **unlinked** group at the end. Francois remembers which of the two views you chose.

A card carries the state and its age (a live clock while running), the provider's mark and the session
name, then the project and branch. Below that comes what matters now: the command waiting for approval,
the running step, or the error. The footer shows lines added and removed, and the number of files or
running subagents.

Clicking a card opens the session. **Review** opens it on its
[Changes view](/guide/diff-and-shell#the-changes-view). To allow something permanently, open the session:
that choice is made next to the full request.

## Recent activity

Below the cards, **Earlier today** (**Recent activity** once it goes back further) lists what happened,
newest first: sessions started, turns finished, failures, sessions removed, and subagents finished or
failed. Click a line to open its session.

The list follows the project filter and shows up to 40 entries. It keeps the last 200 in memory only, so
it starts empty each time you launch Francois.
