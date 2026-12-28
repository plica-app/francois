---
feature_id: show-waiting-cohorte-tickets-in-needs-you-of-the
title: Show waiting Cohorte tickets in Needs you of the sessions list
status: shipped
branch: feat/show-waiting-cohorte-tickets-in-needs-you-of-the
created: 2026-12-26
migrations: false
reviewed_base: b70230428134983159e28b63588783681bf60b5f
reviewed_digest: 18fc74c11b8a2c32
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-47688
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-55139
---

# Show waiting Cohorte tickets in Needs you of the sessions list

Amends `sessions-sidebar` (*Live roster*, FRAN-63). Builds on `see-my-cohorte-tickets-and-how-many-wait-for-me`.

## 1. Goal & user story

A developer watches the sessions list to know what is blocked on them. A Cohorte ticket that waits for them is
missing from it, so they check two places. Waiting tickets join the *Needs you* group, recognisable as tickets, and
choosing one opens the Cohorte view on it.

## 2. Scope

**In:** ticket rows in *Needs you* of the full sessions list; the group's count and the fleet pulse's *needs you*
figure; the mouse, the keyboard cursor and the `/` filter on these rows; the list's empty states.

**Out (non-goals)**

- Answering a ticket from the list: no button on the row.
- Tickets that do not wait for the developer: running, ready to merge, backlog, done, unknown.
- The folded rail (`SessionRail`): no ticket tile. The app bar's count covers it.
- A cap or an "N more" row: every waiting ticket is drawn.
- A context menu, bulk picking, an entry animation, notifications, the Overview screen and its count.
- Any change to the core, the contract, or which tickets count as waiting.

**Effect on the product**

- added: See the Cohorte tickets that wait for you in the Needs you group of the sessions list, next to the sessions that do, and open one from there.

## 4. Data model & migrations

None. Nothing is saved.

## 5. CONTRACT

**No change.** The rows come from the `CohorteSnapshot` that `useCohorteStore` already holds
(`contract/cohorte-tickets.ts`): `lane`, `ask`, `checkpoint`, `detail`, `title`, `key`, `projectId`, `waitingSince`.
No new request, event, type or error code. No contract file to write.

## 6. Functional requirements & surface tasks

- **FR-1 Which tickets.** The `needsYou` tickets of the projects in scope, without those of a project whose read is
  `unavailable`: exactly the tickets the app bar counts. One function derives both, so they cannot disagree. A
  missing or unplanned snapshot gives none.
- **FR-2 Scope.** No project selected: every project. One selected: only its own tickets.
- **FR-3 Place.** In *Needs you*, after the sessions, in the core's order (longest wait first). The group exists when
  it holds only tickets, and stays first. When the band is split into project-group tiers, a ticket goes in its
  project's tier, after that tier's sessions; tickets count when deciding whether there is more than one tier.
- **FR-4 Count.** The group's figure, a tier's figure and the pulse's *needs you* figure and width include the
  tickets. The *Sessions* title's tooltip still counts sessions only.
- **FR-5 Row.** The project tile with the state glyph of the ask, the title, how long it has waited (nothing when
  Cohorte does not say), then the line of FR-6. Tooltip: title, `key` else `id`, project name.
- **FR-6 Wording.** `<detail>` is added after ` · ` when there is one, except where marked *fixed*.

  | Ask | Line | Tone |
  |---|---|---|
  | validate | `Cohorte · to validate` | attention |
  | checkpoint 1 | `Cohorte · the plan is ready for you` (fixed) | attention |
  | checkpoint 2 | `Cohorte · checkpoint 2` | attention |
  | checkpoint 3 | `Cohorte · ready to ship` (fixed) | attention |
  | checkpoint, number unknown | `Cohorte · checkpoint` | attention |
  | question | `Cohorte · asks a question` | attention |
  | lead | `Cohorte · the lead waits for your reply` | attention |
  | failed | `Cohorte · failed` | danger |
  | lost | `Cohorte · lost, nobody is driving it` | danger |
  | absent | `Cohorte · waits for you` | attention |

- **FR-7 Open.** A click, or Enter on the cursor's row, chooses the ticket and shows the Cohorte view. It never
  changes the active session, the panes or the project scope. Enter moves the focus to the main pane, as for a session.
- **FR-8 Open row.** While the Cohorte view is up, the row of the chosen ticket takes the selected fill.
- **FR-9 Keyboard.** `↑`/`↓` walk ticket rows in painted order. When the row under the cursor leaves, the cursor
  follows the existing rule. A folded band or tier hides its tickets from the cursor.
- **FR-10 Filter.** `/` keeps the tickets whose title, `key` or `id` contains the text, ignoring case. The counts of
  FR-4 follow it, as they do for sessions.
- **FR-11 Empty states.** No session but a waiting ticket in scope: the list is drawn, not *no sessions yet* nor the
  project's empty message. A filter that leaves neither: *no matches*. Before the sessions are loaded, and when
  loading them failed, nothing changes.
- **FR-12 Bulk actions.** Ctrl/Cmd/Shift-click on a ticket row opens it like a plain click; a range picked across it
  holds sessions only. Right-click opens no menu.
- **FR-13 Leaving.** A ticket that no longer waits loses its row with the next snapshot, with no action here.

### frontend

- `src/lib/cohorte-rows.ts` (new, pure), so that `sessions` gains no import from `cohorte`: `ticketsInScope(snapshot,
  activeProjectId)`, `waitingTickets(snapshot, activeProjectId)`, and `isTicket`, `rowName`, `rowStateKind`, `rowTone`
  with their tables, **moved** from `cohorte-list.ts` with their tests. `cohorteList` builds on `ticketsInScope`;
  every importer is updated, with no re-export.
- `src/features/sessions/roster-tickets.ts` (new, pure): the row's line (FR-6), its tooltip, its cursor id
  (`cohorte:<projectId>/<id>`, a prefix no session id carries), the filter (FR-10), and `withWaitingTickets(nodes,
  tickets)`, which adds them to the *Needs you* node or creates it first.
- `state-groups.ts`: an optional `tickets` on `RosterStateNode` and `RosterList`; `RosterCursorRow.ticket`;
  `listCursorRows` walks the tickets after the sessions. A list without tickets behaves as today.
- `group-tier.ts`: `RosterGroupTier.tickets`; `groupTiersOf` places tickets by their project's group. Sessions and
  tickets share one group lookup.
- `fleet-pulse.ts`: the *needs you* segment adds the tickets given to it.
- `TicketRosterRow.tsx` (new): FR-5 to FR-8 and FR-12, with the existing `roster-row` classes, `ProjectTile` and
  `AttentionNote` (`question` for attention, `danger` for danger). New CSS only if a class is missing.
- `StateRosterBody.tsx`: draws a list's tickets after its sessions; a tier's count includes them.
- `RosterGate.tsx`: FR-11, its choice extracted as a pure, tested function.
- `Sidebar.tsx`: reads the snapshot, attaches the tickets after `placeOrchestratorChildren` (which drops emptied
  bands) and before `withGroupTiers`, and wires FR-7. The file stays under 1000 lines.
- Tests first, for: every row of FR-6; scope, unavailable project, unplanned snapshot; `waitingTickets` against
  `cohorteList().waiting`; a group with tickets only; order after sessions; tiers (a ticket alone in a second group
  makes two tiers); counts and pulse; cursor order, folded band and tier; filter; the empty states; each other lane
  gives no row; a ticket gone from the next snapshot gives no row.
- The demo fleet already holds every ask: no fixture to add. Documentation screenshots are not regenerated.

### core

- Nothing.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: one feature-map row, and one sentence in *Live roster* saying that waiting tickets sit after the
  sessions in *Needs you*.

## 8. Design brief

> full brief: specs/design/show-waiting-cohorte-tickets-in-needs-you-of-the.md

Frame 96 `516:47688` and its light twin L96 `516:55139`, both opened at framing.

- The row is the roster's *Needs you* card (`Roster Live / Row`): attention tint, tile with the state glyph on its
  corner, title on one line, time on the right in mono, then the line behind the 2px violet rule, two lines at most.
  The word *Cohorte* at the start of that line is what says "ticket".
- *Failed* and *lost*, which the frame does not draw, follow the list's rule for a failed session: danger tint and a
  one-line danger text.
- The frame's *the build asks a question* reads *asks a question*: the list does not know which step asks.
- No button on the row. The sentence under the frame's rows is a note, not copy.
- States: no ticket waiting ⇒ the list is exactly today's. There is no loading or error state for tickets here; the
  Cohorte view owns them.
- Holds in both themes, at 720px wide and at the list's 180px minimum: the title is cut first, the time stays.

## 9. Acceptance criteria / DoD

- [x] C1 — Each ticket that waits for the developer has a row in *Needs you*, after the sessions, whose second line starts with *Cohorte* and says what it asks
- [x] C1 — A waiting ticket shows even when there is no session at all, or none in the selected project
- [x] C1 — The group's count and the pulse's *needs you* figure include the tickets
- [x] C2 — A click or Enter on the row opens the Cohorte view on that ticket, and the active session does not change
- [ ] C2 — In the demo app, choosing a ticket row shows that ticket beside the Cohorte list · runtime
- [x] C3 — A ticket that no longer waits in the next snapshot has no row, and the counts follow
- [ ] C3 — Against the installed Cohorte, answering a ticket makes its row leave without reopening anything · runtime
- [x] C4 — With one project selected, only its waiting tickets show; with none, those of every project
- [x] C5 — A ticket that is running, ready to merge, in the backlog, done or unknown has no row
- [x] The number of ticket rows equals the app bar's Cohorte count for the same scope, with no filter typed
- [x] The arrow keys walk ticket rows in painted order, and `/` filters them
- [x] With no waiting ticket, the list, its order and its counts are unchanged; the existing roster tests pass
- [x] The contract is unchanged; the surface's tests (TDD) are green
- [x] `npm run quality` and `npm test` green, with no new import between features
- [x] The demo webview starts and serves the screen · runtime: smoke
- [ ] The rows match frames 96 and L96, apart from the differences named in §8, and hold at 720px wide · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided for the developer, 2026-12-26** (by their Claude session, to which they delegated this epic's decisions)

- Every waiting ticket is drawn, sessions first, then tickets. No cap.
- The folded rail shows no ticket.

**Assumptions**

- "Waits for me" means what the Cohorte view calls *Needs you*, tickets to validate, failed and lost included.
- When a project's Cohorte tickets cannot be read, its rows leave the list, as they leave the app bar's count; the
  Cohorte view says why.
- A session working on a ticket and that ticket can both wait: both rows show, because they ask different things.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-26 · review 1

- 2026-12-26 — 1 finding, all fixed (FR-11: `gatedTickets` in `roster-gate.ts` keeps waiting tickets out of the pulse and cursor rows while sessions load or fail to load).
