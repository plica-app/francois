# Conversation & permissions

The Conversation view is where you work with a session: a transcript of what the agent said and did,
a composer for your next message, and the approvals and questions that need an answer from you.

## The transcript

Your messages are marked by a line down the left and a small `You · 10:42` label. Each reply opens with
who wrote it: the provider's mark, its name and the model, with the turn's figures on the right.

What the agent does appears as a thread of one-line steps: a dot, the tool, what it touched, and the
result, such as `176 lines` or `+11 −6`.

- A **cyan** pulsing dot is the step in progress, with its elapsed time.
- A **grey** dot is finished.
- A **red** dot failed.
- A **yellow** dot with a `blocked by hook` tag was refused by one of the project's hooks, not by the
  agent. The hook's reason is on the line below.

The rest of the thread follows the same style:

- **Thinking** is one quiet line, `Thought for 6s`. Click it to read the thought.
- **Subagents** started together share one line with their names. **View →** opens their transcripts.
- The agent's current **plan** is drawn as a checklist that updates as it works.
- **Images** returned by a tool appear as thumbnails on the step. Click one to see it full size.

The view follows new content. Scroll up to read and it stays put, with a button counting what has
arrived since; click it to return to the end.

A new session shows a short introduction instead: whether the repository has a `CLAUDE.md`, the state of
the branch, and the sessions that worked here recently.

### Focus and Detailed

The transcript has two densities. Press `v` to switch, or click the line at the foot of the transcript.

- **Focus**, the default, folds what is finished. A turn's completed steps become one line, such as
  `Worked 1m 12s · read 4 files · edited 2 files`, and earlier exchanges become one line each. Click a
  line to open it in place. The step in progress, failures and anything waiting on you are never folded.
- **Detailed** shows every step.

Your choice is remembered for each session. Set the default for the others in **Settings → Appearance**.

### Finding text

`⌘F` or `Ctrl+F` searches the loaded transcript, folded steps included, and opens whatever holds the
match. `⏎` and `⇧⏎` step through the results.

## Inspecting a step

A step with a small arrow opens when you click it. An edit shows its diff, a command shows the command
line and its output, and any other tool shows its result.

**Inspect** adds the full record: the tool, the folder it ran in, the size of the output and the raw
input. Long output is folded, with **show all** to open it. On a command you can also copy it, or paste
it into the session's terminal. Pasting never runs it.

## Links, files and paths

`⌘`-click or `Ctrl`-click a link or a path in the transcript to open it: web addresses in your browser,
files in your external editor, at the right line when the path includes one.

The file a step touched, and an inline `path:line` that exists in the project, also react to a plain
click, which opens them in the [Code view](/guide/code-editor).

In the session panel, clicking a changed file opens its diff, and `⌘`-click or `Ctrl`-click opens it in
your editor.

## The composer

`⏎` sends and `⇧⏎` adds a line. The line under the field shows the model, effort and permission mode;
click it to [change them](/guide/sessions-and-projects#session-settings). An unsent draft is kept when
you switch to another session.

### Queueing messages

You can send while the agent is working. The message waits above the composer and goes out when the turn
ends, in order, with up to 20 waiting. The `✕` on a waiting message takes it out of the queue and puts its
text back in the composer.

A queued message does not redirect the turn in progress. To change course now, stop the turn first.

### Stopping a turn

Click **Stop** in the session header, or press `⌃C` in the composer with no text selected. If messages are
queued, the next one starts.

### Recalling earlier messages

With the caret on the first line, `↑` brings back your previous message and `↓` returns towards the draft
you were writing. Each session keeps its last 100 messages until you quit the app. Slash commands and
messages that failed to send are left out.

### Attaching files and images

Drop files on the conversation, paste an image, or click the paperclip. Francois adds an `@path`
reference to your message, and you send it when you are ready. Attached images appear as thumbnails you
can remove.

- A file already in the session's folder is referenced where it is. Anything else is copied to
  `.francois/attachments/` inside that folder, which git ignores.
- Each file can be up to 10 MiB. Folders are refused.
- **Clear project attachments** in the palette deletes the copies for a whole project.

Code sent from the [Code view](/guide/code-editor) appears above the composer and goes with your next
message.

### Slash commands

Type `/` at the start of a message to list the commands the session can run: the ones Francois answers
itself, the skills found for the project, and those the agent's CLI reports after its first turn. Keep
typing to filter, `⏎` to run, `⇥` to complete the name and add arguments.

Francois answers these itself, even while a turn is running:

| Command | Result |
|---|---|
| `/usage`, `/cost` | Plan limits and when they reset |
| `/model` | The model list; click one to switch |
| `/status` | The session's current state |
| `/help` | The commands Francois handles |

`/clear` empties the conversation. The other commands go to the agent. Slash commands aren't available
on every runtime; when they aren't, the menu says so.

## Answering questions

When the agent asks a question, the session moves to **Needs you** and the question appears in the
transcript with its options. Pick one, or several when the question allows it, or type your own answer.
Then press **Answer** or `⏎`. Options also have number keys.

A set of questions is shown one at a time, with **Next** and **Back**. When the agent marks options as
recommended, **Accept recommended** picks them for you.

The turn is normally paused until you answer. A message you type in the meantime is queued. Stopping the
turn cancels the question.

## Approving tool calls

When the agent wants to do something its permissions don't cover, the turn pauses and an approval appears
in the transcript: the command, the diff or the address, and the reason when there is one. You can open
the full input before deciding.

| Choice | Effect |
|---|---|
| Allow once | Runs this call. Nothing is remembered. |
| Always allow | Runs it and adds a rule, so calls like it stop asking. |
| Deny | Refuses this call. The agent carries on without it. |
| Always deny | Refuses it and adds a rule. |

The number keys `1` to `4` match the buttons. Some runtimes offer fewer choices, and only those are shown.

Before you choose *Always*, the approval shows the exact rule it would add, for example
`Bash(npm test:*)`, and where: **This project**, the default, or **All projects**. Afterwards the step
keeps an **Undo** link, which removes the rule, and an **Edit rules** link.

You don't have to open the session. The roster shows the same approval with **Allow** and **Deny**. Those
two are for this call only: rules can only be added from the transcript, next to the full input.

How often you are asked depends on the session's
[permission mode](/guide/sessions-and-projects#permission-mode).

### The rules editor

**Manage permissions** in the palette lists the rules in your project and global Claude settings. Filter
them, turn one off, move it between *project* and *global*, or delete it.

The rules are stored in Claude Code's own settings files, so they also apply when you run `claude` in a
terminal, and Claude enforces them itself. This editor is only available for Claude Code sessions.
[Configuration](/reference/configuration) has the details.

## Messages above the transcript

- **Trust this folder**. Claude Code ignores a project's `permissions.allow` rules until its folder is
  trusted, so commands they cover keep asking. The banner says how many rules are affected and lets you
  trust the folder in one click. It can be dismissed for the session.
- **Usage limit reached**. The turn ended because the plan's limit is spent. The session stays open, and
  the banner says when you can send again if the reset time is known.
- **Previous thread unavailable**. The saved conversation can't be resumed. Start a new session to
  continue; this transcript stays readable.
