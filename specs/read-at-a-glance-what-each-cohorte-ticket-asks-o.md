---
feature_id: read-at-a-glance-what-each-cohorte-ticket-asks-o
title: Read at a glance what each Cohorte ticket asks of me
status: shipped
branch: feat/read-at-a-glance-what-each-cohorte-ticket-asks-o
created: 2026-12-24
migrations: false
reviewed_base: 9d6730856961e6940a2a12b4beae7a5b73a1a6f8
reviewed_digest: dd1f71d1fa86200e
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=505-64440
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=509-65022
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=508-64829
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=513-47298
---

# Read at a glance what each Cohorte ticket asks of me

Ticket: FRAN-143 (epic FRAN-132). Amends `see-my-cohorte-tickets-and-how-many-wait-for-me` (FRAN-133).

## 1. Goal & user story

A developer looking at the Cohorte list wants to pick which ticket to open first without opening each one. Each
line must say which checkpoint waits and for what, name the ticket by its short tracker key, and not repeat its
group's name.

## 2. Scope

**In:** the second line of a row in the Cohorte list, and the two facts the core must send for it.

**Out (non-goals):** the ticket's detail panel, the running count and cost in the header, the *New ticket* button;
the other texts of frame 85 that no criterion asks for (*from Claire*, *review · round 1*, *checks green*, *Build
asks a question*, costs); lanes, order and count, which do not change; the folding of the lanes.

**Effect on the product**

- changed: See, on each Cohorte ticket that waits at a checkpoint, which checkpoint it is and what it waits for: the plan to approve, the reason the work stopped, or the go-ahead to ship.
- changed: Recognise a Cohorte ticket by its short tracker key when it has one, by its name otherwise.

## 4. Data model & migrations

None. Nothing read from Cohorte is saved.

## 5. CONTRACT

`contract/cohorte-tickets.ts`, edited in place. Two optional fields on `CohorteTicketRow`; the request, the event
and the errors do not change.

```ts
/** The checkpoint a ticket waits at. */
export type CohorteCheckpoint = 1 | 2 | 3;

export interface CohorteTicketRow {
  // … existing fields unchanged, except `detail` below
  /** The ticket's key in the tracker ("FRAN-133"), sanitized, ≤ 40 chars. Absent when it has none. */
  key?: string;
  /** Present only when ask === 'checkpoint' and Cohorte says which one. */
  checkpoint?: CohorteCheckpoint;
  /**
   * The reason Cohorte gives for a wait, sanitized, ≤ 300 chars. At a checkpoint: the checkpoint's own
   * reason first, else the wait's.
   */
  detail?: string;
}
```

Rust mirror: `key: Option<String>`, `checkpoint: Option<u8>`, both skipped when `None`.

## 6. Functional requirements & surface tasks

- **FR-1 Which checkpoint.** `feature.checkpoint.kind` when it is `cp1`, `cp2` or `cp3`; else `feature.phase`
  when it is one of these; else absent. Never guessed. Set only when the ask is `checkpoint`: a question asked at
  checkpoint 2 stays *Question*.
- **FR-2 Why.** On a checkpoint row, `detail` is `feature.checkpoint.reason`, else the wait's `detail`. A blank
  reason counts as none. On any other row `detail` is unchanged.
- **FR-3 Key.** `tickets[].key` of the feed, sanitized. Blank, absent, null or not a string ⇒ absent, and the
  ticket is still listed.
- **FR-4 Wording of a checkpoint row**

  | Row | Text |
  |---|---|
  | checkpoint 1 | `Checkpoint 1 · the plan is ready` |
  | checkpoint 2 | `Checkpoint 2`, then `· <detail>` when there is one |
  | checkpoint 3 | `Checkpoint 3 · ready to ship` |
  | number unknown | `Checkpoint`, then `· <detail>` when there is one |

  Checkpoints 1 and 3 always ask the same thing, so their words are fixed and `detail` is not drawn after them:
  it would repeat them. It is the text's tooltip instead. Checkpoint 2 has many causes, so it quotes Cohorte.
- **FR-5 Name of a row.** `key`, else `id`. The tooltip is always the full `id`.
- **FR-6 No repeated group name.** A row with no ask and no PR shows `state`, except when it is blank or equals
  its group's name, ignoring case: then neither the word nor the `·` before it is drawn. In practice *backlog*
  and *done* go; *discussion*, *rejected*, *abandoned* and *autopilot* stay, because they add something.

### core

- `document.rs`: `Ticket.key`, tolerant (a wrong type never drops the ticket).
- `mod.rs`: the two fields on `CohorteTicketRow`.
- `lane.rs`: FR-1, FR-2, FR-3. `classify` and `ordered` do not change.
- Tests: `kind` over `phase`; `phase` alone; an unknown `kind` with and without a `cpN` phase; a status-only
  checkpoint has no number; a question at `cp2` has no `checkpoint`; reason, wait detail, blank reason; key
  present, absent, null, blank, a number; sanitized and cut; serialization with and without both fields.
- New hand-written fixtures are named `*.synthetic.*`. The 1.0.1 capture stays as it is and proves the keyless case.

### frontend

- `cohorte-list.ts`: `rowName(row)`, `askLabel(row): string | null` (FR-4, FR-6), `rowDetail(row): string | null`
  (null for checkpoints 1 and 3). Pure, tested for every row of FR-4, FR-5 and FR-6.
- `CohorteRow.tsx`: uses them; no `·` without a text after it.
- `cohorte.css`: the ask never shrinks. When space runs out, the name is cut before the detail disappears: the
  detail keeps a minimum width, so that a long name with no key cannot hide why a checkpoint 2 waits. Below a
  340px column the detail still goes first, as today.
- `src/demo/cohorte-fixtures.ts`: slug ids with keys, one ticket with no key and a long id, checkpoints 1, 2 (with
  a reason) and 3, a ticket in *discussion*, a rejected one.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: one feature-map row.

## 8. Design brief

> full brief: specs/design/read-at-a-glance-what-each-cohorte-ticket-asks-o.md

Frames 85 `505:64440` and L85 `509:65022` for the list; 87 `508:64829` for *Checkpoint 3 · ready to ship*; 90
`513:47298` for a checkpoint 2. Only the 400px *Tickets* column is in scope.

- Second line: name in mono `--text-muted`, a faint `·`, then the ask in its state colour. Violet for every
  checkpoint, the third included: it waits on the developer. Spacing and type do not change.
- Deliberate differences from frame 85: the frame's names are short slugs with no key, a keyed ticket shows its
  key instead; *Backlog* starts open (decided on FRAN-133), the frame draws it folded.
- Holds in both themes and at 720px wide.

## 9. Acceptance criteria / DoD

- [x] C1 — A ticket at checkpoint 1 reads *Checkpoint 1 · the plan is ready*, one at checkpoint 3 *Checkpoint 3 · ready to ship*, one at checkpoint 2 *Checkpoint 2* and Cohorte's reason
- [x] C1 — A checkpoint whose number Cohorte does not give reads *Checkpoint*, with no number guessed
- [x] C2 — A ticket with a tracker key shows it; one without shows its name
- [ ] C2 — With a Cohorte whose feed carries `key`, this project's tickets show their FRAN keys (may stay open at ship, see §10) · runtime
- [ ] C1 — Against the installed Cohorte, a ticket at a checkpoint shows its number and what it waits for · runtime
- [x] C3 — No row in *Backlog* says *backlog* and none in *Done* says *done*; *discussion* and *rejected* still show
- [ ] C4 — The list matches frames 85 and L85, apart from the differences named in §8 · runtime
- [x] The count, the lanes and their order are unchanged
- [x] The contract is implemented exactly; each surface's tests (TDD) are green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] The demo webview starts and serves the screen · runtime: smoke
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-25**

- The key comes from the live feed only. If the installed Cohorte does not send it, Cohorte adds it; Francois
  never runs `cohorte ticket list` for it. Until then a ticket shows its name.
- A checkpoint 2 row quotes Cohorte's reason, cut when long, whole in the tooltip.

**Assumptions**

- The feed will name the field `tickets[].key`, as `cohorte ticket list` does (1.8.2). The only captured feed
  (1.0.1) has no such field.
- `feature.checkpoint` in the feed has the shape captured from `autopilot --status`: `{ kind, reason, openedAt }`.
  In the feed itself it was only ever captured as null. If `kind` is missing, the phase still gives the number.

## Remediation
