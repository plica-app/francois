// contract/cohorte-tickets.ts — the tickets Cohorte handles: reading them and acting on them.
// Authored from specs/see-my-cohorte-tickets-and-how-many-wait-for-me.md §5 and the specs
// that amend it, up to approve-a-plan-reply-to-the-lead-and-answer-chec and
// type-my-own-decisions-in-a-terminal-inside-the-v and write-a-new-ticket-with-the-product-owner-from-t.
// Imports shared vocabulary from common.ts; never redefines it.
//
// Also specs/read-a-ticket-in-tabs-its-steps-on-one-line-and.md §5 (the ticket's notes and feedback).
//
// Also specs/read-what-a-ticket-changed-in-a-changes-tab.md (francois:cohorte:ticketMore →
// cohorte_ticket_more; francois:cohorte:fileDiff → cohorte_file_diff).
//
// Also specs/start-pause-or-stop-an-epic-run-from-the-view.md (francois:cohorte:epic → cohorte_epic;
// francois:cohorte:epicAct → cohorte_epic_act).
//
// Physical Tauri binding: francois:cohorte:tickets → command cohorte_tickets;
// francois:cohorte:act → command cohorte_act; francois:cohorte:answer → command cohorte_answer;
// francois:cohorte:decide → command cohorte_decide; francois:cohorte:startTalk → command
// cohorte_start_talk; francois:cohorte:replyTalk → command cohorte_reply_talk;
// francois:cohorte:dropTalk → command cohorte_drop_talk;
// francois:cohorte:sync → command cohorte_sync;
// francois:cohorte:followLog → command cohorte_follow_log; francois:cohorte:unfollowLog → command
// cohorte_unfollow_log (specs/follow-a-ticket-live-in-an-activity-tab.md);
// francois:cohorte:event → event francois://cohorte/event.
//
// Also specs/decide-with-a-button-not-a-terminal.md §5 (francois:cohorte:startDecision → command
// cohorte_start_decision; francois:cohorte:endDecision → command cohorte_end_decision).

import type { AccountId, ProjectId, Result } from './common';
import type { DiffLine } from './diff-view';
import type { ShellId } from './shell-terminal';

/** Display order. `unknown` comes last and is never counted. */
export const COHORTE_LANES = ['needsYou', 'running', 'readyToMerge', 'backlog', 'done', 'unknown'] as const;
export type CohorteLane = (typeof COHORTE_LANES)[number];

/**
 * What a `needsYou` ticket asks. `permission`: an agent asks to run something. `lost`: the process
 * driving it is gone (only Cohorte says so).
 */
export type CohorteAsk = 'validate' | 'checkpoint' | 'question' | 'permission' | 'lead' | 'failed' | 'lost';

/** The checkpoint a ticket waits at. */
export type CohorteCheckpoint = 1 | 2 | 3;

/**
 * A piece of a one-line text and how it is written. The `text`s of a list, put together, are exactly the plain
 * string beside it. Parts are absent when nothing in the text is styled: the plain string is then the whole truth.
 * A mark never sits in `text`; neighbours with the same style are one part
 * (specs/read-a-ticket-s-text-formatted-and-find-cohorte.md §5).
 */
export interface CohorteTextPart {
  text: string; // never empty
  code?: true;
  strong?: true;
  em?: true;
}

export interface CohorteTicketRow {
  id: string;
  /** Francois's project. */
  projectId: ProjectId;
  /** Sanitized by the core, without Markdown marks, ≤ 200 chars. */
  title: string;
  titleParts?: CohorteTextPart[];
  lane: CohorteLane;
  /** Present iff lane === 'needsYou'. */
  ask?: CohorteAsk;
  /**
   * Cohorte's own word for where the ticket is (its phase, else its status), sanitized,
   * ≤ 40 chars. Shown as is on an `unknown` row.
   * `building` or `framing` on a `backlog` row: in progress in the tracker, never taken by Cohorte.
   */
  state: string;
  /** The ticket's key in the tracker ("FRAN-133"), sanitized, ≤ 40 chars. Absent when it has none. */
  key?: string;
  /** Present only when ask === 'checkpoint' and Cohorte says which one. */
  checkpoint?: CohorteCheckpoint;
  /**
   * The reason Cohorte gives for a wait, sanitized, ≤ 300 chars. At a checkpoint: the checkpoint's own
   * reason first, else the wait's. Without Markdown marks, except when ask === 'permission': exactly what is
   * asked, no mark removed and no `detailParts`.
   */
  detail?: string;
  detailParts?: CohorteTextPart[];
  pr?: number;
  /** epoch ms, when Cohorte says it. */
  waitingSince?: number;
  /**
   * The epic it belongs to: the `id` of an entry of `epics` in the same project. Absent: none, or not
   * `grouped` (specs/see-the-backlog-under-its-epics-and-an-epic-in-t.md §5).
   */
  epic?: string;
  /** Ids of the tickets it depends on that are listed and not over, ≤ 50. Absent when there is none, or not `grouped`. */
  waitsFor?: string[];
}

export type CohorteProjectRead = 'loading' | 'ready' | 'unavailable';

/**
 * Why a project's tickets are not shown
 * (specs/say-clearly-why-the-cohorte-view-is-empty-or-stu.md §5). Texts are sanitized by the core.
 */
export type CohorteProblem =
  /** `distro`: the WSL distribution that was searched. */
  | { kind: 'notInstalled'; distro?: string }
  /** `schema`: the schema it answered in, ≤ 80 chars. */
  | { kind: 'newer'; schema: string }
  /**
   * The account that keeps this project's tickets. `folder`: what *Read them with* writes in
   * `cohorteDir`; absent when it cannot be written from here (the built-in account of a WSL
   * distribution).
   */
  | { kind: 'otherAccount'; accountId: AccountId; folder?: string }
  /** Started, nothing within the time limit. */
  | { kind: 'noAnswer' }
  /** Ended by itself; `detail`: its last error lines, ≤ 300 chars. */
  | { kind: 'stopped'; detail?: string }
  /** Did not start for another reason, or not a Cohorte answer. */
  | { kind: 'unreadable' }
  /**
   * The project's own `cohorteDir` is not a Claude folder, or is gone. Nothing is read from it.
   * Such a project has read 'unavailable', revision 0, source 0, no `talks`
   * (specs/say-which-folder-the-cohorte-folder-field-wants.md §5).
   */
  | { kind: 'wrongFolder' };

// ---------- the folders to offer (specs/say-which-folder-the-cohorte-folder-field-wants.md §5) ----------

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
 * In the order of spec FR-4, ≤ 8. [] when nothing was found, when the project does not use Cohorte, or
 * when its own folder already holds something for it. A folder that cannot be read is left out, never an
 * error. ok:false codes: 'PROJECT_NOT_FOUND' | 'INTERNAL'
 */
export type CohorteFoldersResponse = Result<{ folders: CohorteFolder[] }>;

export interface CohorteProjectState {
  projectId: ProjectId;
  read: CohorteProjectRead;
  /** Goes up each time the core has read this project's state again. Only its change has a meaning. */
  revision: number;
  /** Always present when read === 'unavailable'. With 'ready', only `otherAccount`. */
  problem?: CohorteProblem;
  /**
   * Which stream the project is read from. Only its change has a meaning: its tickets now come from
   * another place (another folder, another account), so nothing in them "just happened"
   * (specs/notify-me-when-a-cohorte-ticket-starts-waiting-f.md §5).
   */
  source: number;
  /** Only with read 'ready'. False: this Cohorte is older than 1.12 and publishes no conversation. */
  talks?: boolean;
  // `tracker` and `sync`: both or neither (specs/sync-the-tickets-with-jira-from-the-cohorte-view.md §5).
  /** The project's tickets are in this tracker. Absent: they are not, it is not known yet, or a sync cannot be offered. */
  tracker?: CohorteTracker;
  sync?: CohorteSync;
  /** Only with read 'ready'. True: this Cohorte (1.18) says which epic each ticket belongs to. */
  grouped?: boolean;
}

// ---------- the tracker (specs/sync-the-tickets-with-jira-from-the-cohorte-view.md §5) ----------

/** A remote tracker Francois knows how to name. */
export type CohorteTracker = 'jira';

export interface CohorteSync {
  /** `waiting`: asked, another project is being read first. */
  state: 'idle' | 'waiting' | 'running';
  /** epoch ms: end of the last sync started from Francois that succeeded. Kept over restarts. Absent: none. */
  at?: number;
  /**
   * Why the last one failed: Cohorte's words (sanitized, line breaks kept, ≤ 1000) or a sentence of spec §8. Only with
   * `idle`; gone at the next request for this project, and when the app restarts.
   */
  error?: string;
}

// francois:cohorte:sync — asks Cohorte to read the tracker again. invoke('cohorte_sync', payload)
export interface CohorteSyncRequest {
  /** Absent: every project that has a tracker. */
  projectId?: ProjectId;
}

/**
 * Returns at once; progress and results come as snapshots. A project already `waiting` or `running` is skipped: asking
 * twice starts nothing and is ok. ok:false codes: 'INVALID_INPUT' (no project to sync) · 'INTERNAL'.
 */
export type CohorteSyncResponse = Result<null>;

/** Only projects that use Cohorte appear in `projects`. The whole state, every time. */
export interface CohorteSnapshot {
  /** False until the core has worked out which projects use Cohorte; `projects` says nothing before. */
  planned: boolean;
  projects: CohorteProjectState[];
  /**
   * Sorted: lane order, then FR-8. Inside *Backlog*, the order is FR-4's for `tickets` and FR-3's for
   * `epics` (specs/see-the-backlog-under-its-epics-and-an-epic-in-t.md).
   */
  tickets: CohorteTicketRow[];
  /** In Cohorte's order, newest first. Of the `filed` ones, the 20 newest per project, without questions or message. */
  talks: CohorteTalk[];
  /** Sorted: lane order, then Cohorte's order. */
  epics: CohorteEpicRow[];
}

// ---------- epics (specs/start-pause-or-stop-an-epic-run-from-the-view.md §5) ----------

/** Counted on the states Cohorte's run gives its tickets, never worked out another way. */
export interface CohorteEpicFigures {
  total: number;
  merged: number; // state `done`
  active: number; // state `running`
  waiting: number; // state `you`
}

/** An epic of the list. Never in `CohorteSnapshot.tickets`: it is not counted, notified or listed with the sessions. */
export interface CohorteEpicRow {
  id: string;
  projectId: ProjectId;
  title: string; // sanitized, without Markdown marks, ≤ 200
  titleParts?: CohorteTextPart[];
  key?: string; // ≤ 40
  /**
   * In a `grouped` project: 'done' once the epic is over, else 'backlog', its run going or not
   * (`run.running` says it). Elsewhere: as before.
   */
  lane: 'running' | 'backlog' | 'done' | 'unknown';
  state: string; // Cohorte's status word, ≤ 40
  /** The run of the epic that the feed names. */
  run?: { running: boolean } & CohorteEpicFigures;
  /** Of all its tickets, the rejected ones left out. Present iff its project is `grouped`. */
  progress?: CohorteEpicProgress;
}

export interface CohorteEpicProgress {
  done: number;
  total: number;
}

// ---------- conversations with the product owner (specs/write-a-new-ticket-with-the-product-owner-from-t.md §5) ----------

/** Cohorte's word. `unknown`: a word this build does not know. */
export type CohorteTalkState = 'writing' | 'asks' | 'waits' | 'filed' | 'failed' | 'lost' | 'unknown';

/** A conversation with the product owner. `need` and `message` are Markdown source, sanitized, line breaks kept. */
export interface CohorteTalk {
  runId: string;
  projectId: ProjectId;
  title: string; // the first line of `need` that is not blank, one line, without Markdown marks, ≤ 200; else runId
  titleParts?: CohorteTextPart[];
  need: string; // the user's first words, ≤ 6000
  state: CohorteTalkState;
  /** Where its row goes. Absent: it has no row. Decided by the core. */
  lane?: CohorteLane;
  at?: number; // epoch ms, when it was opened
  since?: number; // epoch ms, when `state` began
  questions: CohorteLeadQuestion[]; // every question asked, in order, ≤ 20; [] unless state is 'asks'
  message?: string; // the product owner's last words, ≤ 8000
  error?: string; // why the turn failed, ≤ 1000
  tickets: string[]; // ids of the tickets it wrote
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

// francois:cohorte:startTalk — sends a need to the product owner. invoke('cohorte_start_talk', payload), ≤ 60 s
export interface CohorteStartTalkRequest {
  projectId: ProjectId;
  need: string; // sent as it is; the limits of COHORTE_WORDS_MAX
}

/*
 * ok: Cohorte took it; what is shown is read from Cohorte, never from this answer. ok:false codes, for startTalk,
 * replyTalk and dropTalk:
 * 'INVALID_INPUT' (no such project or conversation; words blank, too long, or holding a hidden control character) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) · 'COHORTE_ACTION_FAILED' (message: one sentence of spec §8) ·
 * 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'. No message ever repeats the user's words.
 */

/** runId: the new conversation, absent when Cohorte does not name it. */
export type CohorteStartTalkResponse = Result<{ runId?: string }>;

// francois:cohorte:replyTalk — one reply. invoke('cohorte_reply_talk', payload), ≤ 60 s
export interface CohorteReplyTalkRequest {
  projectId: ProjectId;
  runId: string;
  words: string; // sent as they are
  /** `since` of the conversation on screen, absent when it has none. Another value in the fresh read: nothing is sent. */
  askedAt?: number;
}

export type CohorteReplyTalkResponse = Result<null>;

// francois:cohorte:dropTalk — drops it. invoke('cohorte_drop_talk', payload), ≤ 60 s
export interface CohorteDropTalkRequest {
  projectId: ProjectId;
  runId: string;
}

export type CohorteDropTalkResponse = Result<null>;

// ---------- francois:cohorte:tickets — frontend -> core ----------

/** No payload. Last known state; spawns nothing, never waits. ok:false codes: 'INTERNAL'. */
export type CohorteTicketsResponse = Result<CohorteSnapshot>;

// ---------- francois:cohorte:check — frontend -> core ----------

// The screen opened, or *Look again*. Retries now what could not be read and looks for the tickets of
// projects that have none. Returns at once; results come as snapshots.
//   invoke('cohorte_check') → Promise<Result<null>>

/** No payload. ok:false codes: 'INTERNAL'. */
export type CohorteCheckResponse = Result<null>;

// ---------- francois:cohorte:event — core -> frontend ----------

export type CohorteEvent =
  | { type: 'cohorte.snapshot'; snapshot: CohorteSnapshot }
  | { type: 'cohorte.log'; followId: string; log: CohorteLog }
  /** It did not start, ended though nobody asked, or could not be read. Nothing more comes for this follow. */
  | { type: 'cohorte.logFailed'; followId: string };

// ---------- one ticket (specs/see-where-a-ticket-stands-and-what-it-asks-of-me.md §5) ----------

/** The seven steps, always present and in this order, plus the checkpoints that have something to show. */
export type CohorteLineId =
  | 'ticket'
  | 'plan'
  | 'checkpoint1'
  | 'build'
  | 'review'
  | 'checkpoint2'
  | 'verify'
  | 'ship'
  | 'merge';

/** `unknown`: Cohorte publishes nothing that says how this step went. Never a guess. */
export type CohorteLineState = 'done' | 'running' | 'waiting' | 'failed' | 'todo' | 'unknown';

export interface CohorteFlowLine {
  id: CohorteLineId;
  state: CohorteLineState;
  /** The fields below are absent when Cohorte does not publish them. */
  model?: string; // of the last run of the step, ≤ 40 chars
  verdict?: string; // review only, Cohorte's own word (SHIP, REVISE, BLOCK…), ≤ 40
  round?: number; // review only, when > 0
  startedAt?: number; // epoch ms, of the last run
  endedAt?: number; // epoch ms, of the last run; checkpoint1: when it was approved
  durationMs?: number; // sum of the finished runs of the step
  costUsd?: number; // sum of the runs of the step
  note?: string; // without Markdown marks, ≤ 300; checkpoint1: the recorded rationale; steps: the note of the last run
}

export interface CohorteQuestion {
  question: string; // ≤ 1000
  options: string[]; // labels, ≤ 20 × 300
}

/** What the ticket asks. Present iff it waits for the user or failed. */
export interface CohorteTicketAsk {
  kind: CohorteAsk;
  /** The line it belongs to. Absent when Cohorte does not say: shown above the flow. */
  line?: CohorteLineId;
  checkpoint?: 1 | 2 | 3;
  /**
   * Cohorte's words: Markdown source, sanitized, line breaks kept, ≤ 2000. kind 'permission': what the agent asks
   * to run, exactly as asked.
   */
  reason?: string;
  since?: number; // epoch ms
  questions: CohorteQuestion[]; // [] when none is published
  /** What can be answered from here, in the order of CohorteAnswer. [] when nothing. Decided by the core. */
  answers: CohorteAnswer[];
  /** Cohorte takes the answer to this one only in a terminal; `answers` is then []. */
  terminalOnly?: true;
  /** What the lead asks. Only for kind 'lead', and absent when Cohorte publishes neither form. */
  lead?: CohorteLeadAsk;
  /** What a stage asks, in full. Only for kind 'question'. Absent when Cohorte did not give it: `questions` is then shown. */
  request?: CohorteStageRequest;
}

/** One request of a stage. Every text is Markdown source, sanitized, line breaks kept. */
export interface CohorteStageRequest {
  id: string; // Cohorte's, opaque, ≤ 200
  stage?: string; // Cohorte's word (build, review, fix…), ≤ 40
  at?: number; // epoch ms, when Cohorte says it
  questions: CohorteStageQuestion[]; // 1 to 20, in Cohorte's order
  /**
   * It can be answered with francois:cohorte:answerQuestion. False: only in the terminal — also when the
   * answers could not fit one command line. Decided by the core.
   */
  answerable: boolean;
  /** Something was left out or shortened to fit these limits; `answerable` is then false. */
  cut?: true;
}

export interface CohorteStageQuestion {
  question: string; // ≤ 4000, line breaks kept
  header?: string; // ≤ 200
  multiSelect: boolean;
  options: CohorteStageOption[]; // ≤ 20
}

export interface CohorteStageOption {
  label: string; // ≤ 300, without its "(Recommended)" mark
  description?: string; // ≤ 2000, line breaks kept
  recommended?: true; // the label ended with that mark
}

/** Exactly one of the two: `questions` when there are any, else `message`. Markdown source, sanitized, line breaks kept. */
export interface CohorteLeadAsk {
  questions?: CohorteLeadQuestion[]; // 1 to 20
  message?: string; // ≤ 8000
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

export interface CohorteLeadQuestion {
  question: string; // ≤ 4000
  header?: string; // ≤ 200
  multiSelect: boolean;
  options: { label: string; description?: string }[]; // ≤ 20; label ≤ 300, description ≤ 2000
}

/** The published plan. Every text is Markdown source, sanitized, line breaks kept, ≤ 4000 chars; lists ≤ 100. */
export interface CohortePlan {
  summary: string;
  criteria: { id: string; text: string }[];
  contract?: string;
  surfaces: { key: string; tasks: string[] }[];
  risks: string[];
  assumptions: string[];
  coherence: string[];
  questions: string[];
  size?: string;
}

export interface CohortePullRequest {
  number: number;
  state?: string; // Cohorte's word, ≤ 40
  checks?: string; // Cohorte's word, ≤ 40
}

export interface CohorteTicketDetail {
  id: string;
  projectId: ProjectId;
  title: string;
  titleParts?: CohorteTextPart[];
  /** Cohorte's phase, else its status. */
  state: string;
  kind?: string; // ≤ 200 each, down to requester
  priority?: string;
  size?: string;
  key?: string;
  requester?: string;
  need?: string; // Markdown source, sanitized, line breaks kept, ≤ 4000
  value?: string; // Markdown source, sanitized, line breaks kept, ≤ 4000
  criteria: string[]; // each Markdown source, sanitized, line breaks kept
  dependsOn: string[];
  createdAt?: number; // epoch ms
  updatedAt?: number; // epoch ms
  /**
   * The ticket's notes: Markdown source, sanitized, line breaks kept, ≤ 20000 chars. Drawn as Markdown, never as HTML.
   * Absent when there are none.
   */
  notes?: string;
  /** `notes` was shortened to fit. */
  notesCut?: true;
  /** What the user answered about this ticket, in Cohorte's order. Markdown source, sanitized, line breaks kept, ≤ 100 × 4000. [] when none. */
  feedback: string[];
  /** The four below need a taken ticket. */
  branch?: string;
  worktree?: string;
  costUsd?: number;
  rounds?: number;
  /** Cohorte's record of it, else the number written on the ticket, then without `state` or `checks`. */
  pr?: CohortePullRequest;
  flow: CohorteFlowLine[];
  /** The line in hand. Absent when the ticket is over, or Cohorte does not say. */
  current?: CohorteLineId;
  ask?: CohorteTicketAsk;
  plan?: CohortePlan;
  /** What Cohorte's answer allows now, in the order of CohorteAction. [] when nothing. Decided by the core. */
  actions: CohorteAction[];
  /** Asked of Cohorte, not applied yet. */
  pending?: 'pause' | 'stop';
  /** What can be decided now, in display order, the main one first. [] when nothing can, or not from here. */
  decisions: CohorteDecision[];
  /** The ticket's terminal, still running or ended but not closed. */
  terminal?: CohorteTerminal;
}

// ---------- acting on a ticket (specs/take-pause-or-stop-a-ticket-from-the-view.md §5) ----------

/** What the user can ask of a ticket. `resume` only withdraws a pause that is still pending. */
export type CohorteAction = 'take' | 'pause' | 'resume' | 'stop';

// francois:cohorte:act — runs one action. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_act', payload) → Promise<Result<null>>
export interface CohorteActRequest {
  projectId: ProjectId;
  id: string;
  action: CohorteAction;
}

/**
 * ok: Cohorte accepted; the new state is read from Cohorte, never from this answer. ok:false codes:
 * 'INVALID_INPUT' (no such ticket in the last known state) ·
 * 'COHORTE_REFUSED' (Cohorte said no; message: its words, sanitized, line breaks kept, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (not possible any more, already acting on it, did not start, no answer in time,
 * unreadable; message: one plain sentence, spec §8) ·
 * 'COHORTE_READ_FAILED' (the read before the action failed, nothing was asked) · 'INTERNAL'.
 *
 * The sentences of spec §8, carried in `message` by the core for 'COHORTE_ACTION_FAILED' and
 * 'COHORTE_READ_FAILED', shown as is by the frontend (which alone adds "Cohorte refused:" to a refusal):
 *   not possible any more → "The ticket has moved on. Nothing was done."
 *   already acting        → "Another action is running on this ticket."
 *   did not start         → "Cohorte did not start. Nothing was done."
 *   no answer, unreadable → "Cohorte did not confirm. The ticket shows what it reports."
 *   take that ended at once (`detached: null`) → "Cohorte stopped right after it started. The ticket shows what it reports."
 *   read failed           → "Could not read this ticket. Nothing was done."
 */
export type CohorteActResponse = Result<null>;

// ---------- decisions (specs/type-my-own-decisions-in-a-terminal-inside-the-v.md §5) ----------

/**
 * What only a person decides. `answer`: a stage's question or an agent's permission request.
 * `approve`: a plan, with no words. Never listed in `CohorteTicketDetail.decisions`; possible when
 * `ask.answers` holds it.
 */
export type CohorteDecision =
  | 'validate'
  | 'reject'
  | 'ship'
  | 'correct' // checkpoint 3: Cohorte takes the correction from a person only
  | 'merge'
  | 'defer'
  | 'reframe'
  | 'abandon'
  | 'takeOver'
  | 'answer'
  | 'approve';

/** The terminal open on a ticket. Bytes, size, exit and closing go through the `shell` domain. */
export interface CohorteTerminal {
  shellId: ShellId;
  decision: CohorteDecision;
  /** What runs in it, for display: "cohorte checkpoint export-csv approve --detach". */
  command: string;
  /** True: it only follows a run that goes on without it. False: closing it stops what runs in it. */
  follows: boolean;
}

// francois:cohorte:decide — opens the ticket's terminal on this decision. Decides nothing.
//   invoke('cohorte_decide', payload) → Promise<Result<CohorteTerminal>>
export interface CohorteDecideRequest {
  projectId: ProjectId;
  id: string;
  decision: CohorteDecision;
}

/**
 * ok:false codes: 'INVALID_INPUT' (no such ticket, or this decision is not possible now) ·
 * 'COHORTE_READ_FAILED' · 'PTY_ERROR' (the terminal or `cohorte` did not start) · 'INTERNAL'.
 */
export type CohorteDecideResponse = Result<CohorteTerminal>;

// ---------- deciding with a button (specs/decide-with-a-button-not-a-terminal.md §5) ----------

/** What a button decides. `answer` and `correct` still open the terminal: the user types them there. */
export type CohorteClickDecision = Exclude<CohorteDecision, 'answer' | 'correct'>;

/** Those the user confirms after reading Cohorte's words. The others are confirmed by the click itself. */
export const COHORTE_CONFIRMED = ['reject', 'ship', 'merge', 'abandon', 'takeOver'] as const;

/** `asks` and `says`: Cohorte's words, sanitized plain text, line breaks kept, ≤ 4000. */
export type CohorteDecisionStep =
  /** Cohorte took it. The new state is read from Cohorte, never from this. */
  | { kind: 'taken' }
  /** Cohorte waits for a yes. Nothing is decided. `token`: opaque, valid once. */
  | { kind: 'confirm'; token: string; asks: string }
  /** Cohorte asked something else. It got no answer and was closed. `confirmed`: a yes had already been given. */
  | { kind: 'unexpected'; says: string; confirmed: boolean };

// francois:cohorte:startDecision — runs the decision up to Cohorte's confirmation (≤ 60 s).
//   invoke('cohorte_start_decision', payload) → Promise<Result<CohorteDecisionStep>>
export interface CohorteStartDecisionRequest {
  projectId: ProjectId;
  id: string;
  decision: CohorteClickDecision;
  /** `reframe`: required. `defer`: optional. Any other decision: INVALID_INPUT. Sent as they are. */
  words?: string;
  /** `ask.since` of the ask on screen, absent when it has none. Another value in the fresh read: nothing is run. */
  askedAt?: number;
}

/**
 * ok:false codes (both commands): 'INVALID_INPUT' (no such ticket; words missing, not allowed, too long or with a
 * hidden control character: nothing was read or run) · 'COHORTE_REFUSED' (Cohorte's words, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (one sentence of FR-9) · 'COHORTE_READ_FAILED' (nothing was run) · 'INTERNAL'.
 * No message repeats `words`.
 */
export type CohorteStartDecisionResponse = Result<CohorteDecisionStep>;

// francois:cohorte:endDecision — the user's click on a `confirm` step (≤ 60 s). Never returns `confirm`.
//   invoke('cohorte_end_decision', payload) → Promise<Result<CohorteDecisionStep | null>>
export interface CohorteEndDecisionRequest {
  token: string;
  /** false: Cancel. Cohorte is closed unanswered; the result is null, also when the token is no longer known. */
  confirm: boolean;
}
export type CohorteEndDecisionResponse = Result<CohorteDecisionStep | null>;

// ---------- answering a ticket (specs/approve-a-plan-reply-to-the-lead-and-answer-chec.md §5) ----------

/** What the user can answer. `reply` goes to the lead, whether it waits or its plan does. */
export type CohorteAnswer = 'reply' | 'approve' | 'correct' | 'continue';

/** The longest text that can be sent, in UTF-16 code units (`string.length`). */
export const COHORTE_WORDS_MAX = 6000;

// francois:cohorte:answer — sends one answer in the user's words. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_answer', payload) → Promise<Result<null>>
export interface CohorteAnswerRequest {
  projectId: ProjectId;
  id: string;
  answer: CohorteAnswer;
  /** Sent as they are: never trimmed, cut or completed. */
  words: string;
  /** `ask.since` of the ask on screen, absent when it has none. Another value in the fresh read: nothing is sent. */
  askedAt?: number;
}

/**
 * ok: Cohorte took the answer; the new state is read from Cohorte, never from this answer. ok:false codes, as for
 * CohorteActResponse:
 * 'INVALID_INPUT' (no such ticket; words blank, too long, or holding a control character other than a line break or
 * a tab; nothing was read or sent) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (message: one sentence of spec §8) · 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'.
 * No message ever repeats `words`.
 */
export type CohorteAnswerResponse = Result<null>;

// francois:cohorte:answerQuestion — answers one request, whole. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_answer_question', payload) → Promise<Result<null>>
export interface CohorteAnswerQuestionRequest {
  projectId: ProjectId;
  id: string; // the ticket
  /** `ask.request.id` of the request on screen. No longer waiting in the fresh read: nothing is sent. */
  request: string;
  /** One per question, in the order of `request.questions`. */
  answers: CohorteQuestionAnswer[];
}

export interface CohorteQuestionAnswer {
  /** Indexes in `options`, without repeats. One at most when `multiSelect` is false. */
  chosen: number[];
  /** The user's own words, sent as they are. Absent: none. With `chosen` only when `multiSelect` is true. */
  words?: string;
}

/**
 * ok: Cohorte took the answers; the new state is read from Cohorte, never from this answer. ok:false codes:
 * 'INVALID_INPUT' (no such ticket; an empty answer; an index or a number of answers that does not fit; words blank,
 * holding a hidden control character, or over COHORTE_WORDS_MAX in total) ·
 * 'COHORTE_REFUSED' (Cohorte's words, sanitized, ≤ 1000) ·
 * 'COHORTE_ACTION_FAILED' (message: one sentence of spec §8) · 'COHORTE_READ_FAILED' (nothing was sent) · 'INTERNAL'.
 * No message ever repeats the user's words.
 */
export type CohorteAnswerQuestionResponse = Result<null>;

// francois:cohorte:ticket — reads one ticket now: one short process, or two when a stage asks a question,
// each ≤ 10 s.
//   invoke('cohorte_ticket', payload) → Promise<Result<CohorteTicketDetail>>
export interface CohorteTicketRequest {
  projectId: ProjectId;
  id: string;
}

/**
 * ok:false codes: 'INVALID_INPUT' (no such ticket in the last known state) · 'COHORTE_READ_FAILED'
 * (did not start, timed out, exited non-zero, too large, unreadable, or another schema major) ·
 * 'INTERNAL'.
 */
export type CohorteTicketResponse = Result<CohorteTicketDetail>;

// ---------- what a ticket changed (specs/read-what-a-ticket-changed-in-a-changes-tab.md §5) ----------

export interface CohorteChangedFile {
  path: string; // from the project's root, "/" separated, one line, ≤ 1000
  status: 'added' | 'modified' | 'deleted';
  additions: number;
  deletions: number;
  binary: boolean;
  /** Cohorte did not count its lines: the two figures say nothing. */
  uncounted?: true;
}

/** A part of the project, as Cohorte names it. */
export interface CohorteChangeGroup {
  name: string; // ≤ 200
  additions: number;
  deletions: number;
  files: CohorteChangedFile[];
}

/** What the ticket changed, compared to the commit it left the default branch at. */
export interface CohorteChanges {
  groups: CohorteChangeGroup[]; // Cohorte's order
  files: number; // every changed file, the ones left out included
  more: number; // files left out of `groups`, by Cohorte or by the limit of 2000
  /** Why the changes cannot be read (its worktree is gone…): Cohorte's words, ≤ 300. `groups` is then []. */
  error?: string;
}

/** What `ticket show --detail` adds to a ticket. One read for every tab that needs it. */
export interface CohorteTicketMore {
  /** Absent: this Cohorte does not publish it (before 1.16), or the ticket has no worktree on record. */
  changes?: CohorteChanges;
  /** Present when Cohorte publishes something to decide. */
  decide?: CohorteDecide;
  /** Present when Cohorte says the checks of the pull request are red. */
  red?: CohorteRedChecks;
  /** Present when this Cohorte publishes it (1.16) and has taken the ticket, even before any run. */
  activity?: CohorteActivity;
}

// ---------- what a ticket is doing (specs/follow-a-ticket-live-in-an-activity-tab.md §5) ----------

/** Texts are sanitized; a finding's `problem` is Markdown source. */
export interface CohorteActivity {
  /** Oldest first, the 200 newest. The merges of the default branch (`sync`) are left out. */
  runs: CohorteRun[];
  /** Of the last review, as Cohorte publishes them. ≤ 100 each. */
  findings: CohorteFinding[];
  leftAside: CohorteFinding[];
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

/** `unknown`: a word this build does not know. */
export type CohorteRunState = 'running' | 'done' | 'failed' | 'stopped' | 'unknown';

/** A figure Cohorte does not publish is absent, never 0. */
export interface CohorteRun {
  id: string; // Cohorte's, opaque, ≤ 200
  stage: string; // Cohorte's word (build, review, fix, verify, ship…), ≤ 40
  state: CohorteRunState;
  model?: string; // ≤ 40
  verdict?: string; // Cohorte's word, ≤ 40
  startedAt?: number; // epoch ms
  endedAt?: number;
  costUsd?: number;
  note?: string; // one line, without Markdown marks, ≤ 300
  noteParts?: CohorteTextPart[];
}

export interface CohorteFinding {
  severity: string; // Cohorte's word (MEDIUM, LOW…), ≤ 40
  where?: string; // ≤ 1000
  problem: string; // Markdown source, sanitized, line breaks kept, ≤ 4000
}

/** The end of the log, whole each time: a sliding window that replaces the one before. */
export interface CohorteLog {
  /** The run it is about; the same `id` as in `runs`. Absent: nothing ran yet. */
  run?: { id: string; stage?: string; running: boolean };
  lines: CohorteLogLine[]; // Cohorte's order, oldest first: its 80 newest, ≤ 200 here
}

export interface CohorteLogLine {
  /** `text`: the agent's words. `you`: the user's. `unknown`: a word this build does not know. */
  kind: 'text' | 'tool' | 'info' | 'error' | 'you' | 'unknown';
  text: string; // ≤ 8000, line breaks kept
  /** `text` was shortened to fit. */
  cut?: true;
}

// francois:cohorte:followLog — follows the ticket's log. invoke('cohorte_follow_log', payload). Returns at once.
export interface CohorteFollowLogRequest {
  projectId: ProjectId;
  id: string;
  followId: string; // uuid-v4, made by the frontend
}
/** Ends the follow before it, if any. ok:false codes: 'INVALID_INPUT' (no such ticket, not a uuid) · 'INTERNAL'. */
export type CohorteFollowLogResponse = Result<null>;

// francois:cohorte:unfollowLog — ends it. invoke('cohorte_unfollow_log', payload)
export interface CohorteUnfollowLogRequest {
  followId: string;
}
/** ok also when that follow is over or was replaced: only the one named is ended. ok:false codes: 'INTERNAL'. */
export type CohorteUnfollowLogResponse = Result<null>;

// ---------- what there is to decide (specs/see-what-there-is-to-decide-in-a-decide-tab.md §5) ----------

/** Texts are Markdown source, sanitized, line breaks kept, ≤ 4000; lists ≤ 100, unless said otherwise. */
export interface CohorteDecide {
  /** When the checkpoint it is about was opened (epoch ms), read in the same answer. Compared with `ask.since`. */
  since?: number;
  /** Cohorte says the ticket is ready to ship: shipping confirms `choices`. */
  ready?: true;
  /** Something Cohorte could not read, in its words. The figures below are then not the whole truth. */
  unread?: string;
  /** Open points of a stop. */
  points: { kind?: string; where?: string; what: string; needs?: string }[];
  /** Items no stage can do. */
  items: { item: string; why?: string; needs?: string }[];
  criteria: CohorteProof;
  choices: { question: string; chosen: string; why?: string }[];
  /** Small choices made without a question, when > 0. Only counted. */
  smallChoices?: number;
  /** What the review left aside. Absent: Cohorte does not say, never "nothing". */
  leftAside?: { counts: { severity: string; n: number }[]; first?: string };
  costUsd?: number;
  /** Absent: not published, never 0. */
  workMs?: number;
  waitedMs?: number;
  /** Something was left out or shortened to fit these limits. */
  cut?: true;
}

/** `total` = notProven + proven + unknown. Worked out by the core; what does not add up goes to `unknown`. */
export interface CohorteProof {
  total: number;
  notProven: number;
  proven: number;
  /** Neither said proven nor said not proven. */
  unknown: number;
  /** Those of `notProven` that Cohorte describes; the others are only counted. */
  open: { text: string; why?: string; deferred?: true }[];
  /** Cohorte names the proven ones by id. `text`: from the plan, absent when the plan has no such id. */
  provenIds: { id: string; text?: string }[];
  /** What proved them, all together ("tests", "review"). Cohorte does not say it for each one. */
  provenBy: string[];
}

/** What Cohorte can do about red checks. `unknown`: a word this build does not know. */
export type CohorteRepair =
  | 'start' // *Repair* is offered; only in the phase `pr`
  | 'ask' // the ticket waits at checkpoint 2: *Continue* repairs
  | 'off' | 'other' | 'gone' | 'unpushed' | 'late' | 'elsewhere' | 'unknown'; // it cannot, and why

export interface CohorteRedChecks {
  pr: number;
  /** `errors`: the first lines of each, ≤ 20 × 1000. `why`: Cohorte's words when it has no error to show. */
  failed: { name: string; tookMs?: number; errors: string[]; why?: string }[];
  /** Jobs that neither passed nor failed, with Cohorte's word. */
  other: { name: string; conclusion: string }[];
  /** Absent: not known. */
  passed?: number;
  repair: CohorteRepair;
  /** Cohorte's own words, ≤ 1000. */
  note?: string;
  cut?: true;
}

// francois:cohorte:repair — lets Cohorte repair the red checks. invoke('cohorte_repair', payload), ≤ 90 s (30 s read, 60 s run)
export interface CohorteRepairRequest {
  projectId: ProjectId;
  id: string;
  /** `red.pr` on screen. Another one in the fresh read: nothing is started. */
  pr: number;
}
/** ok: Cohorte accepted; the state is read from Cohorte, never from this answer. Codes as for CohorteActResponse. */
export type CohorteRepairResponse = Result<null>;

// francois:cohorte:ticketMore — one short process, ≤ 30 s. invoke('cohorte_ticket_more', payload)
//   payload: CohorteTicketRequest
/** ok:false codes, as for CohorteTicketResponse. */
export type CohorteTicketMoreResponse = Result<CohorteTicketMore>;

// francois:cohorte:fileDiff — one short process, ≤ 10 s. invoke('cohorte_file_diff', payload)
export interface CohorteFileDiffRequest {
  projectId: ProjectId;
  id: string;
  path: string; // CohorteChangedFile.path
}

/** `hunk`: Cohorte's heading as it is ("lines 382–402  export interface X {"). `note`: its words between two lines. */
export type CohorteDiffLine = DiffLine | { kind: 'note'; text: string };

export interface CohorteFileDiff {
  path: string;
  /** Cohorte's order and numbers. Texts ≤ 2000. [] when nothing can be shown. */
  lines: CohorteDiffLine[];
  note?: string; // Cohorte's words on what is not shown, ≤ 300; absent when it gives none
  /** Francois left lines out to fit its limit of 5000. */
  cut?: true;
}

/**
 * ok:false codes: 'INVALID_INPUT' (no such ticket, or a path that is empty, absolute, too long, starts with "-", or holds
 * ".." or a control character; nothing was started) · 'COHORTE_READ_FAILED' · 'INTERNAL'.
 */
export type CohorteFileDiffResponse = Result<CohorteFileDiff>;

// ---------- one epic and its run (specs/start-pause-or-stop-an-epic-run-from-the-view.md §5) ----------

/** `resume` lifts a pause or a stop. It answers no checkpoint: it is only offered with Cohorte ≥ 1.12. */
export type CohorteEpicAction = 'start' | 'pause' | 'resume' | 'stop';

/** Why an action one could expect is not offered. */
export type CohorteEpicHold =
  | 'nothingLeft' // no ticket, or every ticket is over
  | 'notValidated' // every ticket left still waits for its validation
  | 'resumeNeeds112' // paused or stopped, and this Cohorte is older than 1.12
  | 'noControl'; // this Cohorte does not say whether its run is paused: too old to hold it

export interface CohorteEpicTicket {
  id: string;
  title: string; // without Markdown marks, ≤ 200
  titleParts?: CohorteTextPart[];
  state: string; // the phase, else the status, ≤ 40; shown only for a ticket the snapshot does not list
  dependsOn: string[]; // ticket ids
  /** Part of the run. False: added to the epic since. True everywhere when there is no run. */
  inRun: boolean;
  error?: string; // the run's own words about this ticket, ≤ 300
  key?: string; // ≤ 40
}

/** What the run has used so far, over its tickets. A figure Cohorte does not publish is absent, never 0. */
export interface CohorteEpicTotals {
  decisions?: number;
  permissions?: number;
  reviewRounds?: number;
  costUsd?: number;
  durationMs?: number;
  waitedMs?: number; // the part of durationMs spent waiting for the user
}

export interface CohorteEpicDetail {
  id: string;
  projectId: ProjectId;
  title: string;
  titleParts?: CohorteTextPart[];
  state: string;
  key?: string;
  goal?: string; // the epic's need: Markdown source, sanitized, line breaks kept, ≤ 4000
  /** In the run's order, then the others in Cohorte's. A rejected ticket outside the run is left out. */
  tickets: CohorteEpicTicket[];
  run?: { running: boolean; paused: boolean; startedAt?: number; totals: CohorteEpicTotals } & CohorteEpicFigures;
  /** Tickets not over yet, and those of them still to validate. */
  left: number;
  notValidated: number;
  /** Tickets at a time: the run's own number, else 2. */
  parallel: number;
  actions: CohorteEpicAction[]; // in the order of CohorteEpicAction; [] when nothing. Decided by the core.
  hold?: CohorteEpicHold;
  value?: string; // why it is worth it: Markdown source, sanitized, line breaks kept, ≤ 4000
  requester?: string; // ≤ 200
  priority?: string; // Cohorte's word, ≤ 40
  createdAt?: number; // epoch ms, the day it was written
  progress: CohorteEpicProgress; // from the same read as `tickets`
}

// francois:cohorte:epic — reads one epic now (two short processes, ≤ 10 s each).
//   invoke('cohorte_epic', payload) → Promise<Result<CohorteEpicDetail>>
export interface CohorteEpicRequest {
  projectId: ProjectId;
  id: string;
}
/** ok:false codes: 'INVALID_INPUT' (no such epic in the last known state) · 'COHORTE_READ_FAILED' · 'INTERNAL'. */
export type CohorteEpicResponse = Result<CohorteEpicDetail>;

// francois:cohorte:epicAct — runs one action. Resolves when Cohorte has answered (≤ 60 s).
//   invoke('cohorte_epic_act', payload) → Promise<Result<null>>
export interface CohorteEpicActRequest {
  projectId: ProjectId;
  id: string;
  action: CohorteEpicAction;
}
/** ok: Cohorte accepted; the state is read from Cohorte, never from this answer. Codes as for CohorteActResponse. */
export type CohorteEpicActResponse = Result<null>;
