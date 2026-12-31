---
feature_id: read-a-ticket-s-text-formatted-and-find-cohorte
title: Read every text of the Cohorte view formatted, and find Cohorte by its logo
status: shipped
branch: feat/read-a-ticket-s-text-formatted-and-find-cohorte
created: 2026-12-31
migrations: false
reviewed_base: edaecba3814855a50459f7c6f01723442ed5cacb
reviewed_digest: fed7d8b7be512fcb
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=556-50436
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=556-51050
---

# Read every text of the Cohorte view formatted, and find Cohorte by its logo

## 1. Goal & user story

As a developer who follows tickets in the Cohorte view, I read each ticket, plan, question and report as it was
written, with its bold text, lists, code and tables, instead of raw `**`, `##` and pipes. And I find the Cohorte
button of the top bar by Cohorte's own logo.

## 2. Scope

**In:**

- Every text of the Cohorte view that a person or a model wrote is drawn as Markdown, through the component that
  already draws a ticket's notes.
- Titles, and the other one-line texts of the view, formatted on their line.
- Two corrections of the shared Markdown reader: paths with stars stay whole, an image leaves no `!` (FR-7).
- Cohorte's one-colour mark on its app bar button.

**Out (non-goals):**

- Writing Markdown in Francois.
- The other views: the sessions list, notifications and the palette keep plain titles.
- Task-list boxes (`[ ]`), footnotes and drawn images: as in the notes today.

**Effect on the product**

- changed: Every text of a Cohorte ticket, epic, plan, question, report and conversation is laid out as it was written:
  bold, headings, lists, code, links and tables.
- changed: The titles of Cohorte tickets, epics and conversations show their code and bold text in the Cohorte view.
- changed: A command, a path, a diff, a log and what a permission request asks to allow stay exactly as they are.
- changed: The Cohorte button of the app bar has Cohorte's logo.
- removed: Read the titles of Cohorte tickets, epics and conversations without their Markdown marks (still true outside
  the Cohorte view).

## 5. CONTRACT (frozen)

`contract/cohorte-tickets.ts` is changed in place. No new command or event. All additions are optional fields.

```ts
/**
 * A piece of a one-line text and how it is written. The `text`s of a list, put together, are exactly the plain
 * string beside it.
 */
export interface CohorteTextPart {
  text: string; // never empty
  code?: true;
  strong?: true;
  em?: true;
}
```

| Type | New field | Beside |
| --- | --- | --- |
| `CohorteTicketRow` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteTicketRow` | `detailParts?: CohorteTextPart[]` | `detail` |
| `CohorteEpicRow` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteTalk` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteTicketDetail` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteEpicDetail` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteEpicTicket` | `titleParts?: CohorteTextPart[]` | `title` |
| `CohorteRun` | `noteParts?: CohorteTextPart[]` | `note` |

- **Parts are absent when nothing in the text is styled**: the plain string is then the whole truth. A mark never sits in
  `text`. Neighbours with the same style are one part.
- `title`: unchanged meaning (sanitized, without marks, ≤ 200), still what every other view reads.
- `CohorteTicketRow.detail`, `CohorteRun.note`, `CohorteFlowLine.note`: now also "without Markdown marks", same limits.
  **Except `detail` when `ask === 'permission'`: exactly what is asked, no mark removed, no `detailParts`.**
- Serde: `#[serde(skip_serializing_if = "Option::is_none")]` for the lists, `skip_serializing_if = "std::ops::Not::not"`
  for the three flags.
- Comments that say "sanitized plain text" become "Markdown source, sanitized, line breaks kept" on: `CohorteTalk`
  (`need`, `message`), `CohorteStageRequest`, `CohorteLeadAsk`, `CohortePlan`, `CohorteTicketDetail` (`need`, `value`,
  `criteria`, `feedback`), `CohorteEpicDetail` (`goal`, `value`), `CohorteActivity` findings' `problem`, `CohorteDecide`.
  Their values do not change. `CohorteTicketAsk.reason`: the same, except for a permission: exactly what is asked.

## 6. Surface tasks

### Rules both surfaces follow

- **FR-1 What is formatted.** A text a person or a model wrote. The list, by place:

| Place | Drawn as blocks | Drawn on one line |
| --- | --- | --- |
| List, Backlog, epic *Tickets* | | title; a row's `detail` |
| Head of a ticket, an epic, a conversation | | title |
| *Ticket* tab | need, value, each criterion, notes, each feedback; the ask's reason and questions | the options of `ask.questions` |
| *Goal* tab | goal, value | |
| *Plan* tab | reason, summary, criteria, tasks, contract, points that clash, open questions, risks, taken for granted | |
| Lead's ask | questions, options' descriptions, message | headers, options' labels |
| *Question* tab | questions, options' descriptions, a question's reason | headers, options' labels |
| *Decide* tab | reason, points, items, criteria, choices, their `why` and `needs`, `leftAside.first` | `provenBy` |
| *Activity* tab | findings' `problem` | a run's note |
| Conversation | need (both places), message, questions, options' descriptions | headers, options' labels |

- **FR-2 What stays exactly as it is.** Not one character changed or styled:
  - what a permission asks (`ask.reason` and a row's `detail` when the ask is a permission);
  - commands, paths and places (`where`, `points[].where`, worktree, branch, folders), diffs, logs, terminals;
  - the errors, job names and conclusions of a CI, its `why` and `note`;
  - what the Cohorte program itself says: refusals and failures, `talk.error`, `decide.unread`, `CohorteEpicTicket.error`,
    problem and sync messages, a confirmation's `asks` and `says`, a diff's `note`;
  - ids, keys, names, states, severities, verdicts, models, a plan's surface keys;
  - every field the user types in, and the user's own words given back to copy (the `cohorte-gone` block).
- **FR-3 As the notes (C9).** The same component, so the same safety: React nodes only, HTML shown as text, no image, no
  request, a link opens on Ctrl/⌘-click only.
- **FR-4 What is sent does not change.** Drafts, answers, replies and the keys of drafts are made from the source text,
  never from what is drawn.

### core

- **FR-5 One-line texts.** `src-tauri/src/cohorte/title.rs` becomes the one reader of one-line texts. It returns the
  plain string and its parts from a single pass: `plain` keeps its present results on every case of its tests.
  - The rules for inline marks do not change. Code gives `code`, `**` gives `strong`, a single `*` or `_` gives `em`;
    styles nest (`**a _b_**` → `a ` strong, `b` strong + em). A link is still its label, then its address in brackets.
  - New: marks at the start of a line go, before the lines are joined: heading (`#` ×1–6 and a space), quote (`>`),
    bullet (`-`, `*` or `+` and a space). `#12`, `-1`, `*.ts` and a numbered item (`2. x`) stay.
  - The cut comes last, over the plain text; the parts are cut at the same character and trimmed the same way.
  - The bounds stay: 2,000 characters read, 8 levels, no repeated search. The length limit becomes a parameter
    (200 for a title, 300 for a detail or a note).
  - A title left blank falls back to the id, with no parts.
- Fill the fields of §5 in `mod.rs`, `lane.rs`, `detail.rs`, `epic.rs`, `talk.rs`, `activity.rs`. `CohorteRun.note` keeps
  its escape stripping and still raises `cut`. A conversation's title is still read from the first line of `need`.
- **FR-6 A tab in a block text** is four spaces, as in the notes: in need, value, criteria, plan texts and an epic's goal
  and value. Not in a permission's reason.
- Tests first: parts put together equal the plain string, on every case of `title.rs` and on hostile long texts; nested
  styles; a styled part across the cut; a permission's `detail` (`` rm `x` **/*.log ``) untouched and without parts; the
  same text on a question ask without its marks; serde round-trips with and without parts.

### frontend

- **FR-7 The shared reader** (`src/features/conversation/markdown.ts`), so also conversations and the GitHub page:
  - a run of `*` right after `/` never opens, and one right before `/` never closes;
  - a single `*` is a mark only when it is not part of a longer run, and it does not open right after a letter or digit;
  - `***x***` is bold and italic; `**file**s` stays bold as today;
  - `![alt](url)` is a link whose text is `alt`, or the address when `alt` is empty: no `!` left.
  - Tests: `**/*.ts`, `src/**/*.ts and **/*.rs`, `a*b*c`, `2 * 3 * 4`, `*.log and *.tmp` come back as one text node equal
    to the source; every present test still passes.
- **FR-8 `src/features/cohorte/CohorteText.tsx`**, the only file of the feature that imports the Markdown components:
  - `CohorteText` (blocks): `<div className="cohorte-md …">` around `Markdown`. Font, size and colour are those of the
    text it replaces. A heading takes the size of the text around it, in weight 600. The notes keep their present look.
  - `CohorteInline` (one line, links as in the notes): around `InlineMarkdown`.
  - `CohorteParts` (`text`, `parts?`): the parts of §5 as `code` / `strong` / `em` spans, no link, for titles and texts
    inside a button. Without parts, the plain string.
  - `HEADING_SIZE` in `MarkdownView.tsx` moves from an inline style to classes in `conversation.css`, same sizes, so that
    `cohorte-md` can set its own.
- **FR-9 Layout.** Code in a title is the mono face at the size of the title, and never makes a row taller. `truncate`
  still cuts a title on one line; tooltips and accessible names use the plain string.
  - A block text is never inside a `<p>`. Number and text of a criterion stay side by side, on the same first line.
  - Tables and code blocks scroll inside their own box (C11): their parents have `min-width: 0`, and a cell does not
    break inside a word (`overflow-wrap: anywhere` of the view would squeeze the columns instead).
  - A text with no Markdown keeps its lines and its inner spaces (`white-space: pre-wrap` on `cohorte-md`).
- **FR-10 Choices.** In a choice that can be picked (`CohorteStageQuestion`, `CohorteTalkQuestion`), a plain click on a
  link or a path of its text picks the choice, as a click anywhere else on it; Ctrl/⌘-click opens the link and picks
  nothing. A locked choice is not picked. The group is named by its question's element, not by the source text.
- **FR-11 Joined texts.** `cohorte-decide.ts` no longer joins Markdown to other words: *you deferred it* is its own field,
  and a choice's question and answer are drawn one after the other: on the same line when both are one line, else on two.
  A point's place (`where`) is its own field, drawn plain.
- `epicTicketViews` takes title and parts from the same source, never one from the row and one from the epic.
- **FR-12 The logo.** `src/ui/CohorteMark.tsx`: an inline SVG, `fill="currentColor"`, 14px by default, `aria-hidden`, with
  the paths of the source in §8. It replaces `ListTodo` in `AppBar.tsx` with the class `app-bar__nav-icon`. Label, title,
  accessible name, badge and the 840px rule do not change.
- Demo (`src/demo/`): a ticket, a plan, an epic, a question, a decision, a finding and a conversation with bold text,
  headings, lists, code, a link, a table wider than the panel and a long line of code; titles with code and bold; a
  permission whose command has backquotes and stars; one ticket with no Markdown at all.
- The header comments that say "plain text, never Markdown" are corrected in each file touched.
- Tests first, with `renderToStaticMarkup` as in `cohorte-ticket-render.test.ts`: for each tab, no `**`, `##`, `|---` or
  backquote is left from a sample text; criteria keep their number; HTML shows escaped and gives no `<img`; each text of
  FR-2 is unchanged; a plain text keeps its line breaks; parts and their fallback; the pick rule of FR-10 (a pure
  function); the app bar button has the mark, its name and its count.

## 8. Design brief

- **Frames**: 114 dark `556:50436`, light `L114` `556:51050`. Rows *page open*, *another page open*, *narrow window*. The
  first row (*Today: a list icon*) is what goes away.
- **Mark**: 14×14, first in the button, 6px before the label, in the colour of the label: `--text-primary` when the page
  is open or hovered, else `--text-muted`, in both themes. Never a colour of its own.
- **Source of the drawing**, in this order: `specs/design/cohorte-mark.svg`, which the developer copies from Cohorte's
  `assets/cohorte-mark-mono.svg` (not there at the freeze), checked against the frame; else the SVG of the frame's *Icon*
  node (`556:50974`). Neither can be read ⇒ build all the rest, keep `ListTodo`, and report FR-12 as not done with this
  reason. **Never redraw the mark by eye from a picture.** The colours of the file are replaced by `currentColor`.
- **Texts**: no frame. The rule is the notes' look at the size and colour of the text around.
- **States**: a text not published is still not drawn. Loading, error and empty states do not change.
- **Responsive**: 720px window, both themes: tables and code scroll in their box, the page never does.

## 9. Acceptance criteria / DoD

- [x] C1 — In the Ticket tab, need, value, criteria and feedback show bold, headings, lists, code, links and tables as the notes do, at the size of the text around; each criterion keeps its number
- [x] C2 — In the Goal tab of an epic, goal and value are formatted the same way
- [x] C3 — In the Plan tab, summary, tasks, criteria, contract and every other text are formatted
- [x] C4 — In the Decide tab, reasons, points, choices, criteria, findings and their explanations are formatted
- [x] C5 — A question of the lead, of a stage or of the product owner, its choices with their descriptions, and the messages of the conversation are formatted; what is sent is the source text, unchanged
- [x] C6 — A title with code or bold is formatted on one line in the list, the Backlog, an epic and a page's head, with no raw mark, and is shortened with an ellipsis as today
- [x] C7 — Every other text of FR-1 is formatted, a row's reason, a run's note and the findings included
- [x] C8 — Every text of FR-2 is unchanged to the character; a permission's command keeps its backquotes and stars in its tab and in the list
- [x] C9 — HTML is shown as text, an image gives a link and no request, a link opens only on Ctrl/⌘-click; a plain click on a link inside a choice picks the choice
- [x] C10 — A text with no Markdown, paths with stars included, reads as today, line breaks kept
- [ ] C11 — At 720px, a wide table and a long line of code scroll in their own box and the page does not overflow, in both themes · runtime
- [ ] C12 — The Cohorte button has Cohorte's one-colour mark in the colour of its text, page open or not, in both themes · runtime
- [x] C13 — At 840px and below, the mark, the accessible name and the count are still there
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green; no file added to the oversized baseline
- [ ] The build and both test suites pass on Windows and Linux · pr-checks
- [x] The demo app starts and serves the view · runtime: smoke
- [x] User-facing copy in English

## 10. Assumptions & open questions

- The former rules "questions are plain text" (SEC-4 of `answer-a-question-or-a-permission-request-with-a`) and "need,
  value, criteria, feedback and plan stay plain" (`read-a-ticket-in-tabs-its-steps-on-one-line-and`) end here, as the
  ticket asks.
- The shared Markdown reader is corrected for every view (FR-7), as the plan approved at CP1 says.
- Titles go through parts made in the core, not through the Markdown reader of the webview: the core already reads them
  by the rules of Cohorte's own screen, and a cut there never breaks a mark in two.
- The sessions list shows the same `detail`: it loses its raw marks there too, and stays plain.
- A long text cut by the core in the middle of a bold passage shows its opening `**`, as the notes do today.
- A backslash before a punctuation mark is an escape, as in the notes: `C:\x\.claude` in a sentence loses one backslash.
  Paths shown as such (FR-2) are not concerned.
- `features/cohorte` already imports the conversation's Markdown component; there is no new import between features.

## Rollback

- **Revert:** the merge commit. The new fields are optional and nothing is saved.
- **Data:** none.
- **Migration down:** none.

## Remediation

- 2026-12-31 — 4 findings, all fixed

### 2026-12-31 — seen on the running app

- 2 findings, all fixed
