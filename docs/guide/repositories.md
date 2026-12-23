# GitHub and GitLab repositories

The **GitHub** entry in the app bar opens the repository page; on a GitLab repository it reads
**GitLab**, and for any other remote **Repository**. You can also open it from `⌘K` (**Open GitHub** / **Open GitLab**). The page follows the
active project, or the active session's directory when no project is selected, and puts requests,
commits, branches and worktrees in one place, linked back to your sessions.

![The repository page](/screenshots/github.png)

The header shows the repository, its remote, the current branch and how it stands against its
upstream, with a **Fetch** button and **New pull request** (or **New merge request**). That button opens
the provider's creation page in your browser with the current branch selected.

::: tip Let the agent open it
**Create PR** (or **Create MR**) in a session's [Changes tab](/guide/diff-and-shell#the-changes-tab)
asks the agent to commit, push and open the request itself.
:::

## Connect your account

Francois reuses the official CLI's existing authentication. For GitHub, install `gh` and run
`gh auth login`. For GitLab, install `glab` and run:

```sh
glab auth login --hostname gitlab.com
```

For a self-managed GitLab instance, use its hostname instead:

```sh
glab auth login --hostname gitlab.example.com
```

Authenticate in the same environment as the repository: a repository inside WSL uses the CLI
installed and authenticated inside that WSL distribution. Francois does not ask you to paste an access
token for either provider.

Commits, local branches and worktrees remain available when the provider CLI is missing or
unauthenticated. The requests tab then tells you what to install or run.

## Pull requests and merge requests

The list holds the repository's **open** requests, with a filter box. Each row shows the state, the
branches, a check summary, the review state and the session working on that branch, if there is one.
`↑`/`↓` move through the list once it has focus.

Selecting a request shows:

- its description, checks, changed files with their line counts, and unresolved comments;
- reviewers, labels, milestone and whether it can be merged;
- **Where this came from**, the linked session. Click it to open that session.

From there you can:

- **Review in François** opens the linked session's Changes view.
- **Open a session on this branch** opens the linked session, or starts one. A new session uses the
  worktree where the branch is already checked out, or creates one.
- **Update branch** brings a GitHub branch up to date with its base. GitLab has no equivalent here.
- **Open on GitHub** / **Open on GitLab** opens the request in your browser. **Reply** on a comment does
  the same: you answer on the provider.

## Checks and logs

Expand a check to see its job. GitHub Actions jobs list their steps, each with its own log; GitLab
jobs show one log for the whole job. The first failed job opens by itself, at its failed step, and the
log scrolls to the first error. While checks are pending, the list refreshes every 10 seconds.

Logs are stripped of terminal escapes and limited to the last 5,000 lines, with a link to the provider
for the full log.

When a check fails:

- **Re-run failed** (**Retry failed** on GitLab) runs the failed jobs again, after a confirmation.
- **Fix in a new session** opens a session on the branch and sends it the names of the failing checks,
  with excerpts from up to three failed logs when they can be read.

For a merge request whose pipeline belongs to a fork, Francois shows the pipeline status and a link to
that pipeline. Open it in GitLab to inspect its jobs or retry them.

## Merge

A request that is open and clean merges from Francois, after a dialog that names the branches and lists
the methods the repository allows. Anything blocked opens on the provider instead. Rebasing is not
offered as a GitLab merge method. Provider permissions, approvals and branch rules still apply.

Deleting the remote source branch is an unticked option in the dialog, not offered for a request from a
fork. Local branches and worktrees stay after a merge.

The same request also appears in the session panel, on the **Changes** tab of any session whose branch
has one open, with its state, its checks and the merge button.

## Commits

Pick a branch to read its history, grouped by day. Each commit is marked with its session, **agent**, or
**by hand**, and **From sessions** hides the ones made by hand. The detail pane shows the first file's
diff, the other changed files, the checks on that commit and its parent, signature and branch.

**Continue this session** opens the linked session. **Start a session from this commit** creates a
worktree on a new branch based there. Francois never rewrites history from this page.

## Branches and worktrees

One row per local branch: commits ahead and behind the default branch, its worktree, its session, its
request and its last commit. Filter by name, or by **With a worktree**, **Merged** or **Stale** (no
commit for 30 days). **Create** adds a worktree for a branch that has none, and the row's menu starts a
session there.

**Prune merged worktrees** lists the merged branches that no session uses. Confirming removes the
worktree **and the local branch** of each one you leave ticked. The default branch, the current branch,
unmerged branches and worktrees with uncommitted changes are always skipped, with the reason shown.
