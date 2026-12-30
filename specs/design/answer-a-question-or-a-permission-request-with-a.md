# Design brief — Answer a question or a permission request with a button

Spec: `specs/answer-a-question-or-a-permission-request-with-a.md` (its §6 and §8 win if this brief disagrees).

## Goal

A developer answers a stage's question where they read it, by clicking a choice or in their own words.

## Design system

- Figma file `YEY4c6AiWq1bKYuaju9qdV`, "Graphite & Signal". Geist for the interface, Geist Mono for ids and what an agent asks to run.
- Frame L110, Question, light: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=536-48874. The dark theme comes
  from the tokens.
- Tokens from `src/styles.css`, components from `src/ui`. Colour only for state: violet waits on the user. One filled button.

## Screens / views

The ticket page of today (fixed top, content that scrolls, fixed bar) with one more tab, *Question*, first in the strip.

- **Question tab**: padding 24/32, two columns, 32px gap, 280px on the right.
  - Left, one question: its text in 14px medium, 20px above its choices, then *Or in your own words* and its field.
  - A choice: a full-width row, 1px `--line-subtle`, 8px gaps, radio or checkbox on the left, label, *recommended* in success
    text, the description under it in secondary text. Chosen: `--tint-attention` and a `--state-attention` line.
  - The field: 56px, grows to 240px, placeholder *Your answer, sent as you type it*.
  - Several questions: one under the other, 32px apart, a `--line-subtle` rule between them, each with *1 of 3*.
  - Right: *Asked by* (the stage, how long ago) and *Meanwhile* (*The stage waits for you. When you ship, Cohorte asks you to
    confirm this answer.*).
- **Read-only form**: the questions and choices as plain text, *Cohorte takes this answer only in a terminal.*, no control.
- **Permission**: *An agent asks for a permission*, what it asks to run in the code face, and where it is answered.
- **Bar**: *Open the terminal*, quiet, on the left; the number left, then *Answer* ⌘⏎, violet, on the right. When only the
  terminal takes the answer, *Open the terminal* is the main button.

## Flows

- Open a ticket that asks: the Question tab is selected and nothing is chosen, the recommended choice included.
- One choice possible: the last one touched, choice or words, is the answer; the other is dimmed and said to be unused.
- Several choices possible: checked choices and words go together.
- Several questions: *2 of 3 left*, then *All 3 answered*; *Answer* sends them all together.
- From another tab, *Answer* leads to the Question tab and sends nothing.
- Answered elsewhere: a notice at the top of the tab says that nothing was sent and keeps the words, with *Dismiss*.

## Responsive

It is a desktop app: it holds at 720px wide, and the panel itself can be 360px. Measured on the panel. The right column goes
under the questions, the padding is 20px, the bar wraps, nothing overflows sideways.

## Data shown

Everything comes from Cohorte. What it does not publish is left out: the time of the question, a description, a header.
Every text is plain, never Markdown, never a link.

## Notes

- States to draw: question, several questions, read-only, permission, busy, sent, refused, answered elsewhere, terminal open.
- Not drawn, though the frame shows them: the explanation under the question, the surface beside the stage's name, the
  Activity and Changes tabs, *Sync* and the day's spend.
- Keyboard: Tab goes from question to question, arrows move inside radios, Space checks. The focus ring always shows, and
  opening the ticket never moves the focus into a field.
