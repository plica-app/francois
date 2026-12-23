# Architecture

Francois is a **native desktop app**, not a web app: [Tauri 2](https://v2.tauri.app/) with a
Rust core and a React + TypeScript frontend rendered in the system webview (no Electron).

## The two surfaces

| Surface | Where | What it owns |
| --- | --- | --- |
| **core** | `src-tauri/` (Rust) | Session lifecycle, the agent processes and their event streams, terminals (`portable-pty`), git through the system `git` CLI, GitHub, GitLab and Jira access, language servers, and the socket the `francois` CLI talks to. |
| **frontend** | `src/` (React 18 + TypeScript, `strict: true`) | Everything you see in the window. State lives in [zustand](https://github.com/pmndrs/zustand) stores; terminals render with [xterm.js](https://xtermjs.org/) and the Code view with [Monaco](https://microsoft.github.io/monaco-editor/); styling is plain CSS with design tokens — no component framework, no Tailwind. |

Each large domain on the core side is a module directory (`session/`, `orchestrator/`, `jira/`,
`github/`, `diff/`, `shell/`, `permissions/`, `account/`, `editor/`, `lsp/`, `extensions/`, …). Its
`mod.rs` owns the shared data model; each child owns one concern plus its own tests.

The frontend groups by **feature**, not technical kind: `src/features/<feature>/` holds a feature's
components, its pure helpers, its tests **and its stylesheet** together. Around the features:

- `src/app/` is the shell: app bar, session header, session panel, split panes, settings.
- `src/ui/` is the shared UI kit every feature composes with.
- `src/lib/` holds what every feature imports: the contract-typed `invoke` wrappers, the stores and
  the shared hooks.
- `src/styles.css` holds the design tokens, for the dark and the light theme. The fonts, Geist and
  Geist Mono, are self-hosted.

## One adapter per runtime

A session is driven by an **adapter**, and the rest of the app does not need to know which one. That
is how several runtimes share one roster and one transcript.

| Runtime | How Francois drives it |
| --- | --- |
| Claude Code | `claude -p` with `stream-json` in both directions; approvals come back over the same stdio channel |
| Codex | the `codex` CLI's own app server |
| Grok, Gemini | the vendor's CLI over the Agent Client Protocol (ACP) |
| OpenAI-compatible endpoints | an agent loop built into the core, over `/chat/completions` |

A capability table says what each runtime supports, so a view that has nothing to show for a session
says why. The steps to add a provider are in
[`docs/adding-a-provider.md`](https://github.com/plica-app/francois/blob/main/docs/adding-a-provider.md).

## The contract

The payload shapes crossing the frontend↔core boundary live in `contract/` — plain TypeScript type
files, one per feature plus a shared `common.ts` — and the Rust core mirrors them with serde structs.
This is the **only** sync channel between the two surfaces.

The binding on top of Tauri is a fixed naming convention:

- A request `francois:<domain>:<verb>` maps to the Tauri command `<domain>_<verb>` (snake_case),
  called as `invoke('<domain>_<verb>', payload)`, resolving to `Promise<Result<T>>`. Commands
  never reject for a domain failure — every fallible call resolves to a `Result`, so error
  handling is uniform everywhere.
- An event stream `francois:<domain>:event` maps to the Tauri event `francois://<domain>/event`,
  subscribed via `listen(...)`, with a tagged-union payload (a `type` discriminator).

Domains with commands: `account`, `agents`, `app`, `cloud`, `conversation`, `diff`, `editor`,
`extensions`, `github`, `jira`, `lsp`, `mcp`, `orchestrator`, `permissions`, `profiles`, `project`,
`remote`, `session`, `shell`, `skills`, `vsx`, `workflows`.

## Child processes and `PATH`

On macOS and Linux, a desktop app inherits a minimal `PATH`, so a bare binary name — `claude`, or an
extension's command — would fail to resolve for anyone whose tools live in nvm, Homebrew, pnpm, cargo
or `~/.local/bin`. The core reads the login shell's `PATH` once per run and puts it in front of its
own. Windows apps already inherit the full user `PATH`.

## The CLI companion

The running app listens on a per-user socket (a named pipe on Windows), and
[the francois CLI](/reference/cli) talks to it. Reading sessions and agents is open to your own
terminal. Spawning sessions is not: the request must come from an
[orchestrator](/guide/orchestrator) session, identified by a token the core gives it, and it goes
through that orchestrator's scope, limits and approval.

## How a feature gets built

Features are built from a **frozen spec** in `specs/<id>.md`: goals and non-goals, user flows,
numbered requirements, the contract shapes, edge cases, and acceptance criteria. The contract is
written from the spec, each surface is implemented test-first against it, and the result is reviewed
against the spec before it ships. The conventions live in `CONVENTIONS.md` at the repo root.

## Testing

- **Frontend** (`vitest`, `npm test`) — covers zustand stores, hook logic, pure helpers, and the
  contract-typed `invoke` wrappers and event handlers.
- **Core** (`cargo test`, run inside `src-tauri`) — covers command handlers against the contract
  shapes (serde round-trips of payloads and the tagged event unions), event stream parsing, and
  git operations against throwaway temp repos.
- **Packaging and release scripts** (same `npm test` run) — the npm package's pure helpers (asset
  resolution, install records, desktop-entry generation) and the release version logic. Anything
  touching the real OS takes an injectable home directory, so no test writes outside a temp dir.

`npm run quality` runs the static checks: typecheck, ESLint, repo conventions, rustfmt and clippy.

## CI & releases

Every pull request runs `npm run build` (typecheck + Vite build), `npm test` and `cargo test`, on
Windows and Linux. Every push to `main` cuts a release automatically: a version bump from
conventional commits, a three-platform build (Windows, macOS universal, Linux), and a publish of the
`francois` npm package against the new binaries — no manual step at any point.

## Where to read more

- **`CONVENTIONS.md`** — stack decisions, contract conventions, code layout rules, the design system,
  testing, and CI/release mechanics.
- **`PRODUCT.md`** — what the app does today and its known gaps, in plain language.
- **`specs/`** — one spec per feature. A spec can describe more than what was built; the code is the
  reference.
