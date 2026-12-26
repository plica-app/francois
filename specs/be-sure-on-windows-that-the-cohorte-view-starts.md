---
feature_id: be-sure-on-windows-that-the-cohorte-view-starts
title: Be sure on Windows that the Cohorte view starts, stops and leaves nothing running
status: in-review
branch: feat/be-sure-on-windows-that-the-cohorte-view-starts
created: 2026-12-26
migrations: false
reviewed_base: e294b9a391324f273f7e7583c26d9bbf86c7490b
reviewed_digest: c669e064382ac958
design_files: []
---

# Be sure on Windows that the Cohorte view starts, stops and leaves nothing running

Follows `see-my-cohorte-tickets-and-how-many-wait-for-me` (FRAN-133). Its rules stand unless named here.

## 1. Goal & user story

The Cohorte view reads tickets from a background `cohorte watch`. The checks that start a stand-in, read it and
look for leftovers are compiled for Unix only. The team wants the same checks on Windows, and the known Windows
defects fixed, so that the view can ship there without users finding the problems.

## 2. Scope

**In**

- The process tests of `src-tauri/src/cohorte/` run on Windows, through a real `cohorte.cmd`.
- Fix: a Windows folder set for a WSL project wins over the distribution's own `CLAUDE_CONFIG_DIR`.
- Fix: on Windows a supervised child cannot start another process before it is in its job object.
- Fix: the header shortens a Windows home folder.
- The Windows result is obtained before review (§6, lead).

**Out (non-goals)**

- What the Cohorte view shows or does, other than the header path.
- A real WSL distribution in CI, and a manual pass on a Windows machine.
- The Linux half of a WSL stop: the three `in_the_distro_*` tests stay Unix-only, as does the symlink test in
  `lane.rs`.
- A new CI job or step: the Windows `rust` and `frontend` jobs already run `cargo test` and `npm test`.

**Effect on the product**

- changed: On Windows, the folder that holds a project's Cohorte tickets is respected for a project in a Linux environment, even when that environment names another one.
- changed: On Windows, the Cohorte screen shortens the path of a project in the user's home folder.

## 4. Data model & migrations

None.

## 5. CONTRACT (frozen)

No change to `contract/`: no command, event, type or error code is added or modified.

Internal interfaces that the tasks rely on:

- **Environment of a WSL watch with a Windows folder.** The `wsl.exe` child gets `FRANCOIS_COHORTE_DIR=<folder>`
  and `WSLENV` merged with `FRANCOIS_COHORTE_DIR/up`. It no longer sets `CLAUDE_CONFIG_DIR`.
- **`headerScope(rootPath: string | null, projectCount: number, home: string): string`**
- **`CohorteView({ home }: { home: string })`**

## 6. Requirements & surface tasks

- **FR-1 Folder in WSL.** The folder is applied *after* the login shell has read the distribution's profile:
  - *Windows folder:* the in-distro argv is `env -u COHORTE_RUN_ID sh -c <script> _ cohorte watch --all --json`.
    The script exports `CLAUDE_CONFIG_DIR` from `FRANCOIS_COHORTE_DIR`, unsets the private name, then
    `exec "$@"`. An empty or missing value makes it exit non-zero (`${FRANCOIS_COHORTE_DIR:?}`): the project
    then shows as unreadable and never reads another folder.
  - *Folder inside the distro* (`CLAUDE_CONFIG_DIR=<linux path>` in the argv) and *built-in account* (`-u`):
    unchanged.
  - The folder never becomes part of a script's text.
- **FR-2 No process outside the job.** On Windows `start_owned` creates the child suspended, attaches it to its
  job object, then resumes it. `CREATE_NO_WINDOW` is kept. If attaching or resuming fails, the child is killed
  and reaped, and the error is returned. Unix is unchanged, and so is the signature.
- **FR-3 Header.** `headerScope` uses `abbreviate(rootPath, home)` from `src/lib/path.ts` in place of its own
  regular expression: `C:\Users\ada\code\clinic` gives `~\code\clinic`. A root outside the home, or an unknown
  home, is shown whole. The tooltip keeps the full path.

### core

Production code:

- `cohorte/stream.rs`: FR-1. Split `watch_command` so that a test can give it the program that was resolved
  (for example `watch_command_with(key, program)`); `watch_command` still resolves on every spawn.
- `process_util/supervision.rs`: FR-2. `std::process::Child` gives no stable access to the main thread, so find
  the child's thread with a ToolHelp snapshot and call `ResumeThread` (`windows-sys` feature
  `Win32_System_Diagnostics_ToolHelp`; no new crate). `creation_flags` replaces earlier flags: pass both. Every
  handle is closed on every path.

Test support, `cohorte/testutil.rs`:

- `FakeCohorte` keeps its `sh` bodies on both systems. On Windows it also writes `cohorte.cmd`, which runs the
  script with Git Bash and passes `%*`. The launch finds that file with `resolve_program_in(<dir>, "cohorte")`
  and goes through `watch_command_with`, so the real launcher, arguments and environment are used. Unix keeps
  `/bin/sh <script>` (ETXTBSY).
- Git Bash is `bin\bash.exe` under the nearest ancestor of the `git` found on PATH. Never `bash` from PATH: on
  Windows that can be the WSL launcher. Not found ⇒ **panic** with a clear message, never a skip.
- Process ids recorded by a body are Windows ids on Windows (`/proc/<pid>/winpid`). `alive` / `wait_until_dead`
  hold a process handle opened while the process runs, so a reused id cannot give a wrong answer.
- Timings are wider on Windows, where a `.cmd` plus Git Bash is slow to start. No test depends on a start faster
  than 5 s there.

Tests:

- The `cfg(unix)` gates come off `stream.rs` `processes` and `mod.rs` `tests`. Only the three `in_the_distro_*`
  tests and the `lane.rs` symlink test keep one, each with a comment giving the reason.
  `a_worker_closes_the_piped_stdin_before_killing` runs on both.
- **Reading (C1):** through the launcher, a `hello` with tickets in several lanes, two of them waiting, and a
  real temp-directory root. Assert the exact ordered ids and lanes, that `needsYou` has exactly two rows, and
  that the stand-in received `watch --all --json` and the expected `CLAUDE_CONFIG_DIR`, without
  `COHORTE_RUN_ID`.
- **Stopping (C2):** at `Hub` level, once for `stop_all` and once for `apply` with an empty plan. The stand-in
  has a child of its own. Assert that every recorded process is alive before, and dead after.
- **WSL folder (C3), both systems:** run the argv from `bash` onwards, exactly as built for `wsl.exe`, with a
  temporary `HOME` whose `.bash_profile` exports another `CLAUDE_CONFIG_DIR` and puts a stand-in `cohorte` on
  PATH. Assert the folder it received for a Windows folder (already translated, for example `/mnt/c/cfg`) and
  for a folder inside the distro; that an empty private value starts no `cohorte`; and the `WSLENV` entry.
- **Job (FR-2), Windows:** the suspended child has done nothing after a pause (its marker file is absent), then
  runs once resumed; `terminate` ends its tree. The existing `supervision` tests stay green.
- `inside_wsl_the_distro_login_shell_runs_cohorte` is updated to FR-1.

### frontend

- `cohorte-list.ts`, `CohorteView.tsx`, `MainPaneBody.tsx` (passes `home`): FR-3.
- `cohorte-list.test.ts`: Windows home, macOS home, Linux home, a root outside the home, a sibling whose name
  starts like the home (`C:\Users\ada2`), an empty home, all projects.

### packaging

- Nothing.

### lead — the Windows result, before review

The developer agreed on 2026-12-26 that the build may do this, on this feature branch only:

1. Once the local checks are green, commit and push `feat/be-sure-on-windows-that-the-cohorte-view-starts`.
2. Run `gh workflow run ci.yml --ref feat/be-sure-on-windows-that-the-cohorte-view-starts`. The gate asks the
   developer to confirm each start; if it is refused, stop and say so.
3. Read the `rust (windows-latest)` and `frontend (windows-latest)` jobs. Fix what is red in the code or the
   test, and start again. Never add a `cfg(unix)`, an `#[ignore]` or an early return to make Windows green.
4. Record the run's URL and the number of `cohorte::` tests run on Windows in §10.

No pull request is opened at this step.

## 8. Design brief

No new screen, and no design file. The header keeps its layout, style and tooltip; only its text changes.

## 9. Acceptance criteria / DoD

- [x] C1 — On Windows, a check starts the stand-in through `cohorte.cmd`, reads tickets from it, and fails if the list or the number waiting is wrong
- [x] C2 — On Windows, quitting (`stop_all`) and removing the last Cohorte project each leave no process of the stand-in, and the check fails when one is left
- [x] C2 — On Windows, a supervised child runs nothing before it is in its job object
- [x] C3 — For a WSL project, the folder in the project's settings is the one Cohorte receives, whatever the login profile exports; checked on both systems
- [x] C4 — The header shows `~\code\clinic` for `C:\Users\ada\code\clinic`, and macOS and Linux paths under the home are shortened as before
- [x] C5 — The Windows jobs of `ci.yml` run these checks and are green, with the run's URL in §10; only the four tests named in §2 stay Unix-only in `src-tauri/src/cohorte/`
- [x] No file under `contract/` changes
- [x] Each surface's tests (TDD) green
- [x] `npm run quality`, `npm test` and `cargo test` green
- [x] User-facing copy in English

## 10. Assumptions & open questions

**Decided by the developer, 2026-12-26**

- The job-object gap is fixed here, although the code is shared with the other supervised processes.
- The WSL folder is proven with Git Bash, not with a real distribution.
- The Windows result is obtained before review, by pushing the branch and starting `ci.yml` on it.

**Assumptions**

- Not proven by any check: `wsl.exe` itself, and its translation of `C:\…` to `/mnt/c/…`. They belong to the
  person's check before a release.
- "Waiting count" is checked in the core as the number of `needsYou` rows. The badge derives from those rows in
  `cohorte-list.ts`, whose tests already run on Windows.
- Git Bash is already on the Windows runner. Running the core tests locally on Windows now needs Git for Windows.
- A Cohorte folder in one distribution for a project in another is not handled, as today.
- The home comparison is case-sensitive, as on the other screens.

**Windows run:** done (2026-12-26), green on the four `ci.yml` jobs, on commit `70ff2d4e`:
https://github.com/plica-app/francois/actions/runs/51949098987. 42 `cohorte::` tests passed on Windows
(read from the `rust (windows-latest)` log). `origin/main` was merged afterwards (`95a32b3b`, #320, which also
touches `cohorte/`); that merge commit has no Windows run of its own.

## Rollback

- **Revert:** revert the merge commit and ship a new version.
- **Data:** none.
- **Migration down:** none.

## Remediation

### 2026-12-26 — merge with origin/main

- 2026-12-26 — 3 findings, all fixed
