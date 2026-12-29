# DESIGN BRIEF — Say which folder the Cohorte folder field wants

**Goal:** the developer knows which folder the setting wants, gets it in one click when Francois finds it, and
reads why another one is refused.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. No new frame: the field exists in Settings ›
project › General, and the Cohorte view's card and line exist (`CohorteProblems.tsx`). Reuse both. The exact words
are in `specs/say-which-folder-the-cohorte-folder-field-wants.md` §8, which wins on behaviour and scope.

## Field

- Same row as today: name, input in Geist Mono, *Choose…* and *Clear*, help text.
- **Offers** under the input, one quiet line each: *Found this project's tickets in* path (Geist Mono) *· 12
  tickets*, then the ghost button *Use this folder*. No frame, no fill, no colour: an offer is not a state.
- No figure at 0 tickets; *1 ticket* for one. Paths in the home are shortened with `~`, the full path in the tooltip.
- **Refusal** under the field in the existing inline error style; the typed path stays.

## Field states

| State | Shown |
|---|---|
| Looking | *Looking for this project's tickets…*, only after the shared loading delay |
| Nothing found | nothing |
| One or several folders found | one line each, in the order received |
| Path refused | its reason, the offers stay |
| Wrong folder saved earlier | the reason at once, without touching the field, and the offers |
| Folder selected | the path in the input, no offer, no reason |

## Cohorte view

- *The Cohorte folder is not the right one*: the existing card when nothing is listed, the existing line above the
  lanes otherwise. Neutral glyph, one button, *Project settings*.
- The project gets no *New ticket* while its folder is wrong.

## Both themes, keyboard, width

- Tokens only. Everything holds in dark and light.
- Tab order: input, *Choose…*, *Clear*, then each *Use this folder*. Offers are announced (`role="status"`).
- At 720px the path truncates, never the button.
