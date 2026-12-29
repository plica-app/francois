---
feature_id: say-which-folder-the-cohorte-folder-field-wants
title: Say which folder the Cohorte folder field wants, and refuse one that cannot hold tickets
status: shipped
branch: feat/say-which-folder-the-cohorte-folder-field-wants
created: 2026-12-29
migrations: false
reviewed_base: c6c3e8635b93fbb869adf15ab8d1c168e609acc4
reviewed_digest: 1fa6482414466dbf
design_files:
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-47600
  - https://www.figma.com/design/YEY4c6AiWq1bKYuaju9qdV/?node-id=516-55080
---

# Say which folder the Cohorte folder field wants, and refuse one that cannot hold tickets

Follows `specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md` ("the list spec") and
`specs/say-clearly-why-the-cohorte-view-is-empty-or-stu.md` ("the empty-view spec").

## 1. Goal & user story

A developer whose tickets are not in the folder of the project's account must name the Claude folder that holds
them. Today the field does not say so, accepts any folder, and the Cohorte view then says *No Cohorte tickets*.
The field now says what it wants, offers the folder when Francois finds it, and refuses a folder that cannot be
right, so that the view shows the project's tickets the first time.

## 2. Scope

**In**

- The field's name, help text and example.
- Refusing a folder that is not a Claude folder, with the reason under the field.
- Offering the Claude folders of this computer that hold tickets for the project; one click selects one.
- A wrong folder saved earlier: said in the Cohorte view and under the field.
- *Choose…* opens in the home folder, with hidden folders visible on macOS.

**Out (non-goals)**

- Moving tickets from one folder to another.
- Selecting a folder without a click, or changing a saved wrong folder by itself.
- Searching the disk: only the places of FR-4 are looked at.
- The other folder pickers of the app, and hidden folders in the Windows and Linux pickers.

**Effect on the product**

- changed: Say, per project, which Claude folder holds its Cohorte tickets when it is not the one of the project's account; the setting says which folder it wants, with an example.
- added: Pick, in one click, the Claude folder of this computer where Francois found the project's Cohorte tickets.
- added: Read why a folder is refused for a project's Cohorte tickets: it is the project's own folder, it is not a Claude folder, or it does not exist.
- added: Read in the Cohorte view that the folder set for a project is not the right one, and go to the setting.

## 4. Data model

No new field, no migration. `cohorteDir` in `projects.json` keeps its meaning. A wrong value saved earlier stays
there until the user changes it.

## 5. CONTRACT (frozen)

### `contract/cohorte-tickets.ts`

```ts
export type CohorteProblem =
  | /* …the existing kinds, unchanged… */
  /** The project's own `cohorteDir` is not a Claude folder, or is gone. Nothing is read from it. */
  | { kind: 'wrongFolder' };

// CohorteProjectState: a `wrongFolder` project has read 'unavailable', revision 0, source 0, no `talks`.

// francois:cohorte:folders — the Claude folders of this computer that hold something for this project.
//   invoke('cohorte_folders', { projectId }) → Promise<CohorteFoldersResponse>
export interface CohorteFoldersRequest {
  projectId: ProjectId;
}
export interface CohorteFolder {
  /** Absolute. What to write in `cohorteDir`. */
  path: string;
  /** Its tickets for this project, epics and finished ones included. 0: only conversations. */
  tickets: number;
}
/**
 * In the order of FR-4, ≤ 8. [] when nothing was found, when the project does not use Cohorte, or when its own
 * folder already holds something for it. A folder that cannot be read is left out, never an error.
 * ok:false codes: 'PROJECT_NOT_FOUND' | 'INTERNAL'
 */
export type CohorteFoldersResponse = Result<{ folders: CohorteFolder[] }>;
```

### `contract/projects.ts`

```ts
// ProjectUpdateRequest.cohorteDir — the comment becomes: a string sets it, `null` clears it, omitted leaves it.
// The core trims it and expands a leading `~`. Anything but an existing Claude folder ⇒ 'INVALID_INPUT', with
// one of the sentences of spec §8 as `message`, and nothing of the update is written.

// francois:project:pickCohorteFolder — the native folder dialog, opened in the home folder; on macOS it shows
// hidden folders. No payload. null = cancelled. It writes nothing.
//   invoke('project_pick_cohorte_folder') → Promise<ProjectPickCohorteFolderResponse>
/** ok:false codes: 'INVALID_INPUT' (a place with no path) | 'INTERNAL' */
export type ProjectPickCohorteFolderResponse = Result<{ path: string } | null>;
```

No other shape changes. No new error code.

## 6. Functional requirements & surface tasks

- **FR-1 What a Claude folder is.** One rule, used by the write (FR-2) and by the reading (FR-3). First match wins:

  | The folder | Answer |
  |---|---|
  | is missing, not absolute, or not a directory | no: it does not exist |
  | is the project's own root | no: the project's own folder |
  | is the root of another registered project, the home folder, or a WSL distribution's home (`/root`, `/home/<name>`) | no: not a Claude folder |
  | is the folder of a Claude account of Francois, or `~/.claude` | yes |
  | contains a file `.claude.json` | yes |
  | is named `.claude` and has a file `.claude.json` beside it (the built-in folder, on any system or distribution) | yes |
  | anything else, a project's `.claude` included | no: not a Claude folder |

  - Folders are compared with their symlinks resolved, and as the registry compares roots (case included).
  - The roots and the home are refused before the markers are looked at: the home contains a `.claude.json`, and
    Cohorte run with a wrong folder can leave one in a project.
  - Existence only: no file is opened. The rule never asks whether there are tickets (C4).
- **FR-2 Refused at the write.** `project_update` with a `cohorteDir` that fails FR-1 answers `INVALID_INPUT` with
  the matching sentence of §8. Nothing is written. *Clear* (`null`) always works. An update without `cohorteDir`
  does not check the saved one: a project with a wrong folder can still be renamed.
- **FR-3 A wrong folder saved earlier.** When the core plans its groups, a project whose `cohorteDir` fails FR-1
  joins no group: no `cohorte` process is started on that folder, and its state is `unavailable` · `wrongFolder`.
  - It is checked again each time the groups are planned, so the existing *check* and registry changes are enough.
  - It adds no row, no count and no notification. *New ticket* is not offered for it, and its other actions are
    refused as for any project that is not read.
  - The account lookup of the empty-view spec does not run for it.
- **FR-4 Folders to offer.** `cohorte_folders` looks, one folder after the other, in:
  1. the folders of Francois's Claude accounts, the built-in one first, in registry order;
  2. the folders directly in the home whose name starts with `.claude` and that pass FR-1, by name;
  3. for a project inside WSL, the same as 2 in its distribution's home;
  4. the `cohorteDir` of the other projects, when it passes FR-1.

  - Two paths to one folder count once; the folder the project reads now is skipped; at most 8 are looked at.
  - No other folder of the home is touched: on macOS, looking into Documents or Downloads asks the user.
  - Each is answered as an account look is today: from the last state of its running stream, else by one
    `cohorte watch --all --json`, its first line read, then killed; 10 s at most each.
  - Nothing is looked at when the project does not use Cohorte or when its own folder already holds a ticket, a
    feature or a conversation for it.
  - One lookup at a time. Quitting ends the one that runs, and no process is left.
- **FR-5 The offer.** The settings page asks once per project shown, when the *General* tab is on screen, the
  project is in the Cohorte snapshot and its state is not `loading`; again when its `cohorteDir` changes. A late
  answer for another project is dropped. A click sends the existing `project_update` with the path, like
  *Choose…*. The offer goes away once the folder is selected.
- **FR-6 The field.** A refused path stays typed with its reason under it, as today. When nothing is refused and
  the saved folder is `wrongFolder`, the field shows the §8 sentence for it without being touched.
- **FR-7 The picker.** *Choose…* uses `project_pick_cohorte_folder`. On macOS it is an `NSOpenPanel` for one folder
  with `showsHiddenFiles` on, run on the main thread; elsewhere the existing dialog. Both open in the home folder.

### core

- `src-tauri/src/project/cohorte_dir.rs`: FR-1 as one pure function over (path, own root, other roots, home, account
  folders), and FR-2. The check moves from the payload parsing into the update, before the registry lock is taken.
- `src-tauri/src/project/cohorte_picker.rs`: FR-7. `Cargo.toml` gains `objc2`, `objc2-app-kit` and
  `objc2-foundation` for macOS only, at the versions already in `Cargo.lock`, with only the features the panel
  needs. `Cargo.lock` gains no new package.
- `src-tauri/src/cohorte/`: `folder.rs` separates the misplaced projects from the plan; `problem.rs` gains
  `WrongFolder`; the hub keeps the misplaced projects and adds them to the snapshot; new `offer.rs` for FR-4, sharing
  the one-shot read of `elsewhere.rs`. The read in flight can now belong to a look or to an offer, so what ends it
  at exit holds both. `commands.rs` gains `cohorte_folders`, `async` with its body in `ipc::blocking`.
- `cohorte/mod.rs` is at 988 lines: move its tests to `cohorte/hub_tests.rs` first (cap of 1000).
- Both commands are registered in `main.rs`. `project` still never imports `cohorte` for this.
- Tests: every row of FR-1, with a symlink to the root, a home that holds `.claude.json`, a project root that holds
  one, a project's `.claude` with a `settings.json`, a signed-out account's folder, a WSL home; FR-2 leaves the
  file unchanged, and a rename passes with a wrong folder saved; FR-3 starts no process, keeps the other projects,
  and recovers after a corrected folder; FR-4 for each place, a folder found twice, the current one skipped, a
  project that already has tickets, only a conversation, a failing folder beside a good one, the cap of 8, killed
  on stop; serde of the new shapes.

### frontend

- `src/lib/api.ts`: `cohorteFolders`, `projectPickCohorteFolder`.
- `src/features/projects/`: `CohorteFolderField.tsx` (name, help, offers, message), `cohorte-folder.ts` (pure: the
  message to show, the offer's words, when to ask), a hook for FR-5, `useProjectMutations.ts` (picker, one-click
  selection through the existing writer), `project-settings.css`.
- `src/features/cohorte/cohorte-problems.ts`: the words and button of `wrongFolder`.
- `src/lib/cohorte-talks.ts`: a `wrongFolder` project does not count as using Cohorte for *New ticket*, in the
  button, the `N` key, the palette and the form's project list.
- `src/demo/`: one project with a wrong folder, one offer, and an answer for both new commands.
- Tests: FR-5 (asked once, not while loading, asked again after a change, late answer dropped), FR-6 (refused, saved
  wrong, corrected), the offer's words for 0, 1 and several tickets, the card and the line of `wrongFolder` in both
  scopes, *New ticket* absent when the only project is misplaced, both wrappers.

### packaging

- Nothing.

### docs (lead)

- `CONVENTIONS.md`: a feature-map row.

## 8. Design brief

No new frame: the field exists, and the card is the one of frames 95 / L95 with other words.

**Field**, in Settings › project › General:

| Part | Words |
|---|---|
| Name | Claude folder for Cohorte tickets |
| Help | The Claude folder where Cohorte keeps this project's tickets, for example `~/.claude-perso`. Leave it empty to use the one of the project's account. |
| Offer | Found this project's tickets in `~/.claude-perso` · 12 tickets — button *Use this folder* |
| Looking | Looking for this project's tickets… |

- Offers sit under the input, one line each, path in Geist Mono. No tickets figure when it is 0; *1 ticket* for one.
- The buttons are ghost buttons, reachable by keyboard right after *Clear*. *Looking* appears only after the shared
  loading delay, and nothing is shown when nothing is found. Offers are announced (`role="status"`).

**Refusals**, under the field in the existing inline error style:

| Case | Sentence |
|---|---|
| The project's own folder | This is the project's own folder. Choose the Claude folder where Cohorte keeps its tickets, for example ~/.claude-perso. |
| Not a Claude folder | This is not a Claude folder. Choose the one where Cohorte keeps this project's tickets, for example ~/.claude-perso. |
| Missing or not a full path | This folder does not exist. Give the full path of a Claude folder, for example ~/.claude-perso. |
| Saved earlier, wrong | Cohorte keeps no tickets in this folder: it is not a Claude folder, or it is gone. Choose another one, or clear the field. |

**Cohorte view**, card and line, neutral glyph:

- Title: *The Cohorte folder is not the right one*
- Text: *This project reads its tickets in `<path>`, which is not a Claude folder or no longer exists. Choose the
  Claude folder that holds them in the project's settings.*
- Button: *Project settings*, which opens the project's *General* tab.

Both themes, tokens only. At 720px a long path truncates in the middle of the line, never the button; the full path
is in its tooltip.

## 9. Acceptance criteria / DoD

- [x] C1 — The field's name and help say it is the Claude folder that holds the project's Cohorte tickets, with an example
- [x] C2 — The project's own folder, and any folder that is not a Claude folder, is refused on leaving the field, with the reason under it; `projects.json` does not change
- [x] C3 — For a project with no ticket in its current folder, a Claude folder of this computer that holds some is offered, and one click selects it
- [ ] C3 — In the real app, with the tickets in `~/.claude-perso` and no such account in Francois, that folder is offered · runtime
- [x] C4 — A Claude folder with no ticket for the project is accepted
- [x] C5 — With a wrong folder saved earlier, the Cohorte view says it is not the right one, its button opens the setting, and *No Cohorte tickets* is not shown
- [x] C5 — No `cohorte` process is started on a wrong folder
- [ ] C6 — On macOS, *Choose…* shows `.claude-perso` in the home folder and it can be selected · runtime
- [ ] *Choose…* still opens a folder dialog on Windows and Linux · runtime
- [x] No `cohorte` process of a lookup is left after quitting
- [ ] The core tests pass on Windows · pr-checks
- [x] Every contract interface implemented exactly; each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green; `oversized-baseline.json` unchanged
- [x] The app starts on the demo fleet and the Cohorte view renders · runtime: smoke
- [ ] The field and the card hold at 720px wide, in both themes · runtime
- [x] User-facing copy in English

## 10. Assumptions & open questions

- Claude Code writes `.claude.json` in the folder `CLAUDE_CONFIG_DIR` names, and beside `~/.claude` for the built-in
  one. Seen on this computer for both; Francois's account code already relies on it.
- A folder that Cohorte used but where Claude Code never ran has no `.claude.json` and is refused.
- A Claude folder outside the home, or whose name does not start with `.claude`, is not offered unless it is an
  account of Francois or already set on another project. It can be typed or chosen.
- A project whose current folder already holds tickets gets no offer, even if another folder holds some too
  (standing decision 2026-12-26 · data).

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none lost. Folders chosen since stay valid for the earlier version.
- **Migration down:** none.

## Remediation

- 2026-12-29 — 2 findings, all fixed
