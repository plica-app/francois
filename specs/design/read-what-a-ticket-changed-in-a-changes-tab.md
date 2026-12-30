# Design brief — Read what a ticket changed in a Changes tab

Spec: `specs/read-what-a-ticket-changed-in-a-changes-tab.md` (its §6 and §8 win if this brief disagrees).

## Goal

A developer about to ship a Cohorte ticket reads its code: which files changed, in which part of the project, and each diff.

## Design system

- Figma file `YEY4c6AiWq1bKYuaju9qdV`, "Graphite & Signal". Geist for the interface, Geist Mono for paths, figures and code.
- Frame L107, light: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48799. The dark twin differs only by the
  theme.
- Tokens from `src/styles.css`, components from `src/ui`. Green and red are for added and removed lines only.

## Screens / views

One tab of the ticket page, *Changes*, between *Plan* and *Ticket*, with the number of files as a muted count. The top of the page
and the bar of buttons do not change. The frame also draws *Decide* and *Activity*: they belong to other tickets.

- **Content**: padding 24/32, two columns, 24px gap. Each column scrolls on its own; the page does not.
- **List**, 280px:
  - Part heading, 22px high: its name in 11px capitals, muted; its figures in mono on the right.
  - File row, 30px high, 2px between rows, 8px side padding: 13px name, figures in mono (`+72` green, `−18` red). *deleted* and
    *binary* are written on the row; a binary or uncounted file has no figures. The chosen row is on `--bg-selected`.
  - 18px between parts. *N more files are not listed.* at the end when there are some.
- **Diff**, the rest: a card with a 1px `--line-subtle` border.
  - Head, 37px, rule under it: the full path in mono, *1 of 7* muted on the right.
  - Hunk heading, 30px, mono, muted, no band of colour: `lines 84–103  fn book`.
  - Line, 24px: one number column (old number for a removed line, new one otherwise), sign, text. `--diff-add-bg` and
    `--diff-remove-bg` across the whole width. Changed words are marked.
  - A note between lines: a muted row, no number, no sign.

## Flows

- Open the tab: the first file is chosen and its diff shows.
- Click a file, or ↑ ↓ Home End in the list: its diff replaces the other. The arrows stop at both ends and cross the parts.
- Tab goes from the list to the diff, which scrolls with the keyboard, then to the bar.
- The ticket refreshes: the chosen file and the scroll stay.

## Responsive

It is a desktop app: it holds at 720px wide, and the panel itself can be 360px. Measured on the panel.

- Under 720px the list goes above the diff, at most a third of the height, and the side padding is 20px.
- Nothing overflows sideways but the code, inside its card.

## States

- Reading a file: nothing for a moment, then the small loader, in the card.
- *Could not read the changes* · *Try again*, alone in the tab.
- *Could not refresh the changes*, above the list, which stays.
- *The changes cannot be read*, then Cohorte's words (*its worktree is gone*): no list, no diff.
- *Could not read this file* · *Try again*, in the card; the list stays usable.
- Not shown: Cohorte's note, else *Binary file. Its content is not shown.*, *This file was deleted.* or *Nothing to show for this
  file.*
- *Only the first 5000 lines are shown.* under the lines.

## Notes

- Files of the same name in a part show the folder that tells them apart (`session/mod.rs`); the full path is the tooltip.
- Hidden characters in code are drawn as `<U+202E>`.
- The focus ring always shows. No global shortcut is added.
- The session's DIFF tab keeps its own look: two number columns, 22px lines, a blue hunk band.
