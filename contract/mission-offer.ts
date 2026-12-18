// contract/mission-offer.ts — PLIC-28 (MI-8, epic PLIC-19 « Missions »).
//
// Francois's mirror of the Hameau ↔ Francois contract (Hameau `docs/spec/missions.md`, section
// "Hameau and Francois: `mission.offer`"). The two projects share no code: Hameau keeps its own
// types. Two halves:
//  * the pipe verbs Hameau calls (`mission.offer` / `mission.wait` / `mission.cancel`), over the
//    cli-companion server (contract/cli-companion.ts). They answer states and codes only.
//  * the card the person answers in Francois — `francois:mission:current` / `accept` / `decline`
//    + `francois:mission:event`. Start and Refuse exist only here, never on the pipe.
//
// Errors (contract/error-code.ts): MISSION_DISABLED (missions off — the default),
// MISSION_UNKNOWN_PROJECT (`cwd` is the root of no project), MISSION_PROVIDER_UNAVAILABLE (the
// tool cannot run a mission here), MISSION_BUSY (an offer is already open), MISSION_NOT_FOUND
// (unknown offerId), INVALID_INPUT (any other param, value or shape).

import type { SessionId } from './common';

/** The three tools a mission may name. */
export type MissionProvider = 'claude' | 'codex' | 'grok';

// ---- pipe: mission.offer ----
/** Exactly these params; any other (mode, prompt, model, account, branch…) is INVALID_INPUT. */
export interface MissionOfferParams {
  offerId: string; // UUID v4, lowercase, chosen by Hameau
  ticket: string; // ^[A-Z][A-Z0-9]{1,9}-[1-9][0-9]{0,6}$
  provider: MissionProvider;
  cwd: string; // absolute; a selector compared with project roots, never opened
  ttlMs: number; // integer, 1000 … 600000
}

export type MissionOfferState =
  | 'awaitingApproval'
  | 'declined' // final
  | 'expired' // final
  | 'cancelled' // final
  | 'accepted'
  | 'started'
  | 'finished' // final
  | 'failed'; // final, with `code`

export type MissionFailCode = 'changed' | 'worktree' | 'launch' | 'unsupported' | 'francois';

export interface MissionOfferResult {
  offerId: string;
  state: 'awaitingApproval';
}

// ---- pipe: mission.wait ----
export interface MissionWaitParams {
  offerId: string;
  timeoutMs?: number; // default 110000, clamped 1000 … 540000
}
export interface MissionWaitResult {
  timedOut: boolean;
  offerId: string;
  state: MissionOfferState;
  code?: MissionFailCode; // with `failed`
  sessionId?: SessionId; // with `started` / `finished`
}

// ---- pipe: mission.cancel ----
export interface MissionCancelParams {
  offerId: string;
}
/** `cancelled` when it was still waiting, else its current state. */
export interface MissionCancelResult {
  offerId: string;
  state: MissionOfferState;
}

// ---- the card (francois:mission:*) ----

/** The ticket as Francois read it with its own Jira account — untrusted text, shown as plain text. */
export interface MissionTicketText {
  key: string;
  url: string;
  site: string | null;
  summary: string;
  description: string;
  criteria: string[];
  reporter: string | null; // Jira's reporter: who filed the ticket, not necessarily who wrote this text (PLIC-31 F8)
  updatedAt: number | null; // epoch ms
  comments: { author: string; createdAt: number; body: string }[]; // empty unless the local setting includes them
}

/** Everything the launch uses, resolved by Francois once; the fingerprint covers the same plan. */
export interface MissionCard {
  requestedThrough: string; // what the pipe established about who asked (PLIC-31 M2) — never a name it cannot prove
  ticket: MissionTicketText;
  project: { id: string; name: string };
  folder: string;
  head: { hash: string; author: string; date: string; subject: string }; // author/date/subject: from the repository
  branch: string; // mission/<KEY>, created by the launch
  worktree: string;
  // program: the absolute path launched (PLIC-31 M3) — never a PATH lookup; its size, time and
  // file id are in the fingerprint, so an update between the card and Start is refused.
  tool: { provider: MissionProvider; label: string; notes: string[]; program: string };
  git: { program: string; version: string };
  account: { id: string; label: string | null };
  model: string | null; // null: the tool's default
  effort: string | null;
  responseMode: string | null;
  mode: string; // the effective permission mode (read-only ceiling)
  disabled: string[];
  yourRules: string;
  jira: { comments: boolean; startWrite: boolean };
}

/**
 * `francois:mission:current` — the offer waiting for the person; else the last one they started,
 * until they close it (`francois:mission:dismiss`), so the outcome of Start is seen; else `null`.
 * `reason` on `failed` is for this card only — Hameau gets the code alone.
 */
export type MissionCurrent =
  | null
  | {
      offerId: string;
      ticket: string;
      receivedAt: number; // epoch ms
      expiresAt: number; // epoch ms
    } & (
      | { status: 'preparing' }
      | { status: 'blocked'; reason: string } // only Refuse
      // startableAt: null until the webview reported the card visible (`mission_shown`), then
      // that moment + 2 s; hidden again, null again (PLIC-31 F7).
      | { status: 'ready'; startableAt: number | null; fingerprint: string; card: MissionCard }
      | { status: 'starting' }
      | { status: 'started'; sessionId: SessionId | null }
      | { status: 'failed'; code: MissionFailCode | null; reason: string }
    );

/** `francois:mission:shown` — the card is visible on screen (`true`) or hidden again (PLIC-31 F7). */
export interface MissionShownInput {
  offerId: string;
  visible: boolean;
}

/** `francois:mission:accept` — Start. Refused unless `fingerprint` is the shown card's. */
export interface MissionAcceptInput {
  offerId: string;
  fingerprint: string;
}
/** `francois:mission:decline` — Refuse; `francois:mission:dismiss` — close a started offer's card. */
export interface MissionDeclineInput {
  offerId: string;
}

/** `francois://mission/event`: read `current` again. */
export interface MissionEvent {
  type: 'changed';
}
