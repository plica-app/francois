---
feature_id: end-an-account-sign-in-without-typing-anything-i
title: End an account sign-in without typing anything into it
status: shipped
branch: feat/end-an-account-sign-in-without-typing-anything-i
created: 2026-12-27
migrations: false
reviewed_base: 1d911b4bbccd4ebc57aa128266dac286314bea89
reviewed_digest: 0232807b754787ae
---

# End an account sign-in without typing anything into it

## 1. Goal & user story

On macOS and Linux, when the terminal that signs a Claude account in goes away, Francois types Enter and ⌃D into
it. A sign-in waiting for an answer may take that Enter as a yes. As a developer who cancels a sign-in, I want it
to receive only what I typed.

**Cause.** `spawn_login` (`src-tauri/src/account/login.rs`) takes its writer from `portable-pty`'s `take_writer()`.
On Unix, that writer types a newline and the end-of-file character when it is dropped. The `shell` domain had the
same fault and now uses `writer_of` (`src-tauri/src/shell/commands.rs`), a plain copy of the PTY's descriptor
(`close-a-terminal-without-typing-anything-into-it`, FRAN-186).

## 2. Scope

**In:**

- Every way the sign-in terminal goes away: cancelled, succeeded, failed or refused, timed out, its account
  removed, quitting Francois. All of them drop the same `LoginHandle`. New sign-ins and re-logins are both covered.
- One writer for the whole core, shared by `shell` and `account`.

**Out (non-goals):**

- How a sign-in is stopped: same hang-up, no new kill, no delay.
- Which folder is deleted, and when: `disposable_dir` does not change.
- The Codex, Grok and Gemini sign-ins, which run without a terminal.
- The Remote Control and cloud adoption terminals: they never take a writer, so they never type.
- Windows, where the library's writer types nothing.
- Upgrading or patching `portable-pty`.

**Effect on the product**

- changed: Sign in to Claude, ChatGPT (Codex), Google (Gemini) and xAI (Grok), or add a key for another compatible
  provider; cancelling a Claude sign-in stops it and types nothing into it.

## 5. CONTRACT (frozen)

None. `contract/multi-account.ts` does not change: same commands, payloads, events and error codes. No contract
file is written for this feature.

Internal to the core:

- New leaf module `src-tauri/src/pty_util.rs`, declared `pub(crate) mod pty_util;` in `lib.rs`. It names no other
  domain of the crate. It holds one function, moved from `shell/commands.rs`:
  `pub(crate) fn writer_of(master: &(dyn portable_pty::MasterPty + Send)) -> std::io::Result<Box<dyn Write + Send>>`.
  On Unix it returns a `File` over a close-on-exec copy of the master's descriptor. Elsewhere it returns
  `take_writer()`.
- `shell::commands::writer_of` is gone. Each caller turns the error into its own `PTY_ERROR`, with today's messages:
  *could not open shell input: …* and *could not open login input: …*.

Why a leaf: `shell` already depends on `account`, so `account` calling `shell` would be a new module cycle, which
the quality gate refuses (`domain-cycle`).

## 6. Surface tasks

### core

Test first, Unix only, with a stand-in for `claude` (`/bin/sh -c …`), as `shell/program_tests.rs` does. No test
runs the real `claude`.

1. Make the sign-in testable, with no change of behaviour:
   - split `spawn_login`: it builds the `claude` command, and an inner function opens the PTY, spawns a given
     `CommandBuilder` and returns the `LoginSpawn`;
   - `cancel_login_for_account` and `cancel_all_logins` share one helper that takes the in-flight login out of
     `AccountInner`, marks it settled and discards it, so that quitting is testable without an `AppHandle`.
2. Test, red before the fix: a stand-in that ignores the hang-up and records every byte it gets, outside the
   config folder. It was sent `yes`, or nothing. It still holds exactly that after the login went away through
   each of: `discard` then drop (cancel, timeout, failure), hang-up then drop (success), the removal of its
   account, the quit helper.
3. Test, green before and after the fix: a stand-in waiting for an answer that does not ignore the hang-up is gone
   after `discard` and after the quit helper. The folder of a new sign-in is deleted; the folder of a re-login
   (`existing`) stays.
4. Move `writer_of` to `pty_util.rs` with its comment (the library's writer types Enter and ⌃D when dropped), and
   use it in `shell/commands.rs`, `shell/mod.rs` (`testutil`) and `account/login.rs`.
5. The existing `shell`, `cohorte` and `account` tests keep passing with no other change.

If test 3 fails with the fix, stop and report it: do not add a kill, and type nothing, to make it pass.

The build lead, outside the surface: add `pty_util.rs` to the list of cross-cutting helpers in `CONVENTIONS.md`
§Code layout, and tick the `account/login.rs:136` line of `specs/refactor-backlog.md`.

## 9. Acceptance criteria / DoD

- [x] C1 — A sign-in waiting for an answer receives nothing I did not type when I cancel it (§6 test 2)
- [x] C2 — Nothing is typed into a sign-in that succeeds, takes too long, or is open when Francois quits
      (§6 test 2)
- [x] C3 — Cancelling a sign-in or quitting Francois stops it and deletes the unfinished account's folder, as
      today; a re-login's folder is kept (§6 test 3)
- [x] No terminal of the core uses the library's own writer on Unix: `take_writer` appears only in `pty_util.rs`,
      in its non-Unix branch
- [x] No new module cycle; `cycle-baseline.json` is unchanged
- [x] The core tests are green, new tests first
- [x] `PIPELINE.md` commands.lint · typecheck · test green
- [ ] The core tests pass on Linux and Windows · pr-checks
- [ ] By hand on macOS: start adding a Claude account, cancel on the first screen; no `claude` process of that
      sign-in is left, and its folder under the app's `accounts/` is gone. Same check when quitting Francois
      instead of cancelling · runtime

## 10. Assumptions & open questions

- The hang-up alone is expected to stop the real `claude`: it is already all that Remote Control and cloud
  adoption send to theirs. It has not been checked on a real sign-in screen; the by-hand line of §9 does it.
- A sign-in that ignores the hang-up *and* used to stop only because of the Enter or the ⌃D now stays alive until
  it ends by itself or Francois quits. Stopping it by typing into it is the bug itself. Same choice as FRAN-186.
- The fault has not been reproduced in the app. §6 test 2, red before the fix, is the reproduction.

## Rollback

- **Revert:** the merge commit. No data, no setting, no contract.

## Remediation
