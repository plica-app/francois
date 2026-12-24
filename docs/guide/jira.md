# Jira tickets

With Jira connected, a ticket can be the starting point of a session: it names the session and its
branch, its text becomes the first message, and its acceptance criteria stay beside the conversation
while the work goes on. When you are done, you hand the ticket back without leaving Francois.

This is not a Jira client. There is no board and no backlog, only the tickets you could pick up.

## Connecting an account

Open **Settings › App › Jira** and fill in:

- **Site** — `acme` or `acme.atlassian.net`. Jira Cloud only.
- **Email** — your Atlassian account.
- **API token** — created at `id.atlassian.com/manage-profile/security/api-tokens`, **without scopes**.

**Connect** tries them against Jira before saving anything. The token is then kept in a file only your
user can read. It is never shown again, never written to a log, and never given to a session or a
model.

**Add a Jira account** connects another one, up to ten, including two accounts on the same site. Each
has its own token, projects and statuses, and one that stops answering does not affect the others. A
ticket is always read and written with the account its project is mapped to. If that account is gone,
Francois says so rather than trying another.

An account's menu has **Test**, **Replace token**, **Disconnect** (forgets the token, keeps the
mappings) and **Remove…** (forgets the mappings too; your sessions stay). **Turn off** at the top of
the page hides Jira everywhere and stops every request, without forgetting anything.

## Mapping projects

A ticket can only be picked up in a Jira project mapped to a Francois project. Under **Projects ↔
repositories**, **Map a Jira project** pairs the two. Several Jira projects can point to the same
Francois project. Each row can also set:

- a **base** branch — otherwise the repository's default branch;
- its own **query**.

The query is plain JQL. Without one of its own, a project uses the **default query**:

```
assignee = currentUser() AND sprint in openSprints() AND statusCategory != Done
```

Francois adds the project to it and lists **at most 50 tickets** per mapping. A query Jira refuses is
reported under its field.

The same page also sets:

- **Branch and session names** — templates, `{type}/{key}-{slug}` and `{slug}` by default. `{type}` is
  `fix` for a bug and `feat` for anything else; session names also accept `{summary}`.
- **Acceptance criteria** — where a ticket keeps them, per account: a section of the description
  (titled *Acceptance criteria* by default) or a custom field.
- **What Francois may write to Jira** — see [below](#the-four-writes).

## Starting from a ticket

Open **New task** (`n`) and pick **From a ticket**, or click **Pick up a ticket** at the bottom of the
roster. The list follows the project you have narrowed the app to. It loads when you open it and when
you click **Refresh**, never on a timer.

`↑`/`↓` move, `/` jumps to the filter, `⏎` selects. The filter searches the tickets already loaded, by
key or words. With several mapped projects, each has its own section, and one that fails shows its
error and leaves the rest usable.

Selecting a ticket shows what the session will get:

- **The brief** — its first message: the summary, the description, the numbered acceptance criteria and
  the last 10 comments. You can edit it. Attachments stay in Jira.
- **The branch**, in a dedicated worktree, and the **session name** — both editable.
- **The model.**
- **When work starts — writes to Jira** — whether to move the ticket, with the status it leaves and the
  one it reaches.

**Start work on ORB-412** (`⌘⏎`) creates the session. Nothing is written to Jira before that, and if the
move fails, the session starts anyway.

From then on, the key leads the session's row in the roster and its header. Sessions on the same ticket
are grouped together.

## The Ticket tab

A session with a ticket has a **Ticket** tab, first in the session panel:

- **Acceptance criteria** — a checklist. Only **you** tick it. **Ask for evidence** asks the session to
  report which ones it believes are met and why; each answer appears under its criterion as a proposal,
  with a **Tick** button. If a criterion's text changes in Jira, its tick is dropped.
- **Linked** — the branch, the pull request, every session on the ticket, and **Add a session to
  ORB-412**, which starts another one on the same ticket with its own branch.
- **From Jira** — the last comments, read-only.

Your ticks are kept on this machine. They are not written to Jira.

## Handing back

**Hand back ORB-412…**, at the foot of the Ticket tab, is always available. It becomes the main action
once every criterion is ticked. It opens four lines, each with its own switch:

1. **Open a pull request** — the session is asked to create it, as with *Create PR*. Skipped if one is
   already open.
2. **Move the ticket** — shows the status it leaves and the one it reaches.
3. **Comment** — drafted by the session from its own conversation; edit it, or choose **Write it
   yourself**. The pull request's link is added at the end.
4. **Log time** — the time the ticket's sessions spent working, which you can change (`1h 05m`).

They run in that order, and each shows its own result. If one fails, the others still run, and you can
**Retry** it alone. Nothing is undone.

## The four writes

Francois writes to Jira in exactly four ways, always as you:

| Write | Default |
| --- | --- |
| Start work moves the ticket | on, once a status is chosen |
| Hand back moves the ticket | on, once a status is chosen |
| Hand back posts a comment | on |
| Hand back logs work time | off |

Each has a switch in Settings and another on the ticket itself, and each is shown before it happens.
The two statuses are ones **you pick** from your project's workflow. If a ticket's workflow has no
transition to that status, the write is skipped and the line says so. Francois never picks a similar
one.

## What it never does

- Create, close, delete or reassign a ticket, or edit its description.
- Edit or delete a comment.
- Move a ticket on its own: a session finishing changes nothing in Jira.
- Run an epic as a whole. Each ticket is started by hand.
- Send ticket text to a model, except to the sessions you start on that ticket.
- Keep a copy of your ticket list on disk.
