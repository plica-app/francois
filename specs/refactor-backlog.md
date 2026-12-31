# Codex integration audit — 2026-09-30

User authorized a complete Codex feature audit and fixes. Preserve native account isolation, actual protocol behavior, and distinguish deterministic from live validation.

## frontend
- [ ] LOW · src/demo/cohorte-confirm-demo.ts:2 · quality · the header comment says the module is imported only by `demo.ts`, but its importer is `cohorte-demo.ts`: name that file in the comment · deferred:decide-with-a-button-not-a-terminal
- [x] LOW · src/lib/cohorteStore.ts:710 · quality · `decide()` leaves a `failed` hand in place, so after a refused decision, opening the terminal with *Correct…* keeps the old refusal beside it: clear `hand` when `hand.phase === 'failed'`, test that `decide` after a refused decision clears its message · deferred:decide-with-a-button-not-a-terminal
- [ ] LOW · src/features/cohorte/CohorteRepair.tsx:24 · quality · also count `s.requests[key]?.status === 'busy'` in `answering`, as `CohorteActions.tsx:21` does, so *Repair* is disabled while a question answer is being sent, with a test · deferred:see-what-there-is-to-decide-in-a-decide-tab
- [ ] LOW · src/lib/cohorteChangesStore.ts:168 · quality · do not start the hold in `changesShown` when the page is already drawn (view left during the first ticket read) · deferred:see-what-there-is-to-decide-in-a-decide-tab
- [ ] LOW · src/lib/cohorte-requests.ts:15 · quality · the space after `=` is missing in the `NOT_CONFIRMED` declaration: write `NOT_CONFIRMED = '…'` · deferred:answer-a-question-or-a-permission-request-with-a
- [x] MEDIUM · src/lib/cohorte-requests.ts:150 · quality · words or choices changed after *still waits* are dropped with no notice when the request then disappears: for a `taken` draft edited since, return a notice holding them whose message does not say "Nothing was sent", keep the silent drop for an unedited one, with a test · deferred:answer-a-question-or-a-permission-request-with-a
- [ ] LOW · src/features/cohorte/cohorte-decide.ts:202 · quality · when `decide.since` differs from `ask.since`, the ask is one the tab does not hold and nothing is being read, the Decide tab is listed but can draw nothing: draw the `unreadable` line or leave the tab out, with a test · deferred:see-what-there-is-to-decide-in-a-decide-tab
- [ ] LOW · src/features/cohorte/CohorteFlow.tsx:68 · quality · the actions block remounts when the current stage moves and keyboard focus inside it drops to the body: carry focus to the new instance, or to the flow region, with a test on the pure focus decision · deferred:take-pause-or-stop-a-ticket-from-the-view
- [ ] LOW · src/features/cohorte/CohorteActions.tsx:72 · quality · link the stop warning to the confirm group or to Cancel with `aria-describedby` and a `useId` id on `.cohorte-actions__confirm` · deferred:take-pause-or-stop-a-ticket-from-the-view
- [ ] LOW · src/features/cohorte/cohorte-actions.ts:74 · quality · add the missing space after `=` in the `FailureView` type declaration (`export type FailureView = …`) · deferred:take-pause-or-stop-a-ticket-from-the-view
- [ ] LOW · src/features/sessions/RosterRow.tsx:114 · quality · Delete the local `AttentionNote` copy and import it from `./AttentionNote`, so the two cannot drift apart · deferred:show-waiting-cohorte-tickets-in-needs-you-of-the
- [ ] LOW · src/features/notifications/notifications.ts:61 · quality · capture the `onAction` handler in the notifications tests and add the case: after an approval banner for session s1 and then a ticket banner, an action with no `extra` opens s1 (FR-7: a ticket never becomes `lastNotifiedSessionId`) · deferred:notify-me-when-a-cohorte-ticket-starts-waiting-f
- [ ] LOW · src/features/notifications/notifications.ts:109 · quality · in FRAN-185, return early from the session fallback when `extra.ticketId` is present and route to the ticket (a ticket banner's click would open the last notified session; latent, desktop reports no click today) · deferred:notify-me-when-a-cohorte-ticket-starts-waiting-f
- [x] LOW · src/features/cohorte/cohorte-problems.ts:118 · quality · write `names: [` with a space after the colon · deferred:say-clearly-why-the-cohorte-view-is-empty-or-stu
- [x] LOW · src/features/cohorte/CohorteAskBlock.tsx:13 · quality · add the missing space after `?` in the class ternary · deferred:say-clearly-why-the-cohorte-view-is-empty-or-stu
- [ ] LOW · src/features/cohorte/cohorte.css:190 · quality · check a *Lead waits for your reply* row with a detail, all projects, 400px column; if the key is cut or the detail's ellipsis clipped, add `flex-shrink: 0` to a keyed `.cohorte-row__id` and keep the detail's `12ch` minimum for checkpoint details only · deferred:read-at-a-glance-what-each-cohorte-ticket-asks-o

- [x] CRITICAL · src/lib/runtimeCapability.ts:69 · bug · Reconcile Codex capabilities with the native supported ceiling and add tests for enabled native features and disconnected requests.
- [x] CRITICAL · src/features/permissions/PermissionsModal.tsx:41 · bug · Separate native approval replies from Claude persistent rules editing; gate the palette and Git auto-approval setting on actual support.
- [x] HIGH · src/features/mcp/useMcpServers.ts:46 · bug · Prevent hydration from overwriting newer live MCP events; fix the same race in useSessionMcp.ts.
- [x] HIGH · src/features/profiles/profiles.ts:271 · bug · Explain replacement prompts and runtime-specific arguments accurately for Codex profiles.
- [x] HIGH · src/features/cloud-sessions/AdoptCloudSessionModal.tsx:159 · bug · Select an eligible Claude account explicitly and preserve the same account across list, resolve and adopt.

## core — resources and accounts

- [x] CRITICAL · src-tauri/src/session/mcp.rs:264 · bug · Discover Codex MCP from its effective account/project native config, not Claude files; route detail/attach/detach/reconnect to native configuration and real reload.
- [x] CRITICAL · src-tauri/src/account/codex.rs:35 · bug · Safely inherit shared Codex configuration/resources while retaining isolated authentication and sessions and preserving account overrides; restrict registry.rs Claude mirror to ClaudeCodeOauth.
- [x] HIGH · src-tauri/src/session/skills.rs:309 · bug · Discover native Codex skills, preserve enabled/path/scope/plugin metadata and invoke them through Codex skill syntax; enable disabled skills through native configuration.
- [x] HIGH · src-tauri/src/account/commands.rs:846 · bug · Atomically reserve Codex login and release reservation on all exits; kill/reap timed-out children and emit login failures.

## core — native session adapter

- [x] CRITICAL · src-tauri/src/session/adapter/codex/native/runtime.rs:248 · bug · Apply profile replacement prompts and support vetted Codex config arguments or reject explicitly; select actual plan collaboration mode.
- [x] HIGH · src-tauri/src/session/adapter/codex/native/events.rs:212 · bug · Project collaboration agents, child transcripts, command progress, reasoning and compaction items using real lifecycle states.
- [x] HIGH · src-tauri/src/session/adapter/codex/native/notifications.rs:165 · bug · Use native context window and token breakdown for metrics, retaining unknown cost and preventing double counts.
- [x] HIGH · src-tauri/src/session/commands/turn.rs:224 · bug · Route native compaction, preserve clear/reconnect/resume continuity, qualify stop and questions with deterministic native peer.
- [x] HIGH · src-tauri/src/session/adapter/codex/native/events.rs:279 · bug · Normalize canonical macOS cwd aliases; existing Rust test fails on /var versus /private/var.

## shared
- [x] LOW · CONVENTIONS.md:298 · quality · the feature-map row has two parentheticals side by side and the `CohorteProblem` reasons read as part of the loading state — move the `CohorteProblem` parenthetical right after "says why, per project", then the loading-state clause · deferred:say-clearly-why-the-cohorte-view-is-empty-or-stu

- [x] CRITICAL · contract/multi-provider-seam.ts:101 · bug · Update stale exec capability baseline and synchronized backend matrix only for features actually integrated.

## Backlog antérieur conservé

# Refactor backlog

Deferred, non-blocking findings parked at a SHIP verdict. Each entry is tagged
`deferred:<feature-id>` and carries its own `file:line` · severity · concrete fix, so it can be
picked up by `/refactor` without re-reading the original review report.

## deferred:session-attachments

Parked at the `/review` SHIP verdict (2026-07-30). None are CRITICAL/HIGH or security. The one
MEDIUM finding from that review (missing `is_absolute()` guard in `ingest_path`) was **not** deferred
— it is being fixed in the same cycle.

- **[LOW]** `src-tauri/src/session/attachments/paths.rs:59` (`attachment_kind_for_name`) /
  `contract/session-attachments.ts:136` · quality · a clipboard paste whose mime maps to an extension
  outside the FR-5 allowlist (e.g. `image/bmp` → `.bmp` via `extension_for_mime`) is classified
  `kind: "file"` even though FR-6 treats it as a pasted screenshot, so it never gets an asset-scope
  thumbnail grant (`asset_scope.rs` filters on `kind == "image"`). → **Fix:** either drop
  `bmp`/similar from `extension_for_mime`'s fallback set (normalize unknown mimes straight to `png`)
  or extend the FR-5 image-extension list in both the contract and `paths.rs` to include them,
  keeping the two in sync.

- **[LOW]** `src/features/conversation/attachments.ts:1024-1028` (`refusalLine`) · quality · the
  `ATTACHMENT_TOO_LARGE` single-failure branch computes `size` via a ternary on `bytes === undefined`
  and then immediately re-branches on the same condition to pick the return string, duplicating the
  check. → **Fix:** collapse to one branch (`return bytes === undefined ? … : …`) and drop the
  intermediate `size` variable.

## deferred:agent-tab

Parked at the round-2 `/review` SHIP verdict (2026-07-29). None are CRITICAL/HIGH or security.

- **[MEDIUM]** `src/features/agents/agent-tab.ts:14` (and `:83`) · quality · `agentTabId` returns
  plain `string` (not the `` `agent:${string}` `` literal type) and `mainTabAfterClose` returns plain
  `string` (not `MainTab`), forcing five unchecked `as MainTab` / `as typeof mainTab` casts at every
  call site (`src/lib/store.ts:259,268,274,300`, `src/app/App.tsx:404`) instead of the compiler
  proving the value is a valid `MainTab`. A typo in `TAB_PREFIX` or a bad return elsewhere would
  compile silently. → **Fix:** type ``agentTabId(agentId: string): `agent:${string}` `` and change
  `mainTabAfterClose`'s signature to `(current: MainTab, closedIds: string[] | null): MainTab` (it
  already only ever returns `current` or the literal `'session'`), then drop the five
  `as MainTab` / `as typeof mainTab` casts.

- **[LOW]** `src/app/App.tsx:655` · spec-violation (design) · `specs/agent-tab.md` §8 says an agent
  tab uses "the same `tabStyle` as the built-in tabs (11px, `0.14em` letter-spacing, 700, 2px bottom
  border …)" as its baseline (the name segment alone is exempted from letter-spacing/upper-case) —
  `AgentTabChip`'s style sets `fontWeight: 500`, not `700`. → **Fix:** change `fontWeight: 500` to
  `fontWeight: 700` in `AgentTabChip`'s style object.

- **[LOW]** `src/features/agents/AgentView.tsx:216` · spec-violation (design) · §8's "Notice row"
  spec is `· glyph … + text …, font-size: 10.5px, padding: 2px 0`; the row's wrapping `div` has no
  `padding` at all. → **Fix:** add `padding: '2px 0'` to the notice row's outer `div` style in
  `AgentBlockRow`.

- **[LOW]** `src/features/agents/AgentView.tsx:194` · spec-violation (design) · §8's "Empty" state
  spec is `no activity yet …, centered, var(--text-faint)`; the div is rendered as a plain flow child
  of the scroller (`display:flex; flexDirection:column`, no `alignItems`/`justifyContent: center` on
  the scroller and no `textAlign: center` on the div), so it renders top-left rather than centered.
  → **Fix:** either wrap the empty-state branch in a centering container (`flex:1, display:flex,
  alignItems:center, justifyContent:center`) or add `alignItems: 'center', justifyContent: 'center'`
  conditionally to the scroller when `state.blocks.length === 0`.

## deferred:session-worktree

_(un-parked 2026-07-30 — both findings moved back to `specs/session-worktree.md` § Remediation round 7
and run through `/fix`; see that spec for current status.)_

## deferred:test-flake — store tests near the vitest default timeout

_(parked 2026-07-30 during `/fix session-attachments` round 5. **Not caused by that feature** — it
touches none of the modules involved. Recorded here rather than as a Remediation item so it does not
re-trigger that feature's fix loop.)_

- **[LOW]** `src/lib/projectsStore.test.ts`, `src/lib/overviewStore.test.ts`, `src/lib/theme.test.ts`
  · quality (flake) · the "empty storage" defaults tests each pay a cold `resetModules` + dynamic
  import transform cost and land close to vitest's 5000 ms default `testTimeout` (observed 4072 ms,
  4106 ms, 1704 ms). Under machine load one can cross it, so the suite fails intermittently with no
  code change. Observed twice on 2026-07-30 (once 1/921, once 2/921) and **not reproduced in 5
  consecutive clean runs** either side, which is what makes it a flake rather than a regression — and
  also what makes it dangerous: it will surface as a red CI run on an unrelated PR.
  → **Fix:** give those tests an explicit generous `testTimeout`, or warm the dynamic import once in
  a `beforeAll` so the transform cost is not inside the timed assertion.

## deferred:session-attachments — SHIP-round leftovers (review round 7)

_(un-parked 2026-07-30 — all three findings moved back to `specs/session-attachments.md`
§ Remediation round 8 and run through `/fix`; see that spec for current status.)_

## deferred:self-update

Parked at the `/review` SHIP verdict (2026-07-31, round 2). Both are LOW, neither is security-typed,
and both are in the core surface. Recorded here rather than as `## Remediation` items in
`specs/self-update.md` so they do not re-trigger that feature's fix loop.

- **[LOW]** `src-tauri/src/update/check.rs:122` · quality · `fetch_release_notes(&latest)` fires the
  GitHub request with the raw, unvalidated registry `latest` string before `check_from_parts`
  (line 123) validates it is a parseable version triple, so a malformed or hostile registry response
  spends a network round-trip building a URL from unsanitized data before format validation.
  → **Fix:** call `is_newer`/`version_key` (or move the `check_from_parts` validation) before
  `fetch_release_notes`, skipping the notes fetch entirely when `latest` does not parse.

- **[LOW]** `src-tauri/src/update/commands.rs:101,107` · quality · the LOCK ORDER comment above
  line 105 states "the engine is read FIRST", but `state.begin_apply()` (an update-state touch) runs
  at line 101, before `engine.running_count()` at line 107. Harmless in practice — `begin_apply` is a
  bare atomic CAS, not a held lock — but the comment misdescribes the actual order and will mislead
  the next reader auditing for deadlock.
  → **Fix:** reword the comment to note `begin_apply` is a lock-free CAS and does not count as
  "touching" `UpdateState`'s mutex, or reorder the two calls to literally match the comment.

## deferred:notifications

Parked at the `/review` SHIP verdict (2026-08-01). Neither is CRITICAL/HIGH or security.

- **[MEDIUM]** `src/features/notifications/notifications.ts:142-149` (`handleNotificationAction`) ·
  spec-violation · calls `setActiveSessionId(sessionId)` for any non-null `extra.sessionId` /
  `lastNotifiedSessionId` without checking the session still exists, contradicting spec §7's row
  "Session removed right after a fire → … window is raised, selection unchanged (FR-13)"; no test
  covers this row. → **Fix:** before calling `setActiveSessionId`/`setFocusedPane`/`setMainTab`,
  verify `useStore.getState().sessions.some(s => s.id === sessionId)` and skip selection (still call
  `focusFrancois()`) when it doesn't; add a unit test seeding a `lastNotifiedSessionId`/
  `extra.sessionId` absent from `sessions` and asserting `activeSessionId` is unchanged.

- **[LOW]** `src/features/notifications/NotifyMutedChip.tsx:14` · quality · design brief §1 specifies
  "One `<span>`, inline" for the muted chip but the component renders a `<button>` (harmless — follows
  the `AccountChip` precedent and is more accessible, but diverges from the frozen design doc's
  literal element choice). → **Fix:** either update `specs/design/notifications.md` §1 to say
  `<button>` (matching `AccountChip`'s established status-bar-chip pattern) or note the deliberate
  deviation in a comment.

## deferred:open-in-vscode

Parked at the `/review` SHIP verdict (2026-08-04). Both are LOW, quality-only, non-security.

- **[LOW]** `src-tauri/src/editor/mod.rs:364-377` · quality · `cached_or_probe` holds the cache
  `Mutex` guard for the entire synchronous `probe()` call (a filesystem walk across every `PATH`
  dir × `PATHEXT` ext × 4 editors), unlike the `wsl.rs` `WSL_UNC_ROOTS`/`WSL_HOMES` pattern it says
  it mirrors, which releases the lock before the impure probe and only reacquires it to write the
  result. → **Fix:** drop the guard before calling `probe()`, then reacquire to write
  `*guard = Some(...)` on success, matching `wsl_unc_root`'s discipline so concurrent probes don't
  serialize on filesystem I/O.

- **[LOW]** `src-tauri/src/editor/mod.rs:485-496` · quality · `session_open_in_editor`'s
  `SESSION_NOT_FOUND` branch (when `engine.cwd_of` returns `None`) has no test coverage — the
  module's own comment explains `editor`'s tests can't build a `Session` because
  `session::testutil::test_engine_with` is private to the `session` module tree, but sibling modules
  like `session/worktree/tests.rs` cover the identical branch by splitting an
  `_impl(engine: &Engine, ...)` inside `session`'s own tree. → **Fix:** either move the
  `SESSION_NOT_FOUND` check + a thin `open_in_editor_command_impl(engine: &Engine, ...)` into
  `session/` (where `test_engine_with` is reachable) so it's pinned by a test, or export a minimal
  test-only `Engine` builder the `editor` module can use.

## deferred:multiple-shells

Parked at the `/review` REVISE verdict (round 1, 2026-08-04). None are CRITICAL/HIGH or security.

- [ ] LOW · src-tauri/src/shell/mod.rs:275-277 · quality · `at_cap` check-then-act with no lock held across spawn+insert lets two racing `shell_create` calls momentarily exceed the FR-2 6-shell cap; hold the registry lock across the check and the insert · deferred:multiple-shells
- [ ] LOW · src-tauri/src/shell/mod.rs:492 · quality · doc comment claims a wsl-filesystem runtime-switch call site exists for `dispose_session_shells`, but only `session::session_remove` calls it; correct the comment or add the missing call site · deferred:multiple-shells
- [ ] LOW · src-tauri/src/shell/mod.rs:146 · quality · `PtyHandles` fields marked `pub(crate)` though only accessed from `shell::commands` and `shell` itself; drop `pub(crate)`, rely on child-module access like `Shared` does · deferred:multiple-shells
- [ ] LOW · src/features/shell/shellStore.ts:15-30 · quality · `shells`/`activeShellId`/`unread` records have no cleanup on session removal, leaking entries for the app's lifetime (pre-existing leak in the state this replaced); clear the three records for a `sessionId` on session removal · deferred:multiple-shells

### SHIP-round leftovers (review round 3, 2026-08-04)

Parked at the `/cohorte-review` SHIP verdict. All LOW, quality-only, non-security — never open
`## Remediation` items.

- [ ] LOW · src-tauri/src/shell/commands.rs:258-311 · quality · `shell_ensure`'s three branches each rebuild an identical `ShellEnsureData` block; extract a private `build_ensure_data(reg, session_id, shell_id)` helper and call it from all three sites · deferred:multiple-shells
- [ ] LOW · src-tauri/src/shell/mod.rs:1012 · rule · file is 1012 lines, past the ~1000-line ceiling in CONVENTIONS.md §Code layout; move the `Registry` impl block and its tests into a child module `shell/registry.rs`, leaving `mod.rs` the shared data model + `dispose_session_shells`/`kill_all_shells` · deferred:multiple-shells
- [ ] LOW · src/features/shell/ShellStrip.tsx:105 · quality · the inline-rename `<input>` has no `maxLength`, so typing past 40 chars is accepted then silently truncated by the core on commit (FR-4), producing a visible shrink after `⏎`; add `maxLength={40}` · deferred:multiple-shells
- [ ] LOW · src/features/sessions/useSessionFleetSync.ts:74 · test-coverage · the `useShellStore.getState().removeSession(id)` call site (FR-9) is never asserted — only `removeSession` in isolation is; extend a session-removal test to assert the roster/active-id/unread records are empty after `onRemoved` · deferred:multiple-shells
- [ ] LOW · src/demo/demo.ts:211 · quality · `case 'session_remove': return ok(null)` never drops the session from `sessions[]` nor purges `demoShells[sessionId]`, so the demo fixture does not mirror FR-9's cleanup (pre-existing, README-capture fixture only) · deferred:multiple-shells

## deferred:split-session

Parked at the `/cohorte-review` SHIP verdict (2026-08-05, round 2). Neither is CRITICAL/HIGH or security.

- [ ] MEDIUM · src/features/notifications/notifications.ts:157 · quality · `handleNotificationAction` calls `setActiveSessionId(sessionId)` directly instead of routing through the focused-side pattern every other session-assignment entry point uses, so a notification click while split lands the session in an inert unfocused left pane (or swaps panes without moving `focusedSide`); use `if (splitSessionId !== null && focusedSide === 'right') openInRightPane(sessionId); else { setActiveSessionId(sessionId); setFocusedSide('left') }` and add a split-mode test · deferred:split-session
- [ ] LOW · src/features/usage/LayoutToggle.tsx:1 · rule · the split-session titlebar entry point (FR-9/FR-10) lives under the unrelated `usage` feature folder, against CONVENTIONS.md §Code layout; move it to `src/app/` beside `SplitPane.tsx`/`RightRail.tsx` along with the `.layout-toggle`/`.titlebar-divider` rules from `usage.css` · deferred:split-session

## deferred:webview-hardening

Logged per spec §2/§6 non-goal (explicit — not a review finding). Not fixed here; a 34-file diff
would swallow the fonts/CSP commit pair this feature exists to ship.

- **[LOW]** 84 inline `style={{}}` occurrences across 34 files in `src/features/**` and `src/app/`
  · `CONVENTIONS.md` §Code layout violation ("Styling is per-feature CSS + classNames, never inline
  `style={{}}`") · this is also the reason `specs/webview-hardening.md`'s CSP (`app.security.csp`)
  keeps `style-src 'unsafe-inline'` rather than the tighter `style-src-elem`/`style-src-attr` split —
  see that spec's FR-9. → **Fix:** migrate each inline `style` object to a `<feature>.css` BEM-lite
  class per `CONVENTIONS.md` §Code layout, file by file; once none remain, `style-src-attr 'none'`
  becomes viable and `webview-hardening`'s CSP can be revisited.

## deferred:cloud-sessions

Parked at the `/cohorte-review` SHIP verdict (2026-08-11, round 2). Both LOW, quality-only, non-security.

- [ ] LOW · src-tauri/src/session/cloud/auth.rs:81 · quality · resolve Bedrock/Vertex/base-URL env through the account-scoped mechanism `account_env` uses, once accounts carry provider config · deferred:cloud-sessions
- [ ] LOW · src-tauri/src/session/cloud/api.rs:1-1028 · rule · file is 1028 lines, over the ~1000-line cap in CONVENTIONS.md §Code layout; split the ref-normalizer/repo-matching pure helpers (normalize_cloud_ref, remote_slug, repo_matches, timestamp parsing) plus their tests into a sibling module (cloud/refs.rs), leaving api.rs the HTTP calls and response mapping · deferred:cloud-sessions
- [ ] LOW · src/features/cloud-sessions/AdoptCloudSessionModal.tsx:146-149 · quality · pick() sets ref/resolved but never updates cursor, so ArrowDown/ArrowUp right after a mouse pick restarts navigation from index 0/-1 instead of the clicked row; thread the row index into onPick (or list.sessions.findIndex) and setCursor to it inside pick · deferred:cloud-sessions

## deferred:extensions

- [ ] LOW · src-tauri/src/session/status.rs, src-tauri/src/session/stream/lines.rs · quality · pure `cargo fmt` reflow unrelated to extensions rode along in this diff — split it into its own formatting commit · deferred:extensions
- [ ] LOW · src-tauri/tauri.conf.json · quality · CSP/devCsp block appears in the extensions diff but belongs to the already-shipped webview-hardening feature (c0337ff) — no action unless it drifted · deferred:extensions
- [ ] LOW · src-tauri/src/extensions/commands.rs:624,679 · quality · `EXT_PANEL_NOT_FOUND` covers three distinct causes with no discriminator — add `detail: { reason }` to the two stream-shape refusals · deferred:extensions
- [ ] LOW · src/features/extensions/ExtensionView.tsx:741 · quality · a failed `extensions_set_enabled` is swallowed by `.catch(() => {})`, so a failed disable looks successful — surface the `AppError` inline · deferred:extensions
- [ ] LOW · src/features/palette/paletteCommands.ts:3218-3233 · convention · `manage-extensions` palette command uses Unicode glyph `▤` instead of a lucide-react icon, matching ~25 other glyph entries in the registry — resolve as part of the deferred registry-wide glyph→icon migration decision · deferred:extensions
- [ ] MEDIUM · src-tauri/src/extensions/provider.rs:2437 · quality · `run_capped` collapses every `cmd.spawn()` failure to `ProviderError::Missing` ("not found on PATH"), misnaming permission-denied and resource-exhaustion causes on the high-traffic panel/predicate path — thread the real `io::Error` out and mirror `commands.rs::spawn_error`'s `NotFound`-vs-other branching (FR-49) · deferred:extensions
- [ ] MEDIUM · src-tauri/src/extensions/stream.rs:329,341 · quality · `follow_file` `read_to_string`s the whole unread tail with no byte cap before truncating to `EXT_LOG_MAX_LINES`, so only the emitted line count is bounded, not the allocation — seek to `len.saturating_sub(EXT_LOG_MAX_BYTES)` before reading (or use a bounded ring) to match provider stdout's 4 MiB cap (FR-22) · deferred:extensions

## deferred:extension-install

- [x] MEDIUM · src/features/extensions/ExtSectionError.tsx:23 · security · Apply `sanitizeForDisplay` (or `formatArgv`-style token wrapping) to `errorCommand`'s return value in `extensions.ts` or at the render site — the core's resolved argv is rendered raw · deferred:extension-install
- [x] CRITICAL · src/features/extensions/ExtensionsModal.tsx:76 · security · Apply `sanitizeForDisplay` to the modal's top-level `{error.message}` (toggle/redetect failures) — rendered raw, same hazard class as the consent-dialog error · deferred:extension-install
- [ ] LOW · src-tauri/src/extensions/registry.rs:1037 · quality · `scan_dir` uses `e.path().is_dir()` which follows symlinks; use `symlink_metadata` to skip (or explicitly document) top-level symlinks under `~/.francois/extensions/` · deferred:extension-install
- [ ] LOW · src/features/extensions/ExtensionsModal.tsx:73 · quality · `extConsentDialogId` is never reset on the outer modal's `onClose`; call `closeExtConsentDialog()` alongside `setOpen(false)` (or add a test pinning the current CSS-layering-dependent behavior) · deferred:extension-install

## deferred:session-profiles

- [ ] LOW · src-tauri/src/session/commands/lifecycle.rs:313 · quality · `PROFILE_NOT_FOUND` uses the literal `"no such profile"` instead of `crate::profiles::NOT_FOUND_MSG` — reuse the constant like project/account do · deferred:session-profiles
- [ ] LOW · src-tauri/src/profiles/mod.rs:36-38 · quality · `MAX_PROFILE_NAME`/`MAX_SYSTEM_PROMPT`/`MAX_EXTRA_ARGS_RAW` are hand-duplicated from `contract/session-profiles.ts` with nothing asserting they stay in sync — add a unit test pinning the Rust constants to the contract's values · deferred:session-profiles
- [ ] LOW · src/features/profiles/profiles.ts:96-99 · quality · exported `ProfileOptionSource` is dead code, duplicating the actually-used identical interface at `src/features/projects/projects.ts:317-320` — delete it, or have `projects.ts` import it · deferred:session-profiles
- [ ] MEDIUM · src-tauri/src/session/persistence.rs:653-830 · quality · No unit test round-trips `systemPrompt`/`extraArgs`/`profile` through `persist`→`parse_session_record` (FR-19), only implicit coverage via unrelated pre-feature-record tests — add a test building a record with these fields set (and one with them omitted) asserting round-trip/default behavior, mirroring the worktree round-trip test · deferred:session-profiles
- [ ] LOW · src/features/profiles/profiles.ts:75 · quality · `flagAdvisoryTokens` classifies via `t.startsWith('-')`, misreading a plain value beginning with `-` (e.g. a negative-number arg) as a flag needing the FR-10 advisory — track advisory tokens by index-following-a-flag instead of value shape · deferred:session-profiles

## deferred:multi-provider-endpoint

- [ ] LOW · src/features/accounts/AccountRow.tsx:1-33 · quality · add `import './accounts.css';` so the component imports the stylesheet whose classes it renders · deferred:multi-provider-endpoint
- [ ] LOW · src/features/accounts/accounts.ts:171 · quality · endpointErrorLine's empty-message fallback is hardcoded to 'could not save' even when rendering a Test failure; use a context-neutral fallback or thread a context: 'test' | 'save' param · deferred:multi-provider-endpoint
- [ ] LOW · src-tauri/src/account/commands.rs:264-292 · quality · narrow TOCTOU in account_update_endpoint — the key-file write and the registry-record lookup take the account lock separately, so a concurrent account_remove between them can recreate a just-deleted config dir with an orphaned key file; hold one lock across both halves or re-assert the record after the write and roll the key file back · deferred:multi-provider-endpoint
- [ ] LOW · src-tauri/src/account/endpoint.rs:432-436 · quality · read_key maps a non-UTF8 key file to "no key" via .ok(), masking externally-corrupted key material as a clean absence; distinguish NotFound from a decode/IO failure and surface the latter as an AppError · deferred:multi-provider-endpoint

## deferred:multi-provider-seam

- [x] LOW · src/features/sessions/rename.test.ts:20, src/lib/panelCountsStore.test.ts:11, src/features/sessions/useSessionFleetSync.test.ts:11, src/lib/split-by-4.test.ts:55 · quality · replace the blanket `as unknown as SessionMeta` bypass casts with fully-populated fixture builders so future required contract fields fail loudly instead of silently · deferred:multi-provider-seam — DONE in the axis-split commit (66c1ce5); review round 3 verified zero `as unknown as SessionMeta` remain in src/ and no substitute escape hatch replaced them
- [ ] LOW · src-tauri/src/session/mod.rs:1174 · complexity · exceeds the CONVENTIONS §Code layout ~1000-line guidance; split by concern (hive off SessionMeta/persistence-adjacent types), moving each type's tests with it · deferred:multi-provider-seam
- [ ] LOW · src/features/**/*.test.ts, src/lib/*.test.ts (~15 files) · quality · ~15 hand-maintained SessionMeta/Account fixture builders duplicate the same field list; extract one shared makeSessionMeta(overrides?: Partial<SessionMeta>) (and makeAccount) into a test-utils module and have each spec's local helper delegate to it · deferred:multi-provider-seam

## deferred:multi-provider-openai

- [x] LOW · src-tauri/src/session/adapter/openai/runner.rs · complexity · 1033 lines, over CONVENTIONS.md §Code layout's ~1000-line ceiling — split the pure decision + block-emission helpers into a sibling `blocks.rs` · **CLOSED 2026-08-17**: all 9 named helpers moved with the 12 tests covering them; `runner.rs` 1033 → 825, `blocks.rs` 298. Siblings, so the 9 needed `pub(super)`. Call sites are qualified `super::blocks::…` because the bare name collided with the unrelated pre-existing `session::blocks` that `runner.rs` already glob-imports (a real E0659, not a style nit) · deferred:multi-provider-openai
- [x] LOW · src-tauri/src/session/adapter/openai/skills.rs (`excludes_slash_command_entries`) · quality · FR-27's "excludes every kind: 'command' entry" was proven by a standalone manual `.filter()` assertion, so removing the real filter would not have failed the test · **CLOSED 2026-08-17**: rewritten over a `FixedEnv` returning one `command` + one `skill`, asserting on `build_skill_block`'s own output. Proven the way the defect demanded — the filter was commented out, the test went red, the filter was restored, the test went green · deferred:multi-provider-openai
- [x] LOW · src/ui/CapabilityNotice.tsx:20 / src/styles.css:1402 · quality · the design brief (specs/design/multi-provider-openai.md:97) specified wrap-to-two-lines then middle-truncate; the implementation end-clips via `-webkit-line-clamp: 2` with the full text on `title` · **CLOSED 2026-08-17 by amending the brief, not the code** — middle truncation at the *rendered* two-line boundary depends on the pane's live pixel width (resizable window, draggable dividers), so it needs DOM measurement this project cannot test (`environment: 'node'`, no DOM renderer), and the `middleTruncate` character-count route would be wrong at every width but one. Rationale recorded in the brief's §Resize behaviour · deferred:multi-provider-openai

## deferred:multi-provider-grok

Parked at the `/cohorte-review` SHIP verdict (2026-08-17). None are CRITICAL/HIGH or security.

- [ ] MEDIUM · specs/multi-provider-grok.md FR-25 · spec-violation · fallback model catalog text (`grok-4.6`, `grok-4.6-mini`, `grok-build-0.1`) doesn't match the live-verified list `models.rs` actually implements (`grok-4.6`, `grok-4.5`); amend FR-25's parenthetical to match · deferred:multi-provider-grok
- [ ] MEDIUM · src-tauri/src/session/mod.rs:629, src-tauri/src/session/adapter/grok/runner.rs:379-393 · test-coverage · FR-27's once-per-session Windows sandbox notice has no test — add a unit test on `claim_grok_sandbox_notice()`'s true-once/false-after behavior plus a `#[cfg(windows)]` test on `begin_turn` if feasible · deferred:multi-provider-grok
- [ ] MEDIUM · src/features/accounts/CliToolCard.tsx:1, src/features/accounts/cliTools.ts:1 · complexity · this diff builds a generic vendor-CLI probe/install subsystem (all 3 providers) that no grok FR asks for and that §3's own text claims already shipped — split it into its own spec/PR attributed to multi-account, or amend this spec to claim it · deferred:multi-provider-grok
- [ ] LOW · src-tauri/src/session/persistence.rs:834-852 · test-coverage · no persistence round-trip test pins `agentRuntime: "grok"` reloading as `AgentRuntime::Grok` (FR-4); add a grok/openai pair to `agent_runtime_and_protocol_round_trip_through_a_persisted_record` (codex/openai pair also missing) · deferred:multi-provider-grok
- [ ] LOW · contract/multi-provider-seam.ts:457 · spec-violation · FR-26 asks every disabled capability read as a "current gap"; `grok.remoteControl`'s reason reads as settled architecture instead — reword to "not yet" framing or except `remoteControl` in FR-26 explicitly · deferred:multi-provider-grok
- [ ] LOW · src/features/accounts/AccountsModal.tsx:61 · quality · `installs` typed `Record<string, CliInstallState>` though every site keys by `CliToolId`; type it `Record<CliToolId, CliInstallState>` · deferred:multi-provider-grok
- [ ] LOW · src/lib/api.ts:1666, src/features/accounts/accounts.test.ts:1043 · test-coverage · `accountCliTools`/`accountInstallCli` have no `invokeMock` test unlike every other new wrapper in this diff; add the two missing cases · deferred:multi-provider-grok

## deferred:ext-path-resolution

Logged per spec §2 non-goal (explicit — not a review finding). Marion's unresolved panel caveat: if
filtering relative PATH entries is right for extension spawns, it is right everywhere.

- [ ] MEDIUM · src-tauri/src/process_util.rs (`login_shell_path_env`) · security · the eight `claude` spawn sites take the login shell's PATH unfiltered, so an empty or relative entry (`.`, `node_modules/.bin`, the field a `PATH=$PATH:` leaves) is searched — same exposure `ext-path-resolution` FR-5 closed on the extensions side, deliberately not generalized inside that patch because it would change eight working call sites. → **Fix:** move the empty/non-absolute filter into `login_shell_path_env` itself, drop the extension-side copy, and re-run the `claude`-spawn battery · deferred:ext-path-resolution

## deferred:project-groups

- [ ] MEDIUM · src-tauri/src/project/registry.rs:522 · complexity · `load_from` and `load_groups_from` each read `projects.json` off disk independently; add a single `load_document(path) -> (Vec<Project>, Vec<ProjectGroup>)` that reads the bytes once and calls `parse_registry`/`parse_groups` on the same buffer · deferred:project-groups

## deferred:diff-navigator — SHIP-round leftovers (review round 2)

- [ ] LOW · src/features/diff/DiffTree.tsx:85 · quality · the `role="tree"` container carries `aria-activedescendant` but has no `tabIndex`, so it is never focusable — either make it focusable or drop the decorative ARIA · deferred:diff-navigator

## deferred:resizable-sidebar — SHIP-round leftovers (review round 1)

- [ ] MEDIUM · src/app/RosterDivider.tsx:66-85 · quality · Base the arrow-key nudge on the stored `rosterWidth` intent (pass it alongside `renderedWidth`) instead of the clamped `renderedWidth`, so a nudge under a clamped viewport/regime cannot overwrite a wider stored width; clamp only for the `aria-valuenow` readout. · deferred:resizable-sidebar
- [ ] LOW · src/lib/hooks/usePaneDrag.ts · quality · Add `usePaneDrag.test.ts` covering measure/onDrag/dragging-flag transitions once a DOM component testing framework is wired for this repo. · deferred:resizable-sidebar

## frontend
- [x] MEDIUM · src/features/conversation/markdown.ts:314 · quality · bold text that starts with a slash (`**/compact**`, `**/etc/hosts**`) shows its raw stars — in `canOpen` refuse only a run followed by `/*`; in `matchEmphasis`, when the opener is followed by `/`, skip a closer preceded by `/`; test: `**/compact**` parses as strong while `**/*.ts and docs/**` stays one text node · deferred:read-a-ticket-s-text-formatted-and-find-cohorte
- [ ] LOW · src/features/cohorte/CohorteLog.tsx:29 · quality · when the log block shrinks (the *Could not follow the log* row appears, or the window is resized) the newest lines drop out of view — also re-apply `scrollTop = scrollHeight` while not held when the block's size changes (`ResizeObserver`, or at least `failed` in the effect's dependencies) · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src/features/cohorte/CohorteLog.tsx:63 · quality · *Try again* unmounts itself when clicked, so keyboard focus falls to the body — call `retryLog()` then `block.current?.focus()` · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src/features/cohorte/CohorteActivityTab.tsx:39 · quality · risk: the runs and findings column holds nothing focusable, so a keyboard user may be unable to scroll to it — give `cohorte-activity__side` `tabIndex={0}`, `role="region"`, an `aria-label` and the log's focus ring · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src/features/cohorte/cohorte-activity.ts:80 · quality · a run in state `unknown` is told by its glyph alone — set `wordShown` to true for `unknown` too; test: `runRow` of an `unknown` run has `wordShown: true` · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src/demo/cohorte-activity-demo.ts:66 · quality · the demo's "no run yet" ticket (`freeze-contract`) already has a finished plan run in `cohorte-fixtures.ts`, so it says *Nothing ran yet* under a done Plan step — use a taken demo ticket with no step run; test: that ticket has no run figures in its flow · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src/features/cohorte/cohorte-decisions-render.test.ts:62 · quality · the checkpoint 1 case passes `['approve', 'reply']` but the core sends `[Reply, Approve]`, so the test expects the wrong button to be filled — pass `['reply', 'approve']` and expect `['Approve']` · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [ ] LOW · src-tauri/src/shell/commands.rs:296 · quality · the PTY reader decodes each read on its own (`from_utf8_lossy`), so a multi-byte character cut between two reads shows as replacement characters — carry the incomplete trailing bytes to the next read · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [ ] LOW · src/features/shell/ShellTerminal.tsx:271 · quality · risk: the SHELL tab writes live data while `shell_ensure` is pending, without using `end` / `replayEnd`, so output can show before the replay and again inside it — hold data until the result and write only what is past `replayEnd`, as `cohorte-terminal.ts` does · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [ ] LOW · src/features/cohorte/CohorteFacts.tsx:11 · quality · at 1060px and wider the facts column scrolls on its own but cannot take focus — give the `aside` `tabIndex={0}` and the same `:focus-visible` outline as `.cohorte-detail__main` · deferred:see-where-a-ticket-stands-and-what-it-asks-of-me
- [ ] LOW · src/features/cohorte/CohorteFlow.tsx:58 · quality · an ask pinned to merge replaces the pull request block, so its state is no longer shown (§8) — render the ask and `PullRequest` independently · deferred:see-where-a-ticket-stands-and-what-it-asks-of-me
- [ ] LOW · src/features/cohorte/CohorteAskBlock.tsx:33 · quality · the C4 fallbacks (missing plan, need, criteria) have no test — add a static-markup render test like `src/ui/step-row-render.test.ts` · deferred:see-where-a-ticket-stands-and-what-it-asks-of-me
- [ ] MEDIUM · src/features/projects/useProjectMutations.ts:157 · quality · risk: a Cohorte folder save that resolves after the selection moved shows its error under the wrong project, then jumps back and clears it — keep the selection in a ref, skip `setError` and reload with no preferred id when it moved, and add that test · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src/app/appShell.ts:185 · quality · the `as MainPaneBranch` cast hides a new app-scoped tab with no branch — make `isAppScopedTab` a type guard and remove the cast · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src/features/cohorte/cohorte-list.ts:68 · complexity · `headerScope` re-implements `abbreviateRoot`'s home abbreviation and misses Windows homes — move `abbreviateRoot` to `src/lib/`, use it in both places and pass `home` to `CohorteView` · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src/lib/projectsStore.ts:85 · quality · switching to an empty project on the Cohorte screen keeps the previous project's session active — reconcile it when leaving for Sessions · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src/app/app.css:963-969 · quality · pane header ⋯ button is opacity:0 until .split-pane:hover/:focus-within — add :focus-visible on the button itself as a redundant reveal trigger · deferred:unbound-panes
- [ ] MEDIUM · src/lib/layoutStore.ts:1012-1013,1169-1174 · quality · closePane disposes the dropped shell then unsplitPatch re-disposes s.extraPanes — pass the filtered pane list into unsplitPatch (or skip the early dispose when keep.length===1) · deferred:unbound-panes
- [ ] LOW · src/features/sessions/useSessionFleetSync.ts:134 · quality · dropSessionExtStreams (and its extensionsStore.ts implementation) fixes a real log-tail stream leak on session removal, unrelated to any session-switch-loader FR — land it under the extensions feature's own remediation/changelog rather than riding along here. · deferred:session-switch-loader
- [ ] LOW · src/features/conversation/TranscriptSkeleton.tsx:247 · complexity · the three .conv-skel-rail__row blocks are hand-repeated identical JSX differing only by the --1/--2/--3 name-width modifier — map over [1,2,3] to emit the rail rows, same static output in fewer lines · deferred:session-switch-loader

## core
- [ ] LOW · src-tauri/src/cohorte/lane.rs:344 · quality · risk (not shown that Cohorte can publish it): a `failed` row quoting a pending `permission` wait would lose the Markdown marks of its command — also take the exact `quoted` branch when the text comes from a `permission` wait; test: a failed feature with a permission wait keeps its command unchanged, with no `detailParts` · deferred:read-a-ticket-s-text-formatted-and-find-cohorte
- [ ] LOW · src-tauri/src/cohorte/log_tests.rs:13 · quality · `ticket-log.schema.json` is read by no test, though the spec asks for it — `include_str!` it and check it against the parser; test: its `schema` const is accepted by `parse_log` and every `kind` of its enum maps to something other than `Unknown` · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] LOW · src-tauri/src/cohorte/log.rs:163 · quality · risk: a late `follow(A)` that runs after `follow(B)` and before `unfollow(A)` ends B with no `logFailed` — number each follow request when the command is received, before `ipc::blocking`, and have `start` ignore one older than the last started; test: a start with an older number leaves the current follow alive · deferred:follow-a-ticket-live-in-an-activity-tab
- [ ] MEDIUM · src-tauri/src/cohorte/confirm.rs:279 · quality · `let_go` can hang up a slow `learn` stage of an abandon that prints a quiet unfinished line ending in `?`, `:`, `)`, `]` or `>` after the 60 s wait: accept a narrower question shape there (ends in `?` or `]`, or in `type yes to confirm:`), test that a late `running learn (2/3)` is not hung up and a late `Sure? [yes/no]` is · deferred:decide-with-a-button-not-a-terminal
- [ ] LOW · src-tauri/src/cohorte/changes.rs:101 · quality · `unmarked` also rewrites a filename that literally contains text such as `<U+202E>`, so `ticket diff` is asked for another name: have the listing tell literal mark text apart from a mark it added, or say so in the doc comment; test: such a filename reaches the argv unchanged · deferred:read-what-a-ticket-changed-in-a-changes-tab
- [ ] LOW · src-tauri/src/cohorte/offer.rs:148 · quality · after *Clear*, a folder lookup that runs before the re-plan still reads the old folder and can offer nothing: resolve the project's read folder from the registry in `offer_sources` (the `folder::config_folder` rule the plan uses) and read that key instead of the planned one; test: hub still planned on a cleared folder with tickets and an empty account folder ⇒ `offer` lists the other folders · deferred:say-which-folder-the-cohorte-folder-field-wants
- [x] MEDIUM · src-tauri/src/account/login.rs:136 · quality · sign-in terminal still uses the library's `take_writer()`, so cancelling a sign-in on Unix types Enter and ⌃D into it: give it a writer whose drop types nothing, as `shell::commands::writer_of` does · deferred:close-a-terminal-without-typing-anything-into-it
- [ ] LOW · src-tauri/src/shell/program_tests.rs:238 · quality · risk: the position test can fail now and then, because a PTY read boundary inside the final `é😀` decodes to replacement characters — add a short `sleep` in the stand-in script before the final `printf` · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [ ] LOW · src-tauri/src/shell/mod.rs · quality · `Registry::restart`, `dispose_session` and `kill_all` still call `killer.kill()` without checking `shared.alive`, so they can signal an already reaped pid (`hang_up` is guarded) · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [ ] LOW · src-tauri/src/cohorte/command.rs:71 · quality · no test fails if the action's `process_group(0)` is removed (FR-4): add a Unix test in `act.rs` `mod processes` asserting the recorded child's `getpgid` differs from the test process's · deferred:take-pause-or-stop-a-ticket-from-the-view
- [ ] LOW · src-tauri/src/cohorte/command.rs:254 · quality · on Windows, confirm whether agent commands of a `--detach` drive are affected by the inherited `NoDefaultCurrentDirectoryInExePath`; if so, limit it to the shim's lookup of `node` · deferred:type-my-own-decisions-in-a-terminal-inside-the-v
- [x] MEDIUM · src-tauri/src/cohorte/mod.rs:294 · quality · a project first detected by the replan a *check* triggers gets no account look until the next check — have the `apply` that follows a check set `look_due` on new groups and call `looks.want` for members added to `ready` groups, with a test · deferred:say-clearly-why-the-cohorte-view-is-empty-or-stu
- [ ] LOW · src-tauri/src/cohorte/elsewhere_tests.rs · quality · risk: the older look and check tests use the `SERVE_PIDS` stand-in, whose forked `sleep` can keep the pipes open after a one-shot read kills the shell and overrun the 5 s wait — move them to the `exec sleep` stand-in · deferred:say-clearly-why-the-cohorte-view-is-empty-or-stu
- [ ] LOW · src-tauri/src/cohorte/mod.rs:480 · quality · the C1 test's launcher factory ignores the key the `Hub` passes, so its `config_dir` assert cannot catch a wrong group key — build the launch inside the factory from the received key · deferred:be-sure-on-windows-that-the-cohorte-view-starts
- [ ] LOW · src-tauri/src/cohorte/read.rs:58 · quality · a ticket read in flight is not tracked by `stop_all`, so quitting during a hung read can leave `cohorte` running on macOS/Linux — register reads in `Hub`, kill their trees from `stop_all`, refuse new reads once closed, and test it · deferred:see-where-a-ticket-stands-and-what-it-asks-of-me
- [ ] LOW · src-tauri/src/cohorte/mod.rs:510 · quality · `locate` is tested only for an untaken ticket and the WSL argv only for `ticket show` — test a taken ticket's `feature_id`, an epic id giving `None`, and the WSL argv of `autopilot <id> --status` · deferred:see-where-a-ticket-stands-and-what-it-asks-of-me
- [ ] HIGH · src-tauri/src/cohorte/mod.rs:296 · quality · `snapshot()` holds the `groups` lock while `lane::rows` (`lane.rs:137`) canonicalizes every reported root, so one dead share blocks `cohorte_tickets`, every publish, `apply` and `stop_all` — resolve the roots on the worker side outside the lock, store them with `Read::Ready`, and test that a snapshot does not resolve again · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src-tauri/src/cohorte/lane.rs:198 · quality · risk: waits are matched on `ticketId` when a feature has one, so a wait keyed by a different feature `id` shows as Running — match against both ids and test it lands in `needsYou` · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] MEDIUM · src-tauri/src/cohorte/mod.rs:226 · quality · no test for the FR-5 rule that an unsupported-schema group restarts only when its members change — add a `Hub` test with a schema-2 fake for both cases · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src-tauri/src/cohorte/stream.rs:86 · quality · risk: a WSL project with a Windows Cohorte folder passes it only through `WSLENV`, so a distro profile's `CLAUDE_CONFIG_DIR` overrides it (FR-2) — pass the translated path as an `env CLAUDE_CONFIG_DIR=…` argument and test the argv · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · src-tauri/src/cohorte/mod.rs:325 · quality · `stop_all` stops workers one after another, so exit can grow by 2 s per WSL group — send `Stop` to all first, then join · deferred:see-my-cohorte-tickets-and-how-many-wait-for-me
- [ ] LOW · specs/reports/command-inspect.core.diff:1 · quality · Regenerate the per-surface diff against the correct base commit so it holds only command-inspect's hunks. · deferred:command-inspect
- [ ] LOW · src-tauri/src/shell/commands.rs:536 · quality · section comment for project-owner target resolution sits above mod tests instead of above struct OwnerTarget — move or drop it · deferred:unbound-panes
- [ ] LOW · src-tauri/src/shell/commands.rs:447-454 · complexity · shell_restart re-implements the is_wsl_unc_path runtime branch already in project_owner_target — extract a shared runtime_of_root helper · deferred:unbound-panes
- [ ] MEDIUM · src-tauri/src/process_util.rs:654 · quality · own_process_group/kill_tree are no-ops for tree cleanup on Windows (Child::kill only, no job object), so a Pi child's own grandchildren can be orphaned on Windows despite FR-7/Edge-cases §7 requiring Windows/WSL cleanup — wire a Windows job object into process_util (shared pre-existing gap with extensions::provider::kill_group) · deferred:pi-rpc-sessions
- [ ] MEDIUM · src-tauri/src/session/adapter/pi/process.rs:1332 · test-coverage · Acceptance §9 "Configured test extensions never execute under baseline policy (FR-10)" has no test proving a configured global/project extension package cannot defeat `--no-extensions`/`--no-approve` — only `baseline_argv_always_locks_extensions_and_approval_off` asserts the argv strings are present. Add a test that builds a `RuntimeConnectContext`/project config carrying a configured extension package and asserts the resulting argv/launch policy still excludes it · deferred:pi-rpc-sessions
- [ ] MEDIUM · src-tauri/src/session/adapter/pi/dispatcher.rs:955 · test-coverage · Acceptance §9 "Fake child covers fragmented UTF-8, interleaved replies, duplicates and unknown events (FR-2–3)" names interleaved replies, but every fake-child test drives request→response strictly one at a time — no test proves an out-of-order reply or an event landing between a command and its own response is routed to the right pending entry. Add a test with two concurrent dispatch/send calls whose responses arrive out of send-order (plus an event line between a command and its reply) and assert each completes the right pending entry · deferred:pi-rpc-sessions

## deferred:session-permission-mode

- [ ] LOW · src/features/permissions/PermissionModeBadge.tsx:183 · quality · append `— click to change` to the badge `title` template so the tooltip matches design brief §8 · deferred:session-permission-mode
- [ ] LOW · src-tauri/src/session/commands/lifecycle.rs:512 · complexity · derive `parse_permission_mode` from `spawn.rs`'s `valid_permission_mode` so a 5th PermissionMode member is a one-place change · deferred:session-permission-mode

## deferred:app-shell

- [ ] MEDIUM · contract/app-shell.ts · quality · author the file specs/app-shell.md §5 requires (`AppShellState`, `PaneId`, `MainTab`, `KEY_BINDINGS`, `PANE_FOCUS_LABELS`, `STATUS_BAR_HINTS`) or retire that §9 acceptance line — the frontend imports `MainTab` from `src/lib/store` instead · deferred:app-shell
- [ ] LOW · src/features/permissions/PermissionModeBadge.tsx:183 · obsolete · the `deferred:session-permission-mode` tooltip item above is dead — the file was deleted by design 11c's run chip; strike it · deferred:app-shell
- [ ] LOW · src/features/sessions/StateRosterBody.tsx:161 · quality · add role="button" aria-expanded + Enter/Space handling to StateHeading · deferred:roster-group-tier

## deferred:roster-group-tier — SHIP-round leftovers (review round 1)

- [ ] LOW · src/features/sessions/useRowCursorClamp.ts · quality · these hunks belong to the already-committed roster-cursor-anchor commit and are unrelated to any FR in specs/roster-group-tier.md — exclude from this feature's staged diff going forward · deferred:roster-group-tier

## deferred:transcript-perf

- [ ] LOW · src-tauri/src/session/stream/blocks.rs:228 · complexity · `accum.encode_utf16().count()` recomputes the UTF-16 length of the whole accumulated block text on every delta (O(block length) per delta, outside the lock this feature amortized) — track a running UTF-16 counter alongside `accum` in `text_accum` and increment it by the chunk length instead of recounting the prefix · deferred:transcript-perf
- [ ] LOW · src/features/conversation/ConversationView.tsx:172 · complexity · `ComposerPane` is not memoized, so every transcript-driven `state.blocks` change (each rAF-coalesced delta flush, `assistant.done`, tool events) re-renders the whole composer subtree — wrap its export in `React.memo`; its props are already reference-stable · deferred:transcript-perf
- [ ] LOW · src-tauri/src/session/blocks.rs:29 · quality · FR-21 removed the `queued` field from `classify_block`'s User-block JSON but no unit test asserts the resulting shape — add `classify_block_user_has_no_queued_field` mirroring `classify_block_assistant_uses_new_palette` · deferred:transcript-perf

## deferred:response-mode — SHIP-round leftovers (review round 1)

- [ ] MEDIUM · src-tauri/src/session/commands/turn.rs:421 · quality · `clear_full_reset_on_idle_session` does not assert `response_mode_sent` resets to `None` on `/clear`, leaving FR-10's requirement unverified (implemented at turn.rs:362) — seed `s.response_mode_sent = Some(ResponseMode::Concise)` before `apply_clear`, then assert it reads `None` · deferred:response-mode
- [ ] LOW · src-tauri/src/session/adapter/codex/runner.rs:365 · quality · FR-12's per-runtime prompt-bytes assertion is missing for codex and grok (mirrored at grok/runner.rs:365) — only `prefix_for`/`prefixed_prompt` are covered; the `begin_turn` wiring that calls `pending_prefix`/`mark_sent` and feeds the prefixed string into the stdin write (codex) / `-p` argv (grok) is untested — add a unit test or a testable seam around prompt composition, mirroring `claude_code::turn_args` and `openai::blocks::build_request_messages` · deferred:response-mode
- [ ] LOW · src/features/sessions/RunChip.tsx:132 · quality · FR-14 says picking a Response row leaves the panel open "matching the model and permission sections", but the pre-existing `pickMode` for permissions calls `setOpen(false)` on success — spec text and pre-existing permission behavior disagree; response-mode rows correctly follow the model/effort pattern — reconcile FR-14's wording next time `session-permission-mode` or this spec is touched · deferred:response-mode

## deferred:session-settings-sheet

- [ ] LOW · src-tauri/src/session/commands/lifecycle.rs:296 · quality · `session_update_settings` and every sibling switch verb (`session_switch_model`, `session_switch_effort`, `session_switch_permission_mode`) can never produce the `INTERNAL` error code their contract documents for "persist fails after the in-memory write", because `session::persistence::persist()` returns `()` not `Result` — thread a `Result` through `persist()` so a write failure surfaces as `INTERNAL` instead of being silently swallowed · deferred:session-settings-sheet
- [ ] LOW · src/app/useAppShortcuts.ts:83 · quality · `modalOpen` omits `extensionsOpen` and `adoptCloudOpen`, so the new `⌘,`/`Ctrl+,` settings shortcut (and every other capture-listener shortcut sharing that gate) can layer a sheet on top of either modal — add both flags to `modalOpen`'s composition · deferred:session-settings-sheet
- [ ] LOW · src/features/sessions/SessionSettingsSheet.tsx:607 · quality · the "New session from these ↗" and "Set as project default" (line 701) `role="button"` spans carry `onClick` + `tabIndex={0}` but no `onKeyDown`, so Enter/Space cannot activate them — add an Enter/Space `onKeyDown` handler (or make them real `<button>`s) here and at the other relocated `role="button"` spans · deferred:session-settings-sheet
- [ ] LOW · src-tauri/src/session/commands/lifecycle.rs:926 · quality · the model catalog is fetched via `adapter_for(...).models(...)` before `update_settings_in_engine` checks whether the session is terminal, so a `modelId` patch on a `done`/`error` session pays the catalog round-trip only to be rejected with `SESSION_NOT_RUNNING` — check `status::is_terminal` before fetching `advertised_models`, or move the fetch inside the engine function behind the same terminal guard · deferred:session-settings-sheet

- [ ] LOW · src-tauri/src/session/adapter/openai/tools.rs:460 · quality · Thread the real exit code and separate stderr byte count out of bash()/execute() so command-inspect can capture them structurally instead of always passing None/None. · deferred:command-inspect

## deferred:command-inspect

- [ ] MEDIUM · src-tauri/src/session/adapter/openai/runner.rs:370 · quality · build_step_detail is called with is_error hardcoded false for every francois/openai capture, so a failed Bash always records as succeeded rather than FR-15's failed outcome chip — thread a real success/failure signal out of tools::bash()/execute() (same signature change refactor-backlog.md:319 already defers) · deferred:command-inspect
- [ ] LOW · src/features/conversation/step-detail.ts:93 · quality · `stepOutputTotals` reuses `formatFileSize` (whole-KB rounding: 8100 B → `8 KB`), but spec §3 and design brief §8 both give the worked example `8.1 KB` — add a one-decimal-at-KB-scale formatter for step output totals, or correct the spec/design prose to `8 KB` · deferred:command-inspect

## deferred:pi-runtime-boundary — SHIP-round leftovers (review round 10)

- [ ] LOW · src/app/app.css:495-1076 · quality · ~60 comment lines re-saved with mojibake (`â€"`, `Â§`, `Ã—`…) instead of UTF-8 punctuation — re-save as UTF-8 and restore the characters from `git show HEAD:src/app/app.css` · deferred:pi-runtime-boundary
- [ ] LOW · src-tauri/src/session/adapter/claude_code.rs:288-290 · quality · the `runtime_failure: None` codemod left misindented `AppError` literals (blank line, column-0 `});`) in ~19 files; rustfmt skips them (over max width) so `cargo fmt --check` stays green — hand-reindent, or split the long message strings so rustfmt can take over · deferred:pi-runtime-boundary
- [ ] LOW · src-tauri/src/session/adapter/mod.rs · complexity · `resolve_capability` treats `RUNTIME_CAPABILITIES[..10]` as the legacy set by bare slice index — split into named `LEGACY_CAPABILITIES`/`ADDED_CAPABILITIES` consts and test membership · deferred:pi-runtime-boundary

## deferred:pi-runtime-distribution
- [ ] LOW · src-tauri/src/session/adapter/pi/probe.rs:180-197 · quality · probe_wsl: report a distro-specific reason when the named WSL distro does not exist instead of generic Missing/RUNTIME_UNAVAILABLE · deferred:pi-runtime-distribution
- [ ] MEDIUM · src-tauri/src/session/adapter/pi/discovery.rs:161-175 (`evaluate_version`) · spec-follow-up · FR-4/FR-5 as originally worded asked for a version match to also pass the RPC protocol probe (`get_state`, `prompt`, …) before certification; this round only compares `--version` banner text (`provenance` never reaches `certified`), and FR-5 was amended (round 1 fix) to scope this feature to version-string certification only, per the audit's "no real Pi runtime … was executed" finding (no captured RPC transcript exists to probe against). → **Fix (future feature, once a real Pi install can be audited)**: spawn Pi's actual RPC transport, drive `get_state`/`get_available_models`/`get_commands`/`get_entries`/`get_session_stats`/`prompt`/`steer`/`follow_up`/`clear_queue`/`abort`/`compact`/`set_model`/`get_available_thinking_levels`, capture `agent_settled`, diff against a checked-in fixture, and only then report `provenance: 'certified'` · deferred:pi-runtime-distribution
- [ ] LOW · src/features/accounts/cliTools.ts (`runtimeInstallProbeInput`) · spec-follow-up · FR-1/FR-8 expose a native/WSL `ClaudeRuntime` axis, but the frontend has no environment picker — `PiSetupCard` always probes `'native'` with `distro` unset (the design brief shows no picker). → **Fix (when the brief grows a picker or a WSL-only Pi user needs it)**: add the picker and thread `runtime`/`distro` through `runtimeInstallProbeInput` · deferred:pi-runtime-distribution

## deferred:pi-runtime-distribution — out-of-scope findings (review, pi-runtime-boundary code on this branch)
- [ ] MEDIUM · src/lib/sessionsStore.ts:2044 · quality · `applyRuntimeEvent` maps `run.state: 'stopping'` onto the running branch — add an explicit stopping mapping or document the collapse · deferred:pi-runtime-distribution
- [ ] LOW · contract/common.ts:284 · quality · `STEP_DETAIL_NOT_FOUND` sits inside the new `RUNTIME_*` block of `ErrorCode` (merge artifact) — move it back beside command-inspect's codes · deferred:pi-runtime-distribution

## deferred:pi-provider-auth
- [ ] LOW · src-tauri/src/account/pi/mod.rs · quality · probe_provider_auth returns empty observations; populate FR-7 states once a live Pi session can be probed · deferred:pi-provider-auth

## deferred:pi-session-durability
- [ ] MEDIUM · src-tauri/src/session/adapter/pi/recovery.rs (`get_entries` call site) · spec-follow-up · FR-6: every reconnect re-fetches with `cursor: None`; no paging and no bounded streaming read of the owned native JSONL. A session too large for one RPC reply fails explicitly (never truncates) but cannot be rebuilt. → **Fix (once a real Pi capture fixes the cursor/paging semantics)**: page `get_entries` by the durable entry cursor, and fall back to a bounded streaming read behind the same private decoder · deferred:pi-session-durability
- [ ] MEDIUM · src-tauri/src/session/adapter/pi/recovery.rs + wire.rs · spec-follow-up · the `get_entries` reply shape, the native entry fields (`id`/`parentId`/`role`/`text`), the first-line `sessionId` identity check and what `--resume` expects (handshake `runtimeId` is used) are PROVISIONAL — no real Pi capture exists. Reconcile against a certified capture before Pi 10 enables the loop · deferred:pi-session-durability
- [ ] LOW · src-tauri/src/session/adapter/pi/recovery.rs · spec-follow-up · FR-7: after an APP crash a never-finalized partial assistant response is not recoverable (streaming deltas are never persisted, for any runtime); a Pi-child crash still finalizes partial output as interrupted (pi-transcript-events FR-9) · deferred:pi-session-durability
- [ ] LOW · src-tauri/src/session/adapter/pi/recovery.rs (`validate_resume`) · quality · a moved cwd/worktree maps to RUNTIME_SESSION_CORRUPT with an actionable path message — the closed `RuntimeRecovery.state` vocabulary has no dedicated `moved` state · deferred:pi-session-durability
- [ ] LOW · src-tauri/src/session/adapter/pi/recovery.rs (`new_from_session`) · quality · `session_new_from` copies cwd verbatim but no `SessionWorktree`/`worktreeDistro` provenance (the spec names only cwd/project/account/profile/model), so removing the SOURCE worktree session can pull the directory out from under the new one · deferred:pi-session-durability
- [ ] LOW · src-tauri/src/session/adapter/pi/recovery.rs (version-transition backup) · complexity · hand-rolled 3-tuple semver parse duplicates `discovery.rs`'s private `parse_semver` — share one helper · deferred:pi-session-durability
- [ ] LOW · src-tauri/src/process_util.rs · quality · 999/1000 lines after `CommandBuilder::exact_env` — split by concern (spawn facade / PATH resolution / bounded run / tree kill) before the next change crosses the cap · deferred:pi-session-durability
- [ ] LOW · src/features/conversation/PiRecoveryBanner.tsx · spec-follow-up · "Create new session" does not carry the source session's composer draft into the new session (spec silent; the source's own draft is preserved) · deferred:pi-session-durability

## github linkage

- [ ] HIGH · src/features/github/linkage.ts:14 · quality · Restrict session candidates to the current repository before matching branch names · deferred:gitlab-integration
