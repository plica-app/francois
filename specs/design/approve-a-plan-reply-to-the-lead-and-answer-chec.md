# DESIGN BRIEF — Approve a plan, reply to the lead and answer checkpoint 2 from the view (FRAN-136)

**Goal:** the developer answers a waiting ticket where they read what it asks, in their own words. The view always shows
the state Cohorte reports, never the click, and never loses what they typed.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Open frames one by one, never the section or
the page.

| Situation | Dark | Light |
|---|---|---|
| Checkpoint 1, the plan is ready | 85 `505:64440` (block: `506:64615`) | L85 `509:65022` |
| Checkpoint 2, the review does not converge | 90 `513:47298` (block: `513:47736`) | L90 `516:53975` |

Frames win on layout and spacing. The spec wins on words, buttons and scope (§8 holds every text).

## Drawn in the frames, not built here

- 85: the *What the lead decided* rows and *Open the spec*. The plan stays shown in their place.
- 90: *Abandon…*, *Reframe…*, *Defer…* and the note under them. They come with FRAN-138, on the left of the same row.
  The *Still open* list: Cohorte's reason shows instead, as today.

## Not drawn in any frame

- **The lead waits:** the same block with one button, *Reply*, and what the lead asks above the field.
- **Checkpoint 2 without Continue:** the same block with *Correct* alone, in the attention kind, with the ⌘⏎ hint.
- **An answer only a terminal can give:** one quiet sentence, no field, no button.
- The busy, sent, refused and failed states.

## The block, from top to bottom

1. Title and reason, as today; at checkpoint 1, the sentence of frame 85, then the plan.
2. When the lead waits: its questions in full, else its message, else the sentence that it is not available. Plain text:
   header as a quiet label, question, then the options as a list, label then description in secondary text. Nothing in it
   looks like a control: no box, no radio, no hover, no pointer.
3. The field: input surface, thin border, 64px growing to 240px, placeholder as in the frames.
4. At checkpoint 1, the quiet mono line *Relayed as your words: …*
5. The buttons, 26px, 8px apart, right-aligned: secondary first, attention last, with a ⌘⏎ hint only when it is alone (unlike
   frames 85 and 90).
6. The message of the last send, when there is one.

## States

- **Empty field:** buttons disabled. No red, no message.
- **Too long, or a hidden control character:** a quiet sentence under the field, buttons disabled, text untouched.
- **Busy:** the clicked button carries the shared delayed loader; the field is read-only, everything else disabled.
- **Sent:** the words stay in view, read-only, with a quiet line, until Cohorte reports the ticket has moved.
- **Refused or failed:** danger text under the buttons, no fill; the text is back in the field, editable.

## Colour

Violet is the block's wash, its rule and one button. Red only on failure text. No ivory, no new colour.

## Keyboard and themes

- ⌘⏎ (Ctrl+⏎) in the field sends the answer of a lone button (*Reply*, or *Correct* without *Continue*), and does
  nothing with two buttons or when the button is disabled. ⏎ is a line break.
- Tab order: field, then buttons from left to right. Choosing a ticket never moves the focus into the field.
- Failures are announced (`role="alert"`), the sent line politely (`role="status"`).
- Tokens only; must hold in both themes and in a 720px window, where the buttons wrap and no text is cut.
