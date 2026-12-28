---
feature_id: notify-me-when-a-cohorte-ticket-starts-waiting-f
title: Notify me when a Cohorte ticket starts waiting for me
status: shipped
branch: feat/notify-me-when-a-cohorte-ticket-starts-waiting-f
created: 2026-12-26
migrations: false
reviewed_base: b70230428134983159e28b63588783681bf60b5f
reviewed_digest: c38a8d8423e9c7d4
design_files: []
---

# Notify me when a Cohorte ticket starts waiting for me

Follows `specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list spec"), `specs/notifications.md` and
`specs/audio-cues.md`.

## 1. Goal & user story

A developer is often in another window when a Cohorte ticket stops for them. They get the banner and the sound they
already get for a blocked session, so that tickets restart sooner.

## 2. Scope

**In**

- A banner and a tone when a ticket starts waiting for the user, in any project, under the existing settings.
- The ticket's id and project travel with the banner, for the ticket that will handle the click.

**Out (non-goals)**

- **The ticket's criterion C3, a click on the banner opens the ticket: moved to FRAN-185
  (`open-the-ticket-or-session-when-i-click-its-noti`), not met here.** It needs Tauri 2.12 (§10). No click code is written or changed by this ticket, for tickets or for sessions.
- Any dependency update.
- Notifying while Francois is closed, or for running, merged or ready-to-merge tickets.
- A setting of its own for tickets, buttons on the banner, withdrawing a banner once the ticket is answered.
- Changing which tickets need the user, or how they are counted.

**Effect on the product**

- added: Get a notification and a sound when a Cohorte ticket starts waiting for you; muting approvals and questions mutes them too.

## 4. Data model

Nothing saved. What was already notified lives in memory: a restart begins again from the silent first read (FR-2).

## 5. CONTRACT

No new channel, command or error code. Three existing files are extended by the lead.

`contract/cohorte-tickets.ts`:

```ts
export interface CohorteProjectState {
  // …existing fields
  /** Which stream the project is read from. Only its change has a meaning: its tickets now come from
   *  another place (another folder, another account), so nothing in them "just happened". */
  source: number;
}
```

`contract/notifications.ts`:

```ts
import type { CohorteAsk, CohorteCheckpoint } from './cohorte-tickets';
import type { ProjectId, SessionId, SessionStatus } from './common';

export type NotifyTrigger =
  | { class: 'attention'; kind: 'approval'; sessionId: SessionId; toolName: string }
  | { class: 'attention'; kind: 'question'; sessionId: SessionId }
  | { class: 'attention'; kind: 'ticket'; projectId: ProjectId; ticketId: string; title: string;
      ask: CohorteAsk; checkpoint?: CohorteCheckpoint }
  | { class: 'turnDone'; kind: 'settle'; sessionId: SessionId; status: SettleStatus };

/** A ticket's title is cut to this many characters in a banner, `…` included. */
export const TICKET_TITLE_MAX = 80;

/** What a waiting ticket asks, in a banner. Cohorte's own reason is never included. */
export function ticketReason(ask: CohorteAsk, checkpoint?: CohorteCheckpoint): string;

/** `name`: the session's name, or the ticket's title, which this function cuts.
 *  Format unchanged: "<name> · <reason>". */
export function notificationBody(name: string, t: NotifyTrigger): string;
```

| `ask` | `ticketReason` |
|---|---|
| `validate` | `needs your validation` |
| `checkpoint` 1 | `checkpoint 1, the plan is ready` |
| `checkpoint` 2 | `checkpoint 2, needs your decision` |
| `checkpoint` 3 | `checkpoint 3, ready to ship` |
| `checkpoint`, no number | `waits at a checkpoint` |
| `question` | `needs an answer` |
| `lead` | `the lead waits for your reply` |
| `failed` | `failed` |
| `lost` | `lost, nobody is driving it` |

Example: `Export the invoices as CSV · checkpoint 1, the plan is ready`.

The label of the `attention` class becomes `approvals, questions & tickets` in `NOTIFY_CLASS_LABEL`, and
`approvals, questions & tickets notifications` in `MUTED_CHANNEL_LABEL` (`contract/audio-cues.ts`). Its storage key
does not change, so a user who muted it stays muted.

## 6. Functional requirements & surface tasks

- **FR-1 What notifies.** A ticket in the `needsYou` lane, whatever it asks: the same rows as the count, but for every
  project, whichever is selected. This is what sessions do.
- **FR-2 First read.** The first time a project is read (`read: 'ready'`), its waiting tickets are remembered and
  nothing fires. The same applies when its `source` changes, or when it comes back after leaving the snapshot.
- **FR-3 Starts waiting.** On a later snapshot, a waiting ticket fires when one of these is true:
  1. it was not waiting in the project's last ready state;
  2. its `ask` changed;
  3. its checkpoint number changed, both numbers known;
  4. it asks a question whose `waitingSince` is later than the remembered one, both known.

  A change of title, reason, key or order fires nothing. While the `ask` stays the same, a number or a date that goes
  missing does not erase the remembered one. A ticket that stops waiting is forgotten, so it fires again the next
  time it waits.
- **FR-4 Unread projects.** While a project is `loading` or `unavailable` with the same `source`, its memory is kept.
  When it is read again, only what began waiting meanwhile fires. A snapshot with `planned: false` is ignored.
- **FR-5 Same rules as a blocked session.** Class `attention`: the same toggle, the same tone, 1.5 s between two tones,
  no tone in Do Not Disturb (the system itself holds the banner), and no focus gate. A muted ticket is still
  remembered: turning notifications back on does not replay it.
- **FR-6 One banner per ticket.** Several tickets that start waiting together give one banner each and one tone.
- **FR-7 What the banner carries.** `extra: { projectId, ticketId }`, as a session's banner carries its `sessionId`. A
  ticket never becomes `lastNotifiedSessionId`. Nothing reads these two fields yet.

### core

- `src-tauri/src/cohorte/mod.rs`: `CohorteProjectState.source`, the group's existing `id`.
- Tests: `source` is stable across reads and when a group's members change; it differs after a project moves to
  another folder, whether or not that folder already had a stream, and after a group is removed and made again; serde
  shape of the event.

### frontend

- `src/features/notifications/ticket-trigger.ts`: a pure `deriveTicketTriggers(snapshot, state)` for FR-1…FR-4.
  `trigger.ts` gains `consumeCohorteSnapshot`, which sends its results to the existing sinks.
- `src/app/cohorte-notifications.ts`: one subscription to `useCohorteStore`, installed in `App.tsx` after the sinks and
  before `initCohorteFeed()`. No new listener on `francois://cohorte/event`. It lives in `src/app` because `src/lib`
  may not import a feature.
- `notifications.ts`: the ticket's title as the name, FR-7. `handleNotificationAction` is not touched.
- The palette command uses the new label; the muted chip takes it from the contract.
- `src/demo/cohorte-fixtures.ts`: `source` on each project.
- Tests: each rule of FR-2, FR-3 and FR-4, two projects at once, a project gone and back, `source` changed; muted then
  unmuted; one tone for a burst; every row of the reason table, the title cut; the `extra` of a ticket's banner; the
  existing session notification tests unchanged.

### packaging

- Nothing.

### docs (lead)

- `docs/guide/notifications.md`, `docs/guide/command-palette.md`: tickets and the new label. They promise no click for
  a ticket.
- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

No screen, component or colour is added, so there is no frame. The words are in §5. The banner is the system's own.

## 9. Acceptance criteria / DoD

- [x] C1 — A ticket that starts waiting gives one banner and one tone, whichever project is selected and with or without Francois in front
- [ ] C1 — Seen for real: a ticket that starts waiting shows the system's banner · runtime
- [x] C2 — With *approvals, questions & tickets* off there is no banner; with sounds off, or in Do Not Disturb, no tone
- [x] C2 — A user who had muted approvals and questions before this version gets no ticket banner
- [x] C4 — A ticket still waiting for the same thing fires nothing: new snapshot, new title or reason, project unreadable then back
- [x] C4 — A ticket that asks something else, or waits again after it ran, notifies again
- [x] C5 — Tickets already waiting at the first read are counted and fire nothing; the same after *Read them with* or another *Cohorte folder*
- [x] Running, ready-to-merge, done and unknown tickets never notify
- [x] No text of Cohorte's reason or question appears in a banner
- [x] The banner of a ticket carries its project and its id; no dependency and no click code changes
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] User-facing copy in English

C3 (a click opens the ticket) has no line here on purpose: it is moved to FRAN-185, not met.

## 10. Assumptions & open questions

**Decided for the developer, 2026-12-26** (by the session they delegated this epic's decisions to)

- C3 is moved to FRAN-185 (`open-the-ticket-or-session-when-i-click-its-noti`), together with the Tauri update. Each merge to `main` releases the app, and nobody can
  check an installed build during this run.
- Every counted ticket notifies, one to validate included, even when the user has just written it.

**Read on 2026-12-26, for FRAN-185**

- `tauri-plugin-notification` 2.3.3, the version in use, drops the result of a banner on desktop and has no listener
  command: `onAction` never fires, for sessions either. Its changelog says desktop clicks arrive in 2.6.0, which
  requires Tauri 2.12 (2.11.5 here) and Rust 1.90.
- The newer version sends `{ actionId, inputValue, notification }`, no longer the banner's options directly, so the
  existing session handler must change too.

**Assumptions**

- A title is shown in a banner, as a session's name is; Cohorte's reason is not, as for a session's command.
- If a question is answered and another one asked between two reads with no date, the second one gives no banner.
- What only Windows can prove is proven by the pull request's checks. No step of the build commits, pushes or starts a
  workflow.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation
