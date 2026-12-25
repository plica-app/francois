# Accounts & usage

Francois can hold several accounts at once, from several providers: a personal and a work Claude login,
a ChatGPT plan, an API key. You choose one when you start a session, and everything that session runs
uses it.

Accounts live in **Settings › App › Accounts**, which you can also open from the account button in the
app bar or with *Accounts* in the [command palette](/guide/command-palette). Providers are on the left;
the selected one shows its logins and its API keys.

## The kinds of account

| Account | What runs the session | How you sign in |
| --- | --- | --- |
| **Claude Code** | the `claude` CLI | its own login, in a terminal inside Francois |
| **Codex** (OpenAI) | the `codex` CLI | `codex login`, in your browser, on your ChatGPT plan |
| **Grok** (xAI) | the `grok` CLI | `grok login`, in your browser |
| **Gemini** (Google) | the `gemini` CLI | your Google login, in your browser |
| **API key** | Francois's own agent loop | a key for an OpenAI-compatible endpoint |

::: warning Gemini has not been tested with a real account
Neither the Gemini sign-in nor a complete Gemini session has been checked live. They are built from the
CLI's documented behaviour and recorded exchanges. Expect rough edges.
:::

The four CLIs have to be on your `PATH`. When one is missing, its provider page offers to install it
for you with `npm i -g`.

Not every provider does everything Claude does. Workflows and [orchestrators](/guide/orchestrator), for
example, need a Claude account. Where a feature is not available, its view says why instead of looking
empty.

## Adding a login

Pick the provider and choose **Add login**. The page's **Add account** button is the short way to another
Claude login.

- **Claude Code** opens the real `claude` login in an embedded terminal. Francois closes it as soon as
  the account is recognised, and names the account after its email. `Esc` cancels.
- **Codex, Grok and Gemini** ask for a label first, then you sign in from the new account's card and
  finish in your browser.

You can rename an account at any time. A Claude login that isn't finished within five minutes fails and
cleans up after itself. If the email is already registered, the login is refused: on that machine the
two accounts could not be kept apart, and Francois would rather say so than bill the wrong one.

If the credentials later disappear, the account stays in the list, marked **Needs login**, and you sign
in again on the same card.

## Adding an API key

**Add key** registers an endpoint that speaks the OpenAI `/chat/completions` format: a label, a base
URL, a key, and optionally the list of models to offer. OpenAI, Google, Moonshot, OpenRouter, DeepSeek,
xAI and Qwen have their URL filled in; **Custom endpoint** takes any other. The URL must use `https`,
except on `localhost`. **Test** checks it before you save.

The key is written to its own file in the account's directory, not to the account list. These sessions
use six tools — Read, Write, Edit, Grep, Glob and Bash — and each call goes through the same
[approvals and rules](/guide/conversation-and-permissions) as a Claude session.

## What accounts share

Each login has its own configuration directory, which is what keeps the credentials apart. The built-in
Claude account is the exception: it uses your ordinary `~/.claude`.

- **Claude Code.** A new directory would start without the commands, agents and skills you installed
  globally, so Francois links them in from `~/.claude`: `commands`, `agents`, `skills`, `templates`,
  `pipeline`, `workflows`, `hooks`, `plugins` and `settings.json`. On Windows, `settings.json` is
  copied, so later changes to the global one don't follow. Something the account already has is never
  replaced, and history and sessions are never shared.
- **Codex.** Skills, agents, hooks, rules, prompts, `AGENTS.md` and most of `config.toml` — MCP servers
  included — come from your global `~/.codex`. Credentials and history do not.
- **Grok and Gemini** share nothing.

## Choosing the account of a session

Choose it in **New task**. A project can preselect one through its
[session defaults](/reference/configuration#session-defaults), and one account is the default for
everything else (**Set default** on its card).

A session keeps its account for life, because its conversation belongs to that account's history. To
switch, start a new session.

**Removing** an account deletes its credentials from this machine. Its sessions fall back to the default
Claude account. The built-in account cannot be removed.

## Plan usage

The usage button in the app bar opens **Plan usage**: each limit of the plan with its percentage and
when it resets. It follows the account of the session you are looking at, and names it. The button turns
red when a limit is nearly reached or the figures cannot be read.

The same figures appear on each login's card in Settings, so you can compare accounts before choosing
one.

Usage is read for **Claude and Codex** logins. It refreshes every five minutes and shortly after a
session finishes a turn; **Refresh** asks again now. A failed read keeps the last figures and says so.
Grok, Gemini and API-key accounts have no meter here.

## Windows and WSL

A session running in WSL uses the same account directory as a native one, so you sign in once per
account, not once per distribution. The CLI itself still has to be installed inside the distribution.

## Old Pi accounts

Francois no longer runs Pi. Its saved sessions stay readable but cannot continue, and an old Pi account
can only be removed. Removing it leaves your Pi directory alone.
