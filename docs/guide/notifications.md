# Notifications & sound

Francois tells you about exactly two things, because they're the two moments a fleet actually
demands your attention:

| Class | Fires when |
| --- | --- |
| **attention** | A session is blocked on you (a permission approval, a question, or an [orchestrator](/guide/orchestrator) plan to approve), or a Cohorte ticket starts waiting for you. |
| **turn finished** | A session's turn settled — it finished, or it failed. |

Both classes have two sinks: a **desktop banner** and a **tone**. They read the same trigger stream,
so a banner and a tone never disagree about what happened; they differ only in when they're allowed
to fire.

## Desktop banners

A banner is an ordinary OS notification, delivered through the platform's own notification centre. It
names the session and the reason, for example `api-refactor · needs approval: Bash`. The command itself
is left out, so it never ends up in the OS notification history. Where the platform reports the click,
clicking a session's banner focuses Francois and opens that session.

Turn-finished banners are suppressed when you were already watching: the session is on screen, in any
pane, **and** Francois is the foreground window. Attention banners are not gated that way — being
blocked matters whether or not you're looking.

## Cohorte tickets

A Cohorte ticket that starts waiting for you gives one banner and a tone, in any project, whichever
project is selected. The banner shows the ticket's title and what it asks, for example
`Export the invoices as CSV · checkpoint 1, the plan is ready`. Cohorte's own reason or question is
left out.

Tickets that were already waiting when Francois first read them stay quiet, and so does a ticket that
is still waiting for the same thing. It notifies again when it asks something else, or when it waits
again after moving on. Nothing is sent while Francois is closed.

## Tones

Banners only help when you're looking where banners appear. So the same two classes also play a **short
synthesized tone**:

- **No focus gate.** The tone plays whether or not Francois is in front — that's the whole point.
- **Synthesized, not sampled.** There is no audio file. Two tones only, one per class.
- **Throttled** to at most one tone every 1.5 seconds, so four sessions settling together give you
  one cue rather than a chord.
- **Silent under Do Not Disturb.** On macOS and Windows, Francois reads the OS's own Do Not Disturb
  state and drops the tone while it's on. If the state can't be read, the tone plays. Linux has no such
  check, so tones always play there.

If audio is unavailable, the banners carry on unaffected.

## Muting

Everything is on by default. Three entries in the command palette (`⌘K`) turn each part on or off, and
show its current state:

| Palette entry | Mutes |
| --- | --- |
| **Notifications: approvals, questions & tickets** | attention banners |
| **Notifications: turn finished** | turn-finished banners |
| **Sound: audio cues** | both tones |

While any of them is off, a **muted** chip appears in the app bar, so a silenced app never looks like an
idle one. Hover it to see what is silenced; click it to open the palette.
