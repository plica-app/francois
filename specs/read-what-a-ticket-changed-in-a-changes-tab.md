---
feature_id: read-what-a-ticket-changed-in-a-changes-tab
title: Read what a ticket changed in a Changes tab
status: shipped
branch: feat/read-what-a-ticket-changed-in-a-changes-tab
created: 2026-12-29
migrations: false
reviewed_base: 62cac83b7765f849008845718b8b6da3f765ba35
reviewed_digest: 3c977a0056b9d7ba
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48799
---

# Read what a ticket changed in a Changes tab

Ticket: FRAN-199 (epic FRAN-191). Adds a tab to the page of `read-a-ticket-in-tabs-its-steps-on-one-line-and` ("the tabs
spec"). Needs Cohorte 1.16.0, the first version that publishes the changes.

## 1. Goal & user story

A developer about to ship a Cohorte ticket reads its code in Francois: the files it changed, by part of the project, and the
diff of each one beside the list. Today that takes Cohorte's own screen or opening the ticket's worktree.

## 2. Scope

**In**

- A *Changes* tab on the ticket page, between *Plan* and *Ticket*: the list of files, and the diff of the chosen one.
- Two more read-only Cohorte commands: `ticket show <id> --detail` and `ticket diff <id> <file>`.

**Out (non-goals)**

- Editing, staging, commenting, marking a file as reviewed, opening it in an editor.
- A filter, a folder tree, syntax colours, expanding the lines around a change.
- The Decide (FRAN-198), Activity (FRAN-197) and Question (FRAN-194) tabs, and the other parts of `--detail`.
- Following the files live while a stage writes them.

**Effect on the product**

- added: Read the files a Cohorte ticket changed, by part of the project, with the lines added and removed in each.
- added: Read the diff of each of those files beside the list, and go from one to the next with the arrow keys.

## 4. Data model

Nothing is stored. The chosen file lives in memory. No migration.

## 5. CONTRACT

Same domain, so same file: `contract/cohorte-tickets.ts` is extended. No new event or error code. `DiffLine` comes from
`contract/diff-view.ts`. Real answer and schema of `ticket diff`: `src-tauri/src/cohorte/fixtures/v1.16.0/`.

```ts
export interface CohorteChangedFile {
  path: string; // from the project's root, "/" separated, one line, ≤ 1000
  status: 'added' | 'modified' | 'deleted';
  additions: number;
  deletions: number;
  binary: boolean;
  /** Cohorte did not count its lines: the two figures say nothing. */
  uncounted?: true;
}

/** A part of the project, as Cohorte names it. */
export interface CohorteChangeGroup {
  name: string; // ≤ 200
  additions: number;
  deletions: number;
  files: CohorteChangedFile[];
}

/** What the ticket changed, compared to the commit it left the default branch at. */
export interface CohorteChanges {
  groups: CohorteChangeGroup[]; // Cohorte's order
  files: number; // every changed file, the ones left out included
  more: number; // files left out of `groups`, by Cohorte or by the limit of 2000
  /** Why the changes cannot be read (its worktree is gone…): Cohorte's words, ≤ 300. `groups` is then []. */
  error?: string;
}

/** What `ticket show --detail` adds to a ticket. One read for every tab that needs it: FRAN-198 adds its own field here. */
export interface CohorteTicketMore {
  /** Absent: this Cohorte does not publish it (before 1.16), or the ticket has no worktree on record. */
  changes?: CohorteChanges;
}

// francois:cohorte:ticketMore — one short process, ≤ 30 s. invoke('cohorte_ticket_more', payload)
//   payload: CohorteTicketRequest
/** ok:false codes, as for CohorteTicketResponse. */
export type CohorteTicketMoreResponse = Result<CohorteTicketMore>;

// francois:cohorte:fileDiff — one short process, ≤ 10 s. invoke('cohorte_file_diff', payload)
export interface CohorteFileDiffRequest {
  projectId: ProjectId;
  id: string;
  path: string; // CohorteChangedFile.path
}

/** `hunk`: Cohorte's heading as it is ("lines 382–402  export interface X {"). `note`: its words between two lines. */
export type CohorteDiffLine = DiffLine | { kind: 'note'; text: string };

export interface CohorteFileDiff {
  path: string;
  /** Cohorte's order and numbers. Texts ≤ 2000. [] when nothing can be shown. */
  lines: CohorteDiffLine[];
  note?: string; // Cohorte's words on what is not shown, ≤ 300; absent when it gives none
  /** Francois left lines out to fit its limit of 5000. */
  cut?: true;
}

/**
 * ok:false codes: 'INVALID_INPUT' (no such ticket, or a path that is empty, absolute, too long, starts with "-", or holds
 * ".." or a control character; nothing was started) · 'COHORTE_READ_FAILED' · 'INTERNAL'.
 */
export type CohorteFileDiffResponse = Result<CohorteFileDiff>;
```

## 6. Functional requirements & surface tasks

**The tab**

- **FR-1 When it is there (C1, C4, C5).** Tabs, in order: Plan, Changes, Ticket. *Changes* is present when `changes` has files or an
  `error`, or when it could not be read (FR-3). It is absent before the first answer, with an older Cohorte, for a ticket never
  taken, and while nothing is changed. Its count is `files`, muted, read out as *N files changed*.
- **FR-2 When it is read.** For a taken ticket on screen: after each read of the ticket, and when the tab is selected. One run at a
  time; a request made meanwhile runs once after it. No timer, and nothing for a ticket or a page that is not on screen. The
  ticket never waits for it. An answer for a ticket no longer chosen is dropped.
- **FR-3 When the read fails.** With a list on screen: it stays, and *Could not refresh the changes* shows above it. With none: the
  tab says *Could not read the changes*, with *Try again*.
- **FR-4 The tabs spec holds.** A picked tab stays. The ask never opens this tab. When it disappears while selected, the tabs
  spec's rule 5 applies.

**The list**

- **FR-5 By part (C1).** One heading per group: its name, its added and removed lines. Under it, one row per file: its name, its
  figures. Two files of the same name in a group take the shortest folder path that tells them apart (`session/mod.rs`). The full
  path is the row's tooltip. *deleted* and *binary* are written on the row; a binary or uncounted file has no figures.
- **FR-6 Files left out.** `more` > 0: *N more files are not listed.* under the list.
- **FR-7 Which file is chosen (C2).** The first one when the tab first shows; then the one the user chose, by path, for as long as
  it is listed; else the first. Leaving the ticket forgets it.
- **FR-8 The keyboard (C2).** The list is one Tab stop. ↑ and ↓ go to the previous and next file, across parts, without wrapping;
  Home and End to the first and last. The file reached is chosen at once and kept in view. The next Tab stop is the diff, which
  scrolls with the keyboard. No global shortcut is added.

**The diff**

- **FR-9 Beside the list (C2).** Head: the full path, and *2 of 7*, counted on the listed files. Each hunk opens on Cohorte's
  heading. Each line: its number as Cohorte gives it (the old one for a removed line, the new one otherwise), its sign, its text,
  never wrapped, indentation kept. A note between lines is a muted row, without number or sign. Changed words inside a line are
  marked, as in the session's diff.
- **FR-10 One read at a time.** Holding ↓ starts one run, then one for the file it stopped on. A diff already read is kept until the
  list is read again; the shown one is then read again, keeps its scroll, and is replaced only by its new answer.
- **FR-11 What is not shown is said (C3).** `note` shows as it is, under the lines or alone. Without a note and without lines:
  *Binary file. Its content is not shown.*, *This file was deleted.*, or *Nothing to show for this file.* `cut`: *Only the first
  5000 lines are shown.*
- **FR-12 A diff that cannot be read.** *Could not read this file*, with *Try again*, in the diff's place. The list stays usable.
- **FR-13 No worktree (C4).** With `error`: *The changes cannot be read*, then Cohorte's words. No list, no diff.

**Security**

- **SEC-1** Paths and lines come from a repository, so they are untrusted. They are sanitized in the core and drawn as text, never
  as HTML or Markdown. In code, a control or bidirectional character is shown as `<U+202E>`, not removed: a reader must see it.
- **SEC-2** The path goes into an argv. No shell reads it: on Windows the program behind `cohorte.cmd` is started (`direct`), and
  when it is not found nothing is started. Inside WSL it goes through `--exec`, as every argument does.
- **SEC-3** Both commands are reads: bounded in time and size, stopped with their whole process tree. Neither writes.

### core

- `contract/cohorte-tickets.ts` is written by the lead before the build.
- New `changes.rs`: the types, `ticket show --detail` and `ticket diff` read into them, the check of the path. `detail.rs` does not
  change. The two commands go in `commands.rs`, as `async fn` in `ipc::blocking`.
- `ticket show --detail`: a clean end that is not `cohorte.ticket-detail/1` is an older (or newer) Cohorte, so `changes` is absent.
  A run that does not start, or does not end in time, is `COHORTE_READ_FAILED`. Its own limit of 30 s: it compares a whole tree.
- `command.rs`: a read that carries a path, built like `words_command` but of `Kind::Read`.
- A sanitizer for a line of code: tabs and leading spaces kept, SEC-1's marks, ≤ 2000 characters.
- `ticket diff` is read as `cohorte.ticket-diff/1`: `hunk`, `note`, else `s` `o` `n` `t`. An entry that is none of these is skipped;
  another schema or major is `COHORTE_READ_FAILED`; an empty `note` is absent.
- Fixtures `fixtures/v1.16.0/`: `ticket-diff.json` and its schema are real, already there. `ticket-detail.json` is added from the
  answer of a real ticket (`cohorte ticket show … --detail --json`, which an agent may run).
- Tests: each fixture; a diff with a note between lines, with a note and no line, with neither; a worktree gone; never taken; an older answer, an error document, another major; `more`, counted past the
  limit; uncounted and binary files; each refused path starts nothing; the argv on macOS, Linux, Windows (`.cmd`) and WSL, with a
  path holding a space, `&` and `%`; old and new numbers across two hunks; a tab, a bidirectional character and a long line; `cut`; serde.

### frontend

- `src/lib/cohorte-tabs.ts`: `'changes'` in `CohorteTab`; `ticketTabs` and `nextTabChoice` take whether the tab is there.
- New `src/lib/cohorteChangesStore.ts`: the last answer, the chosen file, the diffs read, FR-2, FR-3, FR-7, FR-10. `cohorteStore.ts`
  only tells it that a ticket was read or left.
- New `src/lib/cohorte-changes.ts`, pure: row names, next file, position, the lines cut into hunks for the word
  marks, the sentences of FR-11.
- `src/ui/DiffLines.tsx`: the windowed rows of `DiffListBody`, moved there with `intraline.ts`, for both diffs. The session's DIFF
  tab looks and works as before.
- `src/features/cohorte/CohorteChangesTab.tsx` and `cohorte-changes.css`. `CohorteDetail.tsx` draws it.
- `src/demo/`: a ticket with two parts, a deleted, a binary and a cut file; one whose worktree is gone; one with no `changes`.
- Tests: FR-1 in each case; FR-2 and FR-10 (one run at a time, the last request wins, a late answer dropped); FR-3; FR-7 when the
  file disappears; keys at both ends and across parts; two `mod.rs`; each sentence of FR-11; render tests: one tab stop, no HTML
  from a line.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

**No step of the build commits, pushes, or touches a workflow or CI.**

## 8. Design brief

Frame L107 (light; its dark twin differs only by the theme) wins on layout. Standalone brief:
`specs/design/read-what-a-ticket-changed-in-a-changes-tab.md`.

- **Two columns**, padding 24/32, gap 24: the list 280px, the diff the rest. Each scrolls on its own; the page does not.
- **List**: part headings in 11px capitals, 22px high; rows 30px, 13px names, figures in mono on the right, green and red. The
  chosen row on `--bg-selected`. 18px between parts.
- **Diff**: a bordered card. Head 37px: path in mono, *1 of 7* muted. Hunk line 30px, muted. Lines 24px: number, sign, text;
  `--diff-add-bg` and `--diff-remove-bg`.
- **Narrow**, panel under 720px: the list goes above the diff, at most a third of the height. Nothing overflows sideways but the code,
  inside its card.
- **States**: reading · list · reading a file · nothing to show · cut · file not read · changes not read · worktree gone · stale.

## 9. Acceptance criteria / DoD

- [x] C1 — A ticket with a worktree: its files are listed by part of the project, with the lines added and removed, compared to
  the default branch
- [x] C2 — A chosen file's diff is beside the list with its line numbers; ↑ and ↓ go to the previous and next file
- [x] C3 — A binary, a very large or a deleted file is named, and what is not shown is said
- [x] C4 — A ticket whose worktree is gone: the tab says the changes cannot be read
- [x] C5 — With a Cohorte older than 1.16, the tab is absent and the rest of the page works as before
- [x] No text of a file is read by a shell or drawn as HTML
- [ ] The session's DIFF tab looks and works as before · runtime
- [ ] At 720px wide, the list, the diff and the buttons can be reached, in both themes · runtime
- [ ] Frame L107 matches · runtime
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-30**

- One shared `--detail` read, `francois:cohorte:ticketMore`. This ticket adds it with `changes` only; FRAN-198 (Decide) adds its
  field to it, and merges after this one or adapts.

**Assumptions**

- A ticket that has a worktree but no change yet has no *Changes* tab: a tab with nothing to show is absent (tabs spec).
- The diff is Cohorte's, not one Francois works out with git: both screens then show the same thing.
- A ticket already merged says the changes cannot be read once its worktree is removed.
- No real answer for a binary, a very large or a deleted file was seen. Cohorte's note is shown when there is one, FR-11's sentences
  cover the rest.
- `cohorte ticket diff` is refused to an agent of a run: no stage plans to run it. Its parts are tested on the fixture.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

- 2026-12-30 — review 1 (REVISE): 6 findings, all fixed
