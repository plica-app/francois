# Orchestrator

An **orchestrator** is a Claude Code session that never does the work itself. You give it a goal; it
reads the projects in its scope, proposes a plan of child sessions, and follows them once you approve.
The children are ordinary sessions: you can open one, talk to it, review its changes and stop it like
any other.

![An orchestrator conducting its fleet](/screenshots/orchestrator.png)

## Creating one

Open **New task** (`n`) and pick **Orchestrator** in the header. The form asks for:

- **What is the goal?** — sent as the session's first message, up to 32 KiB.
- **Name** — for example `release-0.47`. It also names the children's default branches.
- **Scope** — the 1 to 16 projects it may spawn into. It can read all of them and start sessions in
  no other.
- **Orchestrator model** — the model of the conductor itself.

`⌘⏎` starts it. An orchestrator needs a **Claude Code account**, and it cannot run under WSL. Its
children can: they run wherever their project's defaults and account say, so a child may well be a
Codex or Grok session.

### Limits

| Limit | Range | Default |
| --- | --- | --- |
| Max in parallel | 1–8 | 4 |
| Max sessions | 1–32 | 8 |
| Token budget | 100k–50M | 3M |

The budget counts the children's input and output tokens, not cache reads. When it is reached, new
plans are refused and queued steps do not start, but **sessions already running are never cut off**.
Some runtimes don't report usage; the meter then shows a `~`. All three limits can be changed later
with **Limits** in the fleet header. Lowering one stops nothing that is already running.

### Defaults for the sessions it spawns

| Chip | Choices | Default |
| --- | --- | --- |
| Model | any model of the account, or the project's own default | project default |
| Permissions | auto, ask, accept edits, plan, bypass | auto |
| Where | own worktree each, or the project checkout | own worktree each |
| Git | ask, allow | ask |
| Base | the ref each worktree branches from | project default |

**Bypass** is last and tinted red on purpose: every child then runs its tools without asking.

### Guards

- **Ask before spawning** is on by default. Turn it off and accepted plans start at once.
- **Approvals come to you** is on and locked.
- **Let sessions spawn sessions** is off and locked.

## Approving the plan

When the orchestrator submits a plan, nothing starts. The session moves to **NEEDS YOU** in the roster
(*Wants to spawn 5 sessions*), you get a notification, and two things appear in its view: a
**Spawn N sessions?** card in the conversation, and the **proposed plan** beside it, one card per step
with its task, project, branch and model.

The card shows the plan as a `francois session spawn …` command line. Francois writes that line from
the plan it has resolved, not from what the agent typed, so it is what will really run.

- **Approve & spawn** — or `⌘⏎` while the card or the plan has focus.
- **Edit plan** — change a step's name, task, project, model, permissions, place, branch or base; drag
  to reorder (`Alt+↑/↓` from the keyboard), drop a step with `⌫`, or add one. **Save** checks the whole
  plan again and refuses it with the step at fault. You cannot approve while edits are unsaved.
- **Deny** — with an optional reason, which the orchestrator reads.

You can also type in the composer to ask for a different plan. A plan holds at most 16 steps, and only
one can wait for you at a time.

Before a plan ever reaches you, Francois refuses it outright if a step is outside the scope, asks for
bypass when your defaults don't, names an unknown model or an invalid branch, or goes over the limits.
The orchestrator gets the reason and plans again.

## The queue

A step can depend on earlier ones (`after 1, 2`). It starts by itself once **the first turn of each of
those steps has ended cleanly** and a parallel slot is free. A dependency that fails or is dropped
leaves its dependents queued: they are never started or dropped behind your back.

On a queued card, **Start now** ignores the dependencies, even while the fleet is paused. It still
respects the parallel limit and the token budget. The `×` drops the step.

A step is *done* when its session's first turn ends. Carrying on the conversation in that session
afterwards does not change the plan.

## Following the fleet

The view splits in two. The **Conductor** is the orchestrator's own conversation, with a composer to
steer it. The **Fleet** shows a header with the counts, the parallel slots and the tokens used, then a
**timeline**, then one card per step.

The timeline has one row per step in plan order: a bar from the start of its session, solid for the
current turn, violet while it waits on you. Click a row to go to its card. Cards are sorted by what
they need:

1. **Needs you** — the command or question that blocks the session. Answer an approval right there with
   **Allow** or **Deny**; a question opens in its session.
2. **Running** — the last actions and the one in progress, the changes so far, the context used.
3. **Failed** and **queued** — the error, with **Drop**; or what the step waits for, with **Start now**.
4. **Done** — the session's last line, its changes, and **Review** to open them.

Past 8 steps, the timeline scrolls and the finished cards fold into one *N done* line. Arrow keys,
`Home` and `End` walk the rows and the cards; `⏎` opens the session.

In the [roster](/guide/sessions-and-projects), the orchestrator is a card with its steps nested under
it. A child that needs you also appears in NEEDS YOU, marked with the orchestrator it came from.

### Pause and stop

The session header replaces `Stop` with two controls:

- **Pause fleet** holds the queue. Running sessions carry on. **Resume** releases it.
- **Stop all** stops the orchestrator's turn and every running child's, then pauses the fleet.

After you restart Francois, a fleet that still has queued steps comes back **paused**, a plan that was
waiting for approval is gone, and a step whose first turn was cut off is marked failed.

### Removing an orchestrator

Its confirmation offers to remove the sessions it spawned, and their worktrees, too. **Both boxes start
ticked.** It says how many children are still working and how many worktrees have uncommitted changes,
which would be lost. Branches are always kept.

## What it never does

- **It never merges.** No button or step merges a branch. That stays with you, in the
  [GitHub & GitLab](/guide/repositories) view or in a session.
- **It never answers for you.** A child's approvals and questions only ever come to you.
- **It goes one level deep.** A child cannot spawn sessions.
- **It has no file-editing tools.** It runs in Claude Code's `auto` mode with the editing tools removed
  and a rule against changing any checkout. Shell commands are judged by Claude Code's classifier
  against that rule, so treat this as a strong guard, not a sandbox.

The orchestrator talks to Francois through the same [`francois` CLI](/reference/cli) you can use from a
terminal.
