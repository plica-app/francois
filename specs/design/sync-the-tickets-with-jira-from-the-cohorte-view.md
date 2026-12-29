# DESIGN BRIEF — Sync the tickets with Jira from the Cohorte view

**Goal:** one click in the Cohorte view's header brings the tickets up to date with Jira, and the header always says how
fresh they are.

**Design system:** Graphite & Signal, Figma `YEY4c6AiWq1bKYuaju9qdV`. Tokens only, both themes.

**Frames** (light; dark by the tokens). Only their **view header** belongs to this ticket:

- *Synced*: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-47766
- *Reading Jira*: https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=534-48293 (the group is `534:48636`)

Not built here, though drawn there: "$6.20 today", the ticket's tabs, its steps on one line, its footer.

## The header

```
Cohorte  ~/code/clinic-agenda        4 wait for you · 2 running   Synced 12 min ago   Sync   [New ticket N]
Cohorte  ~/code/clinic-agenda        3 wait for you · 2 running   Reading Jira… ◔            [New ticket N]
```

- 10px between items; 8px between *Reading Jira…* and its 16px running `StateIcon`.
- The text is `--type-small`, `--text-muted`. *Sync* is the shared `Button`, ghost, `sm`.
- *Reading Jira…* takes the place of the text and of the button.

## States

| State | Text | *Sync* |
|---|---|---|
| No project in view has a remote tracker | nothing | no |
| Synced | *Synced just now* · *12 min ago* · *3 h ago* · *2 d ago* (all projects: the oldest) | yes |
| Some projects never synced | *2 of 3 synced* | yes |
| Never synced | *Not synced yet* | yes |
| Running or waiting its turn | *Reading Jira…* and the icon | no |
| The last one failed | *Sync failed*, `--state-danger-text` | yes |

## Tooltips

- Text: one line per project, then *Counts the syncs started from Francois.*
- *Sync*: *Reads Jira again. Starts one Claude session.* / *Reads Jira again. Starts 3 Claude sessions, one after the other.*

## The failure line (in no frame)

The view's existing problem line, above the lanes: danger glyph, **project** · *Not synced with Jira*, the reason under it in
`--type-small` `--text-muted` with its line breaks, then *Try again*. One line per project that failed.

## Rules

- No new colour, no icon-only button, no confirmation. *New ticket* does not change.
- Under 760px of view width the time, *Not synced yet* and *2 of 3 synced* are hidden and open *Sync*'s tooltip instead.
  *Reading Jira…* and *Sync failed* always stay. The folder's path truncates first; the header never wraps, down to 720px.
- Focus goes from *Sync* to *Reading Jira…*, and back at the end if it is still there. The text is a polite live region.
