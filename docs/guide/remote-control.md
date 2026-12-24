# Remote control & cloud sessions

Two features connect Francois to Claude Code on the web and on your phone, in opposite directions:

- **Remote control** keeps a session in Francois and lets you continue it from another device.
- **Adopting a cloud session** brings a session you started on claude.ai or your phone into Francois.

## Remote control

Francois hosts Claude Code's own Remote Control for a session. It starts an interactive
`claude --remote-control` process and shows you the `claude.ai/code` link it registers. The host resumes
the session's existing thread, so what is already in the transcript is there on the other device, and
what you add from either side continues the same conversation.

Francois is only the host: it cannot drive a session running somewhere else.

### Starting it

Remote control is switched on per session. Click the **rc** chip in the session header, under the session
name. Its dot shows the state:

| State | Meaning |
| --- | --- |
| **off** | No host is running for this session. |
| **connecting** | The host is registering with claude.ai. |
| **active** | The link is ready. The chip also shows a short handle, to tell two remote sessions apart. |
| **failed** | The host did not start. The popover gives the reason. |

Once it is active, click the chip for the full link, then **copy url** and open it on the other device.
There is no QR code. **stop** ends the remote session.

Everything keeps working locally meanwhile: transcript, changes and terminal.

### When it fails

- **Claude Code hasn't been told it may run here.** If the folder isn't trusted, or the project declares
  MCP servers you haven't approved, Francois says so before starting anything. **approve & start** records
  the approval and starts the host in one click. To decide server by server, use the
  [MCP servers view](/guide/agents-mcp-skills#mcp-servers).
- **No link was published.** Francois gives up after two minutes, or as soon as the host exits.
  **retry** starts a new host.

### How long it lasts

A remote session lives as long as its host. Quitting Francois stops every host, and nothing is restored
at the next launch: start remote control again when you need it.

### Other providers

Remote Control is an Anthropic service, so the chip is unavailable for Grok, Gemini and
OpenAI-compatible sessions. A connected **Codex** session uses Codex's own remote control instead: the
chip gives you a pairing code, with its expiry time, to enter in your Codex remote client.

## Adopting a cloud session

Click the cloud button at the top of the roster, or run **⌘K → Adopt cloud session**. Then:

1. Pick the **Claude account** the session belongs to.
2. Paste its `claude.ai/code` link or session id, or pick it from the list. If the list can't be loaded,
   pasting still works.
3. Choose where it lands:
   - **New worktree** (the default) — a fresh worktree on the cloud session's own branch.
   - **This project's checkout** — stashes your uncommitted changes and checks the branch out there. You
     have to confirm this one.
4. Choose the project. Francois selects it for you when the repository matches one you registered.
5. Click **Adopt**.

The dialog follows each step. You can close it: the adoption carries on in the background and the session
appears in the roster when it is ready. From then on it is an ordinary local session, with the cloud
conversation as its history and a **cloud** chip to recall where it came from.

::: warning Adoption is one-way
After adopting, the session lives in Francois. Work you do here does not go back to claude.ai. To keep
working from your phone, turn on remote control for the adopted session.
:::
