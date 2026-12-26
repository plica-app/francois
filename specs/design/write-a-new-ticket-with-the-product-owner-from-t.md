# DESIGN BRIEF — Write a new ticket with the product owner from the view

**Goal:** the developer describes an idea or a bug where they already work, answers the product owner there, and sees the
ticket come back to validate. The view shows what Cohorte reports, never the click, and never loses what was typed.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Open frames one by one, never the section or the page.

| Situation | Dark | Light |
|---|---|---|
| The product owner asks | 94 `515:47818` | L94 `516:54898` |
| No project selected: the header and its button | 88 `511:67815` | L88 `511:68193` |

Frames win on layout and spacing. The spec wins on words, buttons and scope (§8 holds every text).

## Drawn in frame 94, not built

- *The draft so far*, *Acceptance criteria*, *Tracker*, *Runs in* and the header's cost: Cohorte does not publish them. The
  right column keeps *Need* and *Project*.
- The ⏎ hint on *Answer*: with two answer buttons there is no send shortcut.
- *sends it to your tracker* in *Then*: not every project has one.

## Not drawn in any frame

- **The new ticket form**, in the ticket's place: title, project, field, one attention button with ⌘⏎, one quiet line. With no
  project selected, a list of the projects that use Cohorte, none preselected; one that cannot be chosen stays in the list,
  dimmed, with its reason beside it. The field and the button are disabled until a project is chosen.
- **`writing`**: the live dot, *The product owner is writing…*, the elapsed time. No field.
- **`waits`, `failed`, `lost`**: the same block with the message or the error, one field and *Reply*.
- **Reply freely**: the block with one field in place of the options, and *Back to the questions*.
- **Previous question**, from the second one, quiet, beside *Drop this ticket*.
- Drop confirmed in place, busy, sent, refused.

## The question block, from top to bottom

1. The question's header as a quiet label, the question, *Several answers are possible* when it is so.
2. The options as numbered rows, the chosen one with the violet border and fill of the frame, then *Your own words…*, which
   opens a field under it. Radios, or checkboxes for several answers. The numbers are not shortcuts.
3. The foot: quiet actions on the left, *Reply freely* (secondary) and *Answer* (attention) on the right, 26px, 8px apart.
4. The message of the last send, when there is one.

## States

- **Nothing chosen:** *Answer* disabled. No red, no message.
- **Too long, or a hidden control character:** a quiet sentence under the field, the button disabled, the text untouched.
- **Busy:** the clicked button carries the shared delayed loader; everything else is disabled.
- **Sent:** what was sent stays in view, read-only, until Cohorte reports the change.
- **Refused or failed:** danger text under the buttons, no fill; everything is back as it was, editable.

## Colour

Violet is the block, the chosen option and one button. Cyan only for `writing`, red only for an error, a lost run and *Drop
it*. No ivory, no new colour.

## Keyboard and themes

- `N` opens the form in the Cohorte view, never while typing. ⌘⏎ (Ctrl+⏎) sends only where there is one answer button. ⏎ in
  a field is a line break.
- Options: arrows and the space bar. Tab: options, own words, then the foot from left to right.
- Opening the form focuses the project list, or the field when the project is known. The next question takes the focus.
  Choosing a row never moves it.
- Failures are announced (`role="alert"`), the sent line politely (`role="status"`).
- Tokens only; both themes; at 720px the conversation or the form takes the list's place, with *Back to tickets*, the
  buttons wrap and no text is cut.
