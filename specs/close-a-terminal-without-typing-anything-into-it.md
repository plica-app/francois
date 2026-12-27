---
feature_id: close-a-terminal-without-typing-anything-into-it
title: Close a terminal without typing anything into it
status: shipped
branch: feat/close-a-terminal-without-typing-anything-into-it
created: 2026-12-27
migrations: false
reviewed_base: 7c58feb6a01f13782037b59145972f3267a3eaee
reviewed_digest: bfd678b1b03f0744
---

# Close a terminal without typing anything into it

## 1. Goal & user story

On macOS and Linux, closing a session or project terminal types Enter and ⌃D into it just before it goes away.
A program waiting there for an answer may take that Enter as a yes. As a developer who closes a terminal, I
want it to receive only what I typed.

**Cause.** The writer returned by `portable-pty`'s `take_writer()` types a newline and the end-of-file character
when it is dropped (Unix only). `writer_of` in `src-tauri/src/shell/commands.rs` already avoids it with a plain
copy of the PTY's descriptor, but only when `Program::silent_close` is set. Cohorte terminals set it;
`shell_program`, which serves sessions and projects, does not.

## 2. Scope

**In:**

- Every way a session or project terminal goes away: closed by the user, its session removed or moved to
  another runtime, restarted, quitting Francois.
- One writer for every terminal of the `shell` domain, so that no future terminal can forget the option.

**Out (non-goals):**

- The account sign-in terminal (`src-tauri/src/account/login.rs`), which uses the same library writer.
- How a terminal is stopped: same hang-up, no new kill, no delay. The kill of the process group stays for
  Cohorte terminals only.
- Windows, where the library's writer types nothing.
- Upgrading or patching `portable-pty`.

**Effect on the product**

- changed: Open several real terminals in the session's folder; closing one stops what runs in it and types
  nothing into it.

## 5. CONTRACT (frozen)

None. `contract/shell-terminal.ts` does not change: same commands, payloads, events and error codes. No contract
file is written for this feature.

Internal to the core:

- `Program` (`shell/spawn.rs`) loses its field `silent_close`.
- `writer_of(master)` (`shell/commands.rs`) loses its parameter `silent`. On Unix it always returns a
  `File` over a close-on-exec copy of the master's descriptor. Elsewhere it returns `take_writer()`. A failure is
  still `PTY_ERROR`, *could not open shell input: …*.

## 6. Surface tasks

### core

Test first, in `shell/program_tests.rs` (`mod processes`, Unix). Write tests 1 and 2 while `silent_close` still
exists, with the value `shell_program` passes today (`false`): test 1 must fail before the fix.

1. Let `Stand` open its program for a given owner. For a session owner and for a project owner, a program that
   ignores the hang-up, records every byte it gets and was sent `yes` still holds exactly `yes` after the
   terminal went away through each of: `dispose`, `dispose_session` (session owner only), `restart`, `kill_all`.
   Same assertion with nothing typed: it holds nothing.
2. For both owners, an interactive shell (`/bin/sh -i`) with a program waiting for input in the foreground: after
   `dispose`, and after `kill_all`, the shell and the program are both gone. This proves that the hang-up alone
   is enough, without the ⌃D. It passes before and after the fix.
3. Remove `silent_close` from `Program`, its doc comment, `shell_program`, `cohorte/command.rs` (the value and its
   assertion) and the tests. Make `writer_of` always silent on Unix. Its comment says why: the library's writer
   types Enter and ⌃D when dropped.
4. `spawn_test_pty` (`shell/mod.rs`, `testutil`) takes its writer from `writer_of` too, so the tests use the
   production writer.
5. The existing Cohorte terminal tests keep passing with no other change.

If test 2 fails with the fix, stop and report it: do not add a kill to make it pass.

## 9. Acceptance criteria / DoD

- [x] C1 — A program waiting for an answer in a session or project terminal receives nothing I did not type,
      whichever way the terminal goes away (§6 test 1)
- [x] C2 — Closing a terminal or quitting Francois stops the shell and what runs in its foreground, as today
      (§6 test 2)
- [x] Cohorte terminals close as before: nothing typed, group killed after the grace period, quitting only hangs up
- [x] No terminal of the `shell` domain uses the library's own writer on Unix; `silent_close` is gone
- [x] The core tests are green, new tests first
- [x] `PIPELINE.md` commands.lint · typecheck · test green
- [ ] The core tests pass on Linux and Windows · pr-checks
- [ ] By hand on macOS: run `sh -c 'read a && echo "got $a" > /tmp/got'` in a session terminal, then close the
      terminal: `/tmp/got` is not written · runtime

## 10. Assumptions & open questions

- A program that ignores the hang-up *and* used to stop only because of the Enter or the ⌃D now stays alive after
  its terminal is closed, until it ends by itself or, if it is reading the terminal, until Francois quits. This
  is rare (`trap '' HUP`), and stopping it by typing into it is the bug itself.
- Nothing has been reproduced in the app yet. §6 test 1, red before the fix, is the reproduction.
- The sign-in terminal has the same fault when a sign-in is cancelled. It stays out and gets
  its own ticket (Enzo's decision at CP1).

## Rollback

- **Revert:** the merge commit. No data, no setting, no contract.

## Remediation
