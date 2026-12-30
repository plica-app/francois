# Design brief: see what there is to decide in a Decide tab

Standalone. Spec: `specs/see-what-there-is-to-decide-in-a-decide-tab.md` (it wins on behaviour and words).
Frame: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-47766 (L105, light, 1440px; the ticket panel is
`534:48122`). It wins on layout. The dark theme is the same frame with the dark tokens.

## What it is for

A developer about to ship, or stopped, or with a red pull request, reads in one place what is proven, what is not, what
was decided for them and what failed. Then they use the buttons at the bottom of the page.

## Where it sits

First tab of the ticket page: Decide · Plan · Changes · Ticket. Count *1* only when the ticket asks something. Head,
steps, tab strip and bottom bar are those of today.

## Layout (from the frame)

- Content padding 24/32. Left column flexible, right column 280px, 32px gap. Sections 24px apart.
- Title 15px medium, Cohorte's reason 13px under it, 4px apart.
- Section heading: 11px uppercase label on the left, a 12px figure on the right (*1 of 3 criteria*, *shipping confirms them*,
  *7 files*, *2 low*). First item 10px below, items 10px apart.
- Item: 16px state glyph, 10px gap, 13px text, 12px muted line 3px under it.
- Changes: name 13px, *5 files* 12px muted, then `+160` and `−40` in Geist Mono 11px at the right end.
- Cost and time: label left, value right, 12px, 10px apart.
- Bar: *Abandon* on the left; *Correct…* then *Ship…* on the right, *Ship* filled.

## Not drawn in the frame

- **Stop**: the same page. *Open points* and *No stage can do this* take the place of the criteria when there are none. Each has
  its text, where or why in the muted line, then *Needs from you:* and Cohorte's words in the primary text colour.
- **Red pull request**: the first section after the reason. Heading *#352: 2 jobs failed*, figure *14 passed*. Each job: danger glyph,
  name, duration at the right end, its errors in a Geist Mono 12px block on `--bg-input`. Long lines scroll inside the block, never the
  page. Under the jobs, the sentence that says how it can be repaired.
- **Repair to confirm**: in the bar, in place of the button, as for *Stop now*: the sentence, *Cancel* (focused), *Repair*.
- **Not known**: same item, neutral dashed glyph, muted text. Never green.
- **Could not read everything**: a line above the sections, `--state-warn` glyph, Cohorte's words under it.
- **Correct** at checkpoint 3: no field. *Correct…* opens the ticket's terminal, as *Ship…* does. The field *Your words*
  is drawn at checkpoint 2 only.
- **Reading**: the page's loader in the content area; the head, the steps and the bar stay.

## Rules

- Colour only for state: violet waits on the user, green proven, red failed or removed. One filled button.
- Narrow panel (down to 360px): one column, the right one under the left one, padding 20px, the bar's buttons wrap.
- Keyboard: the strip, then the content (it scrolls), then the bar. Escape cancels a repair to confirm.
- Glyphs are never the only sign of a state: each section says it in words.

## Departures from the frame

- *Proven by tests, review* is said once under the heading of *Proven*, not for each criterion.
- The *Activity* tab, *$6.20 today* and the terminal-free *Ship* belong to other tickets.
