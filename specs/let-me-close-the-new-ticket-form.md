---
feature_id: let-me-close-the-new-ticket-form
title: Let me close the New ticket form
status: in-review
branch: feat/let-me-close-the-new-ticket-form
created: 2026-12-29
migrations: false
reviewed_base: c6c3e8635b93fbb869adf15ab8d1c168e609acc4
reviewed_digest: 7d7617e4cc3765ad
design_files: []
---

# Let me close the New ticket form

Amends `specs/write-a-new-ticket-with-the-product-owner-from-t.md` ("the form spec"), FR-5 and §8.

## 1. Goal & user story

In the Cohorte view, a user who opened *New ticket* by mistake closes it with one key or one click, and is back where
they were: same ticket, same conversation or same epic, focus in the list, nothing typed lost.

## 2. Scope

**In**

- A *Close* button on the form, at every width. Escape closes the form while nothing is typed.
- What was in the panel before the form comes back when it closes: a ticket, a conversation, an epic, or the empty panel.

**Out (non-goals)**

- Closing a ticket, a conversation or an epic page. Their *Back to tickets* does not change.
- A confirmation, a *Discard* action, or keeping the text after Francois quits.
- Any change to what is sent, to the core or to the contract.

**Effect on the product**

- added: Close the New ticket form of the Cohorte view with a button, or with Escape while nothing is typed; what you were looking at comes back and your text is kept.

## 4. Data model & migrations

None. The text already lives in memory (`cohorteStore.newTicket`) and stays there.

## 5. CONTRACT

No change in `contract/`: no channel, no payload type. The frontend's own interface:

```ts
// src/lib/cohorteStore.ts
/** Opens the form OVER the current choice: `chosen`, `talk`, `detail`, `failures` and `terminals` stay. */
export function openNewTicket(): void;
/** Closes it. The draft is not touched. No-op while the form is not open. */
export function closeNewTicket(): void;
```

State rules, which replace "a ticket, a conversation and the form exclude each other":

| Event | Result |
|---|---|
| `openNewTicket` | `composing: true`, `atList: false`, `confirming: false`. The choice underneath stays, an epic included |
| `closeNewTicket` | `composing: false`, `atList: true`, and `reveal`, `focusPanel`, `refocus`, `focusShell` reset, so that nothing but the list takes the focus |
| a ticket, conversation or epic is chosen, even the one underneath | the form closes, that choice is shown (`atList: false`). The draft stays |
| the need just sent is reported while the form is open | as today: that conversation is chosen, the form closes |
| the conversation underneath is filed while the form is open | its ticket takes its place underneath. **The form stays open**, its text and focus untouched |

A ticket and a conversation still exclude each other, and an epic excludes both.

## 6. Functional requirements & surface tasks

- **FR-1 Close button (C1).** On the title's line, at the right: *Close*, `Button` ghost, `sm`. Drawn at every width and
  in every state of the form, blocked project, sending and waiting included. It replaces *Back to tickets* in the form:
  one button, one meaning.
- **FR-2 Escape (C2, C4).** A bare Escape closes the form while its field is empty: `need` blank (spaces and line breaks
  only count as empty), or no field drawn (the selected project is blocked). A project chosen without text does not count
  as typed. With text, Escape does nothing at all: no close, no blur, the text stays.
- **FR-3 When Escape is someone else's.** It is ignored when already handled (`defaultPrevented`), with a modifier, during
  an IME composition, under the palette, a modal or Settings, and when the focus is in a text field, a terminal, a dialog,
  a menu or a listbox **outside** the form. The form's own field and radios do not block it.
- **FR-4 The hint.** *Close* carries the `Esc` keycap only while Escape would close the form (FR-2).
- **FR-5 Text kept (C3).** Closing never touches the draft: words, chosen project, status, failure. Reopening shows them.
  Closing while a need is being sent or awaited cancels nothing. When it is reported, the draft goes and the user stays
  where they are, as today.
- **FR-6 What comes back (C5).** The panel shows what was underneath, with its last read at once, then read again if its
  project moved. If it has left the list or the project in view meanwhile, the empty panel, as today.
- **FR-7 Focus (C5).** To the row of what came back. No row on screen (nothing was chosen, or its group is folded): to the
  list itself.
- **FR-8 Under 760px**, where the list and the panel replace each other: closing shows **the list**, with the row of what
  was underneath marked and focused. One ⏎ opens it again.
- **FR-9 Rows while the form is open.** No row is marked as chosen, in the view or in the sessions list, as today.

### frontend

- `src/lib/cohorteStore.ts`: §5. `chooseTicket` and `chooseTalk` on the choice already underneath also set
  `composing: false`.
- `src/lib/cohorteEpicStore.ts`: the form opening no longer drops the epic. When the form closes by `closeNewTicket`, the
  epic underneath gets `atList: true`. `chooseEpic` on the epic underneath closes the form.
- `src/lib/cohorte-talks.ts`: `settleFiled` keeps the form open (§5, last row).
- `src/features/cohorte/cohorte-panel.ts` (new, pure): from both stores' choices, the groups and `composing`, which panel
  is shown (`form` · `talk` · `ticket` · `epic` · `none`), whether it takes the narrow screen, and whether the list holds
  the focus. Each store's `atList` is read only for what that store shows. While the form is open the list never takes the
  focus.
- `src/features/cohorte/CohorteView.tsx`: uses it, marks no row under the form, and focuses the row, else the list region.
- `src/features/cohorte/cohorte-talk.ts`: `escapeClosesForm(...)`, pure (FR-2, FR-3).
- `src/features/cohorte/CohorteNewTicket.tsx`, `cohorte-talk.css`: the title line, the button, the hint, one window
  `keydown` listener in the **bubble** phase, removed on unmount. Not `useDismiss`: it captures, and would take Escape from
  the palette and the modals. Overlays: `isPaletteOpen` and `isOverlayOpen` (`src/app/panel-keys.ts`).
- `src/features/sessions/Sidebar.tsx`: no open Cohorte row while `composing`.
- Tests first (vitest, no DOM):
  - store: open then close over a ticket, a conversation, an epic, nothing; the detail, a failure and an ended terminal
    survive; the draft survives in each status; choosing the same or another item closes the form; close when not open;
  - `settleFiled` with the form open; a sent need reported after the form was closed;
  - `cohorte-panel.ts`: each panel, narrow and focus outcome, an epic whose `atList` was already true when the form opens;
  - `escapeClosesForm`: empty, blank, typed, blocked project, project only, sending, each case of FR-3.
  - Existing tests that assert the old exclusion are rewritten to §5, not deleted.

### core

- Nothing.

### packaging

- Nothing.

## 8. Design brief

No frame draws this form (`specs/design/write-a-new-ticket-with-the-product-owner-from-t.md`, "Not drawn in any frame"), so
this section is the source. Standalone brief: `specs/design/let-me-close-the-new-ticket-form.md`.

- **Screen:** the form in the Cohorte panel. Title line: *New ticket* at the left, *Close* at the right, same baseline.
- **Words:** *Close*, keycap `Esc`. Nothing else is added.
- **States:** empty (`Close Esc`) · typed, sending, waiting (`Close`) · blocked project (`Close Esc`).
- **Responsive:** the same line at every width. Under 760px there is no *Back to tickets* above it.
- **Tab order:** *Close* comes first, then the project, the field, *Send*. Opening the form still focuses the project list
  or the field, not *Close*. When neither can take the focus, *Close* does.

## 9. Acceptance criteria / DoD

- [x] C1 — *Close* is drawn in every state of the form and at every width, and closes it
- [ ] C1 — It is visible at 1280 and at 720px, in both themes · runtime
- [x] C2 — With an empty field, Escape closes the form, wherever the focus is in the view
- [x] C3 — Text typed, form closed with the button, form reopened: the text and the chosen project are there
- [x] C4 — With text typed, Escape changes nothing
- [x] C5 — After closing, the ticket, conversation or epic of before is back, or the empty panel if there was none
- [ ] C5 — The focus is on its row, or on the list when it has none on screen · runtime
- [ ] Under 760px, closing shows the list with that row marked and focused · runtime
- [x] Escape under the palette, a modal or Settings closes only that, never the form behind
- [x] A conversation filed under the open form does not close it
- [x] No contract, core or packaging file changes; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo app starts and serves the view · runtime: smoke
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Approved by the developer with the plan at CP1 (2026-12-29)**

- Under 760px, closing lands on the list, not on the ticket's page (FR-8): C5 asks for both the ticket and the focus in the
  list, and only one of them fits there.
- *Close* replaces *Back to tickets* in the form (FR-1).

**Assumptions**

- An epic comes back too: the ticket names tickets and conversations, but an epic page sits in the same panel.
- Spaces alone, or a project chosen without text, count as empty for Escape. Nothing is lost: the draft is kept anyway.
- With text typed, Escape gives no message. The missing `Esc` hint on *Close* is the only sign.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### Round 1 — 2026-12-29

- 2026-12-29 — 3 findings, all fixed

### Round 2 — 2026-12-29

- 2026-12-29 — 1 finding, all fixed (`listenEscape` in `src/lib/take-escape.ts`, used by both roster listeners)

### Round 3 — 2026-12-29 (merge of origin/main)

- 2026-12-29 — 1 merge conflict, fixed (`CohorteNewTicket.tsx` imports: `newTicketProjects` from main, `closeNewTicket` from this branch)
