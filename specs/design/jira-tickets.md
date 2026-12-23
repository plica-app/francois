# DESIGN BRIEF — Jira tickets (`jira-tickets`)

**Goal:** pick up a Jira ticket and let it be the session's identity — name, branch, worktree,
brief — then hand it back.

**Design system:** Graphite & Signal (Figma `YEY4c6AiWq1bKYuaju9qdV`, page `124:2`). Read on
2026-12-10 through the Figma MCP (screenshots + variables of the frames below). The frames are
authoritative except where §Corrections says otherwise. Compose from `src/ui/` (Button, Chip,
Switch, Tab, Tag, Modal, ListRow, StatusDot, PanelHeader); no new primitive unless two features
need it. Desktop only, minimum window 720px.

| # | Frame | Dark | Light |
|---|---|---|---|
| note | Jira tickets — 63 → 66 | `338:32120` | — |
| 63 | Pick up a ticket | `338:32123` | `343:33101` |
| 64 | Session working a ticket | `338:32256` | `343:33251` |
| 65 | Hand back | `342:32800` | `343:33464` |
| 66 | Settings / Jira | `338:32331` | `343:33728` |

**Several accounts (FRAN-94):** frames 75–79 amend 63–66 — see
`specs/design/jira-multi-account.md`.

Light twins sit at x + 6800. 64–65 are schematic outside the new parts: the roster's filter
chips and footer strip, the panel's Context tab and its Review / Create PR footer are unchanged
from `01` and omitted there.

## The one rule: colour = state only

Jira's own colours, lozenges, avatars and type icons are **never** rendered. Issue type
(*Bug*, *Story*, *Task*), status (*To Do*, *In Progress*) and priority are **neutral text**
(`--text-muted`, status in Geist Mono). Colour belongs to the *session's* state, as everywhere:
cyan `--state-running` = live, violet `--state-attention` = waiting on you,
green = done, red = failed/danger, blue `--state-info` = modified files. One ivory
`--action-primary` per view (**Start work on <KEY>**, **Hand back <KEY>**). A session's running
status line inside the picker (*worker-max-attempts · running 12m*) uses its state colour.

## Components (local to this feature)

- **`Jira / Ticket key`** (`338:32107`, 61×20): the key in Geist Mono 11/14, `--text-primary`, on
  `--bg-raised`, 1px `--line-default` border, radius 4 (`radius/4`), padding 3×7. Neutral in
  every state; never coloured by type or status. Used in: picker rows, detail header, roster
  rows, session header, Ticket tab, Hand back title. Lives in
  `src/features/jira/TicketKey.tsx`; moves to `src/ui/` only if a second feature needs it.
- **`Jira / Ticket row`** (`338:32109`, 400×83): line 1 = Ticket key + type (`--text-muted`) +
  status right-aligned (Geist Mono, `--text-muted`); line 2 = summary (`--text-secondary`,
  ellipsed); line 3 = `Sprint 42 · 3 pts · orbit` (`--text-muted`) or the working session's
  status line. Spacing tokens `space/2…16`, separators `--line-subtle`. States: default, hover
  (`--bg-raised`), selected (`--bg-selected`), keyboard cursor (focus ring).

## Screens

### 63 · New task — From a ticket (`jira-tickets` FR-22–FR-24)

- Header: **New task** + segment `From a ticket · Blank task · Orchestrator` (§Corrections 1) +
  right: plug icon `Jira · <site>` (`--text-muted`) + close.
- Left pane (400px): filter box (*Filter by key or words*, client-side), the ticket rows, the
  JQL in mono at the bottom (`--text-muted`, read-only). Loading = skeleton rows after 300ms;
  empty = *No tickets match your query* + JQL + **Edit in Settings**; error = *Couldn't reach
  <site>* + **Retry**; > 50 = *Showing 50 of N — narrow the query in Settings*.
- Right pane: `KEY · Bug · High · reported by Léa M. · 2 d ago` + **Open in Jira ↗**; summary
  (Geist 16/600); **BRIEF — THE SESSION'S FIRST MESSAGE** + **Edit** (block on `--bg-card`:
  description, *Acceptance criteria* numbered, then comments); the provenance line; three
  fields — **Project** (read-only line), **Branch, in a dedicated worktree** (mono input),
  **Model** (chip); the mapping/name line, whose session name is inline-editable (the short
  name, e.g. `oauth-state-retry`; the branch's slug follows it); **WHEN WORK STARTS — WRITES TO JIRA** with the single
  switch row *Move ORB-412 to In Progress* / `To Do → In Progress` (disabled with the reason
  when the workflow lacks the status).
- Footer: *Nothing is written to Jira until you start.* · Cancel · **Start work on <KEY> ⌘⏎**.

### 64 · Session working a ticket (`jira-tickets` FR-25–FR-29b)

- **Roster**: ticket rows lead with the key chip, then summary, elapsed right; second line
  `<session> · <activity>`. A second session on the same ticket nests under it with the 1px rail
  (same as orchestrator children), only within one state band. No-ticket rows: `<name>` /
  *No ticket · …*. Footer: **+ Pick up a ticket** with the last list count (*6 for you*) in mono.
- **Header**: key chip · session name · state pill (its clock = the ticket's active time, e.g.
  *Done · 1 h 05 active* in 65); second line `⑂ <branch> / worktree`.
- **Roster second lines** of settled ticket rows: *Handed back · In Review · PR #128*, or
  *<session> · 3 / 3 criteria · ready to hand back*, else the usual activity.
- **Transcript**: the first user message renders as the **BRIEF · <KEY>** block (label in
  Geist Mono caps `--text-muted`, time right).
- **Ticket tab** (first panel tab, only for ticket sessions): key chip · type · status `↗`;
  summary; **ACCEPTANCE CRITERIA `n / m`** — each criterion a card with a checkbox (green check
  when ticked by you), the proposal underneath in mono (`--state-info` for file refs, session
  name in its state colour) and **Tick**; the line *Proposed by the sessions from what they
  changed and ran — tick what you agree with.*; **LINKED** (branch, Pull request, sessions,
  **+ Add a session to <KEY>**); **FROM JIRA · N COMMENTS** *read-only*; footer **Hand back
  <KEY>…** (ghost; ivory once `n == m`) + *Suggested once every criterion is ticked.*

### 65 · Hand back (`jira-tickets` FR-30–FR-38)

Modal **Hand back** + key chip. Summary + `✓ 3 / 3 criteria met · 2 sessions · 4 commits · 6
files +97 −31`. Four switch cards in fixed order: *Open a pull request on GitHub* (`branch →
main`, the PR title/description preview in mono; GitLab says *merge request*); *Move <KEY> to In
Review* (`In Progress → In Review · the PR link is added to the ticket`); *Comment on <KEY>*
(*Previewed below; posted as you, not as a bot* + editable textarea, *Written by the session
from its own transcript — edit freely.*, *Drafting…* while waiting); *Log 1 h 05 on <KEY>* (*From
the sessions' active time · off by default*, duration editable). Footer: *Each line is one
write. Nothing posts until you click.* · Cancel · **Hand back <KEY>**. After the click each card
shows its own outcome (done ✓ green · skipped + reason, neutral · failed + error red + **Retry**),
then **Done**.

### 66 · Settings › App › Jira (`jira-tickets` FR-6–FR-12)

Breadcrumb `App / Jira`, title, site in mono. Sections: **CONNECTION** (plug icon green when
connected; *Connected as <name>* + transport line per `specs/research/jira-transport.md`; Test ·
Disconnect-hint); **PROJECTS ↔ REPOSITORIES** (table: Jira project key chip + name · Francois
project + root in mono · base branch · `⋯`; **+ Map a Jira project**); **WHAT "PICK UP A
TICKET" LISTS** (JQL in mono + result count); **BRANCH AND SESSION NAMES** (two mono inputs with
`→` previews); **ACCEPTANCE CRITERIA** (section heading or custom field — not drawn in 66, same
field style); **WHAT FRANCOIS MAY WRITE TO JIRA** (the four switch rows, the two status names
editable inline). Footer: *Edits save when you leave a field. Ticket text is sent to the model
only for the sessions you start.*

## Corrections to the mocks

1. **Segments (63)**: the header is `From a ticket · Blank task · Orchestrator` — the mocks
   predate the orchestrator segment; *Blank task* is today's *Session*.
2. **One query (63)**: drop the *Assigned to me / Open sprint / Recently viewed* tabs; the
   filter box is client-side only.
3. **Four writes (63)**: drop *Assign it to me* (reassigning is a non-goal) and *Comment the
   branch name on the ticket* (a fifth write). Start shows one switch.
4. **Criteria (64)**: *Ticked from what the sessions changed and ran* → criteria are ticked by
   the user; the session's evidence is a **proposal** with **Tick** (epic decision 3).
5. **Branch type (63)**: a Bug's branch is `fix/…`, not `feat/…` (`{type}` rule).
6. **Connection (66)**: *API token in the OS keychain* → *saved for this user on this machine*:
   REST v3 + an API token kept in a user-only file, no keychain (`jira-tickets` FR-3b, FR-6b;
   FRAN-29 L8).
10. **Status names (65/66)**: *In Progress / In Review / Acceptance* are the mock site's names.
   Settings lists each workflow's own names (e.g. *À faire*, *En cours*) and leaves a write
   disabled (*pick a status*) when no unambiguous preselection exists.
11. **Disconnect (66)**: turns the integration off in Francois (it holds no credential) and shows
   **Reconnect** plus how to sign out of the transport.

## Notes / constraints

- Copy in English; font weight ≤ 600; every control keyboard-reachable; `⌘⏎` = the modal's
  primary.
- Light theme: every surface uses tokens only; the light twins confirm no extra colour.
