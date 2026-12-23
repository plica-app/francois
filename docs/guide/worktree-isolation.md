# Worktree isolation

Francois runs many sessions at once, but by default every session on a given project **shares one
working tree**. Two sessions on the same repo means one edits files the other is reading, the Changes
view shows a mixture of both, and committing from either is a coin flip. Worktree isolation fixes that:
a session gets its own `git worktree` — its own checkout, on its own branch, in a separate directory — so
parallel sessions on one repo become genuinely safe.

## Creating an isolated session

Open **New task** (`n`) and choose a project or directory that is a git repository. **Where it works**
offers two choices (it is absent outside a repository):

- **Current checkout** — edits land in your working tree.
- **Dedicated worktree** — an isolated copy on a new branch.

**⌘K → New session in worktree…** opens the same dialog with the second one already selected.

With **Dedicated worktree** selected:

- The **branch** is prefilled as `feat/<session name>`, or `feat/<directory name>` while the session has
  no name. Edit it freely.
- A line under the choices shows where the worktree will live:
  `<repo-parent>/.francois-worktrees/<repo-name>/<branch-slug>`.
- **Base ref**, under **Advanced**, is prefilled with the repository's default branch.

**Start task** fetches first (for up to 20 seconds), then creates the worktree and opens the session
there. A new branch starts from the freshly fetched tip of the base branch when there is one, not from a
local copy that may be days old.

The tree is a **bare checkout**: no dependencies are installed, and gitignored local config (such as
`.claude/settings.local.json` or a local `.mcp.json`) is not carried over. Only your existing MCP
approvals are copied, so Claude doesn't ask about the same servers again. A dismissible notice above the
transcript reminds you, and says which base the branch was forked from, or that the fetch failed and
your local base was used.

## Branch name already in use

Two cases the dialog handles inline:

- **The branch already exists.** It will be checked out as it is, and the base ref is ignored.
- **The branch is already checked out in another worktree.** The dialog offers to **open a session there
  instead**, which changes nothing in git.

## Attaching to an existing worktree

When the repository already has linked worktrees, **Or attach to an existing worktree…** lists them, with
a note on the ones that are locked, missing, or in use by another session. The new session opens in the
one you pick, with no git change. Two sessions in one worktree share a checkout, so their changes and
commits will mix.

You can also create a worktree, or start a session in one, from the
[Branches tab of the repository page](/guide/repositories#branches-and-worktrees).

## Seeing where a session works

The session header shows the branch followed by `worktree`; hover it for the full path. In a session on
the main checkout, the Changes view lists the worktree sessions opened from the same repo, for example
`2 worktree sessions · feat/auth, feat/parser`.

## Removing a worktree session

Right-click a session in the roster and choose **Remove session**. For a worktree session, the
confirmation adds an unticked option: **Also remove the worktree**.

- **Left unticked**, the directory stays on disk and you can attach a session to it later.
- **Ticked**, the directory is deleted with the session.

::: warning Uncommitted work
If the worktree has uncommitted files or unpushed commits, the option says so. Ticking it anyway deletes
the directory, and **the uncommitted changes are lost**.
:::

The **branch is always kept**, so commits survive. A worktree that another session also works in is kept
too.

To clean up afterwards, **Prune merged worktrees** on the
[repository page](/guide/repositories#branches-and-worktrees) removes the worktrees of merged branches,
together with those local branches.

## What this deliberately doesn't do

- No automatic merge-back or rebase. Review and commit in the Changes view, then open a request with
  **Create PR**.
- No copying of gitignored files (`.env`, local settings) into the new tree.
- No dependency installation or per-project setup command.

If Francois crashes while creating a worktree, the directory can be left behind. See
[Troubleshooting](/reference/troubleshooting#orphaned-worktree-directories) for the manual cleanup.
