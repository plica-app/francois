// The Cohorte tickets, as the core last reported them, and the one the user chose. A store of
// its own, apart from the app store: the choice is kept while the app stays open, nothing is
// persisted.

import { create } from 'zustand';
import type {
  CohorteAction,
  CohorteAnswer,
  CohorteClickDecision,
  CohorteDecision,
  CohorteDecisionStep,
  CohorteSnapshot,
  CohorteTicketDetail,
  CohorteTicketRequest,
} from '../../contract/cohorte-tickets';
import type { ShellId, ShellOwner } from '../../contract/shell-terminal';
import {
  cohorteAct,
  cohorteAnswer,
  cohorteAnswerQuestion,
  cohorteCheck,
  cohorteDecide,
  cohorteEndDecision,
  cohorteRepair,
  cohorteStartDecision,
  cohorteSync,
  cohorteTicket,
  cohorteTickets,
  onCohorteEvent,
} from './cohorte-api';
import { shellDispose } from './api';
import { askId, canSend, SETTLE_MS, settledDraft, type CohorteAnswerFailure, type CohorteDraft } from './cohorte-answers';
import {
  decisionOffered,
  handAfter,
  inFlight,
  mayConfirm,
  mayStartWords,
  needsConfirmation,
  startRequest,
  takesWords,
  type DecisionHand,
  type WordsDecision,
} from './cohorte-confirm';
import { lateResume } from './cohorte-late-resume';
import { changesHidden, changesLeft, changesShown, changesTicketRead, hasChangesTab, useCohorteChangesStore } from './cohorteChangesStore';
import {
  chooseOption as chosenIn,
  GONE_MESSAGE,
  mergeNotice,
  newDraft,
  NOT_CONFIRMED,
  noticeOf,
  payload,
  settleRequest,
  writeWords,
  type GoneNotice,
  type RequestDraft,
} from './cohorte-requests';
import { askTab, hasActivityTab, hasDecideTab, nextTabChoice, type CohorteTab, type TabChoice } from './cohorte-tabs';
import type { NewTicketDraft, TalkDraft } from './cohorte-talks';

/** What holds a ticket while it runs: one of the four actions, or *Repair*. */
export type CohorteRunning = CohorteAction | 'repair';

/** Why the last action on a ticket did not go through, as the core said it. */
export interface CohorteFailure {
  action: CohorteRunning;
  code: string;
  message: string;
}

/** A timer can fire a little early: the read it starts must still be `SETTLE_MS` after the send. */
const TIMER_MARGIN_MS = 50;

export const ticketKey = ({ projectId, id }: CohorteTicketRequest): string => `${projectId}\u0000${id}`;

const without = <T>(record: Record<string, T>, key: string): Record<string, T> => {
  const rest = { ...record };
  delete rest[key];
  return rest;
};

/** What this window knows of a ticket's terminal. A terminal with no entry, or no `typed`, was
    opened before a reload and counts as typed (FR-8). */
export interface CohorteTerminalState {
  typed?: boolean;
  ended?: boolean;
  /** Its past output was written back once. */
  attached?: boolean;
}

interface CohorteState {
  /** The actions in flight, by `ticketKey`. */
  acting: Record<string, CohorteRunning>;
  /** The pull request *Repair* was clicked once for (FR-13). */
  repairAsked: number | null;
  /** The last failure of each ticket, by `ticketKey`. */
  failures: Record<string, CohorteFailure>;
  /** The words typed for each ticket and what became of them, by `ticketKey`. In memory only. */
  answers: Record<string, CohorteDraft>;
  /** What is chosen and typed for each ticket's stage request, by `ticketKey`. In memory only. */
  requests: Record<string, RequestDraft>;
  /** What was typed for a question that is gone (FR-15), by `ticketKey`. */
  gone: Record<string, GoneNotice>;
  /** *Stop now* was clicked once on the chosen ticket (FR-7). */
  confirming: boolean;
  /** `null` until the first read or event lands. */
  snapshot: CohorteSnapshot | null;
  /** Why the first read failed; cleared by the next event. */
  error: string | null;
  /** `cohorte_sync` has not answered yet. */
  syncAsking: boolean;
  /** The last `cohorte_sync` was refused or did not reach the core. Kept until the next click. */
  syncError: { projectId: string | null; message: string } | null;
  chosen: CohorteTicketRequest | null;
  /** The chosen conversation. A ticket and a conversation exclude each other. */
  talk: { projectId: string; runId: string } | null;
  /** The new ticket form is open, over the choice. */
  composing: boolean;
  /** What is being written to each conversation, and for the new ticket (FR-10). In memory only. */
  talkDrafts: Record<string, TalkDraft>;
  newTicket: NewTicketDraft;
  /** The last read of `chosen`; `null` until it lands. A failed refresh keeps it. */
  detail: CohorteTicketDetail | null;
  /** The last read of `chosen` failed. */
  failed: boolean;
  /** *Back to tickets*: a narrow screen shows the list again, the choice is kept. */
  atList: boolean;
  /** The ticket was just chosen: its ask is still to be scrolled into view (FR-11). */
  reveal: boolean;
  /** The choice came from a button that is gone: the panel takes the focus when it is revealed. */
  focusPanel: boolean;
  terminals: Partial<Record<ShellId, CohorteTerminalState>>;
  /** The decision whose terminal is opening, for `chosen`. */
  deciding: CohorteDecision | null;
  /** Why the last decision of `chosen` opened nothing. */
  decideError: string | null;
  /** The decision taken with a button on `chosen` (FR-11). In memory only. */
  hand: DecisionHand | null;
  /** The words of a reframe or a defer, kept until taken or the ticket is left (FR-12). */
  decisionWords: Partial<Record<WordsDecision, string>>;
  /** The button that takes the focus back once the bar shows it again. */
  returnFocus: CohorteDecision | null;
  /** The terminal that takes the focus once mounted (FR-6). */
  focusShell: ShellId | null;
  /** A terminal was closed: the focus returns to the decisions, else to the ticket. */
  refocus: boolean;
  /** The selected tab of `chosen`; `null` until it is read. */
  tab: TabChoice | null;
  /** The field of the answer takes the focus once it is on screen. */
  focusField: boolean;
  /** The ticket, by `ticketKey`, whose blank words were clicked and are not edited yet. */
  wordsAsked: string | null;
}

export const useCohorteStore = create<CohorteState>(() => ({
  acting: {},
  failures: {},
  answers: {},
  requests: {},
  gone: {},
  confirming: false,
  repairAsked: null,
  snapshot: null,
  error: null,
  syncAsking: false,
  syncError: null,
  chosen: null,
  talk: null,
  composing: false,
  talkDrafts: {},
  newTicket: { projectId: null, need: '', status: 'editing' },
  detail: null,
  failed: false,
  atList: false,
  reveal: false,
  focusPanel: false,
  terminals: {},
  deciding: null,
  decideError: null,
  hand: null,
  decisionWords: {},
  returnFocus: null,
  focusShell: null,
  refocus: false,
  tab: null,
  focusField: false,
  wordsAsked: null,
}));

let started = false;

/**
 * Idempotent — called once from App's mount effect, so the app bar's count is right without
 * opening the screen. Listens BEFORE reading, and an event that lands during the read wins.
 */
export function initCohorteFeed(): void {
  if (started) return;
  started = true;
  void (async () => {
    await onCohorteEvent((e) => {
      if (e.type === 'cohorte.snapshot') useCohorteStore.setState({ snapshot: e.snapshot, error: null });
    }).catch(() => {});
    try {
      const r = await cohorteTickets();
      if (useCohorteStore.getState().snapshot !== null) return;
      useCohorteStore.setState(r.ok ? { snapshot: r.data } : { error: r.error.message });
    } catch (e) {
      if (useCohorteStore.getState().snapshot === null) useCohorteStore.setState({ error: String(e) });
    }
  })();
}

/** The screen opened, or *Look again*. Results come as snapshots, so there is nothing to await. */
export function lookAgain(): void {
  void cohorteCheck().catch(() => {});
}

/**
 * *Sync* and *Try again*: one project, or all of them with `null`. Nothing is sent while a request
 * is unanswered. What runs, and how it goes, comes as snapshots.
 */
export async function syncTickets(projectId: string | null): Promise<void> {
  if (useCohorteStore.getState().syncAsking) return;
  useCohorteStore.setState({ syncAsking: true, syncError: null });
  let message: string | null = null;
  try {
    const r = await cohorteSync(projectId === null ? {} : { projectId });
    if (!r.ok) message = r.error.message;
  } catch (e) {
    message = String(e);
  }
  useCohorteStore.setState({ syncAsking: false, syncError: message === null ? null : { projectId, message } });
}

// ---------- the chosen ticket (FR-3, FR-10) ----------

/** How many views of the chosen ticket are on screen. No read while it is zero. */
let watchers = 0;
let reading = false;
/** The project's revision when the last read of the choice started; `null`: none yet. */
let readAt: number | null = null;
/** The read in flight started before a terminal opened, ended or closed: its answer is dropped. */
let stale = false;

const sameTicket = (a: CohorteTicketRequest | null, b: CohorteTicketRequest) => a?.projectId === b.projectId && a.id === b.id;

/** Waiting for the next read that starts from now on. */
let afterRead: (() => void)[] = [];

const release = (waiting: (() => void)[]) => waiting.forEach((done) => done());

/** Nothing more will be read for now: whoever waits for it stops waiting. */
function giveUp(): void {
  const waiting = afterRead;
  afterRead = [];
  release(waiting);
}

/** The chosen ticket, when it is on screen and listed. */
function readable(): { ticket: CohorteTicketRequest; revision: number } | null {
  const { chosen, snapshot } = useCohorteStore.getState();
  if (watchers === 0 || chosen === null) return null;
  const project = snapshot?.projects.find((p) => p.projectId === chosen.projectId);
  if (!project || !snapshot?.tickets.some((t) => sameTicket(chosen, { projectId: t.projectId, id: t.id }))) return null;
  return { ticket: chosen, revision: project.revision };
}

/** Reads the chosen ticket if it is on screen, listed, and its project moved since the last read. */
function sync(): void {
  if (reading) return;
  const target = readable();
  if (target === null) return giveUp();
  if (target.revision === readAt) return;
  readAt = target.revision;
  reading = true;
  stale = false;
  const waiting = afterRead;
  afterRead = [];
  void read(target.ticket, waiting);
}

async function read(ticket: CohorteTicketRequest, waiting: (() => void)[]): Promise<void> {
  let detail: CohorteTicketDetail | null = null;
  const startedAt = Date.now();
  try {
    const r = await cohorteTicket(ticket);
    if (r.ok) detail = r.data;
  } catch {
    // Reported like any failed read.
  }
  reading = false;
  if (!stale && detail !== null) {
    settleAnswer(ticketKey(ticket), detail, startedAt);
    settleQuestion(ticketKey(ticket), detail, startedAt);
  }
  if (!stale && sameTicket(useCohorteStore.getState().chosen, ticket)) {
    // First: it decides whether the tabs wait for it (FR-4).
    if (detail !== null && watchers > 0) changesTicketRead(detail);
    useCohorteStore.setState((s) => (detail === null ? { failed: true } : { detail, failed: false, tab: tabAfter(s, s.tab, detail) }));
    if (detail !== null && !detail.actions.includes('stop')) useCohorteStore.setState({ confirming: false });
    forgetMootFailure();
  }
  // A dropped answer serves nobody: whoever waited for it waits for the next read.
  if (stale) afterRead.push(...waiting);
  else release(waiting);
  sync();
}

/** *Question* stays while a notice or a send in flight has something to show there. */
export const holdsQuestion = (s: Pick<CohorteState, 'gone' | 'requests'>, key: string): boolean =>
  !!s.gone[key] || s.requests[key]?.status === 'busy';

/** The choice a read of the ticket leaves; none while the tabs wait for the detailed read. */
function tabAfter(s: CohorteState, prev: TabChoice | null, detail: CohorteTicketDetail): TabChoice | null {
  const changes = useCohorteChangesStore.getState();
  if (changes.held) return null;
  const next = nextTabChoice(prev, detail, hasChangesTab(changes), changes.more, holdsQuestion(s, ticketKey(detail)));
  const newAsk = prev !== null && !next.picked && next.askId !== null && next.askId !== prev.askId;
  return newAsk && changes.reading ? { ...next, awaitsRead: true } : next;
}

/** The tabs may have changed without a read. */
function retab(): void {
  useCohorteStore.setState((s) => (s.detail && s.tab ? { tab: tabAfter(s, s.tab, s.detail) } : {}));
}

/** Resolves once the ticket has been read again, or at once if it will not be now. */
function readAgain(ticket: CohorteTicketRequest): Promise<void> {
  if (!sameTicket(useCohorteStore.getState().chosen, ticket)) return Promise.resolve();
  readAt = null;
  if (readable() === null) return Promise.resolve();
  return new Promise((done) => {
    afterRead.push(done);
    sync();
  });
}

// ---------- acting on it ----------

/**
 * A late *Keep going* the ticket's last read leaves nothing to say about (FR-10) is forgotten, so
 * that it cannot come back on a later pause.
 */
function forgetMootFailure(): void {
  const { detail, failed, failures } = useCohorteStore.getState();
  if (detail === null || failed) return;
  const key = ticketKey(detail);
  const failure = failures[key];
  if (failure && lateResume(failure, detail) === 'gone') useCohorteStore.setState({ failures: without(failures, key) });
}

/**
 * One click, one action (FR-6, SEC-5). Only the button changes until Cohorte has answered and the
 * ticket was read again; a second click meanwhile sends nothing.
 */
export async function actOnTicket(ticket: CohorteTicketRequest, action: CohorteAction): Promise<void> {
  const { projectId, id } = ticket;
  const key = ticketKey(ticket);
  const { acting, answers, requests } = useCohorteStore.getState();
  // An action and an answer never run at once on one ticket.
  if (acting[key] || answers[key]?.status === 'busy' || requests[key]?.status === 'busy') return;
  if (!clearForAnother(key)) return;
  await runOnTicket(ticket, action, () => cohorteAct({ projectId, id, action }));
}

/** Holds the ticket while `send` runs, reads it again, then keeps what Cohorte refused. */
async function runOnTicket(ticket: CohorteTicketRequest, action: CohorteRunning, send: () => ReturnType<typeof cohorteAct>): Promise<void> {
  const key = ticketKey(ticket);
  useCohorteStore.setState((s) => ({
    acting: { ...s.acting, [key]: action },
    failures: without(s.failures, key),
    confirming: false,
    repairAsked: null,
  }));
  let failure: CohorteFailure | null = null;
  try {
    const r = await send();
    if (!r.ok) failure = { action, code: r.error.code, message: r.error.message };
  } catch {
    failure = { action, code: 'INTERNAL', message: NOT_CONFIRMED };
  }
  await readAgain(ticket);
  useCohorteStore.setState((s) => ({
    acting: without(s.acting, key),
    failures: failure ? { ...s.failures, [key]: failure } : s.failures,
  }));
  forgetMootFailure();
}

// ---------- repairing its red checks (decide-tab spec FR-13, FR-16) ----------

export const askRepair = (pr: number): void => useCohorteStore.setState({ repairAsked: pr, confirming: false });

export const cancelRepair = (): void => useCohorteStore.setState({ repairAsked: null });

/** The second click. A click while the ticket is held sends nothing. */
export async function repairTicket(ticket: CohorteTicketRequest, pr: number): Promise<void> {
  const { projectId, id } = ticket;
  const key = ticketKey(ticket);
  const { acting, answers, requests } = useCohorteStore.getState();
  if (acting[key] || answers[key]?.status === 'busy' || requests[key]?.status === 'busy') return;
  if (!clearForAnother(key)) return;
  await runOnTicket(ticket, 'repair', () => cohorteRepair({ projectId, id, pr }));
}

// ---------- answering it (FR-7, FR-8) ----------

function putDraft(key: string, draft: CohorteDraft | null): void {
  useCohorteStore.setState((s) => ({ answers: draft ? { ...s.answers, [key]: draft } : without(s.answers, key) }));
}

/** What a read of the ticket, started at `startedAt`, does to the answer sent on it. */
function settleAnswer(key: string, detail: CohorteTicketDetail, startedAt: number): void {
  const draft = useCohorteStore.getState().answers[key];
  if (!draft) return;
  const settled = settledDraft(draft, detail.ask, startedAt);
  if (settled !== draft) putDraft(key, settled);
}

/** What the field holds. Ignored while it is read-only. A failure stays until the next send. */
export function writeAnswer(ticket: CohorteTicketRequest, words: string): void {
  const key = ticketKey(ticket);
  const draft = useCohorteStore.getState().answers[key];
  if (draft && draft.status !== 'editing') return;
  if (useCohorteStore.getState().wordsAsked === key) useCohorteStore.setState({ wordsAsked: null });
  putDraft(key, { ...draft, words, status: 'editing', failedOn: undefined });
}

/**
 * One click or chord, one send (SEC-1), of the words as they are. Nothing on screen moves before
 * Cohorte reports it: the ticket is read again whatever the answer.
 */
export async function answerTicket(shown: CohorteTicketDetail, answer: CohorteAnswer): Promise<void> {
  const { projectId, id, ask } = shown;
  const key = ticketKey(shown);
  const { acting, answers, requests } = useCohorteStore.getState();
  const draft = answers[key];
  if (!ask?.answers.includes(answer) || acting[key] || requests[key]?.status === 'busy') return;
  if (draft?.status !== 'editing' || !canSend(draft.words) || !clearForAnother(key)) return;
  const { words } = draft;
  putDraft(key, { words, status: 'busy', answer });
  let failure: CohorteAnswerFailure | null = null;
  try {
    const since = ask.since === undefined ? {} : { askedAt: ask.since };
    const r = await cohorteAnswer({ projectId, id, answer, words, ...since });
    if (!r.ok) failure = { code: r.error.code, message: r.error.message };
  } catch {
    failure = { code: 'INTERNAL', message: NOT_CONFIRMED };
  }
  const sent = { ask: askId(ask), at: Date.now() };
  const ticket = { projectId, id };
  await readAgain(ticket);
  if (failure) return putDraft(key, { words, status: 'editing', failure, failedOn: sent.ask });
  putDraft(key, { words, status: 'sent', sent });
  const { detail, failed } = useCohorteStore.getState();
  // The read that just landed, unless the ticket was left or the read failed.
  if (detail && !failed && ticketKey(detail) === key) settleAnswer(key, detail, sent.at);
  setTimeout(
    () => {
      if (useCohorteStore.getState().answers[key]?.sent === sent) void readAgain(ticket);
    },
    Math.max(0, sent.at + SETTLE_MS + TIMER_MARGIN_MS - Date.now()),
  );
}

// ---------- answering a stage's request (FR-13 to FR-15) ----------

function putRequest(key: string, draft: RequestDraft | null): void {
  useCohorteStore.setState((s) => ({ requests: draft ? { ...s.requests, [key]: draft } : without(s.requests, key) }));
}

const addNotice = (key: string, notice: GoneNotice): void =>
  useCohorteStore.setState((s) => ({ gone: { ...s.gone, [key]: mergeNotice(s.gone[key], notice) } }));

function settleQuestion(key: string, detail: CohorteTicketDetail, startedAt: number): void {
  const draft = useCohorteStore.getState().requests[key];
  if (!draft) return;
  const settled = settleRequest(draft, detail.ask, startedAt);
  if (settled.draft !== draft) putRequest(key, settled.draft);
  if (settled.notice) addNotice(key, settled.notice);
}

/** Changes the draft of the request on screen. Ignored while it is read-only. */
function draftRequest(shown: CohorteTicketDetail, change: (draft: RequestDraft) => RequestDraft): void {
  const request = shown.ask?.request;
  if (!request?.answerable) return;
  const key = ticketKey(shown);
  const held = useCohorteStore.getState().requests[key];
  if (held?.status === 'busy') return;
  const draft = held?.request.id === request.id ? held : newDraft(request);
  if (draft.status === 'editing') putRequest(key, change(draft));
}

export const chooseOption = (shown: CohorteTicketDetail, question: number, option: number): void =>
  draftRequest(shown, (d) => chosenIn(d, question, option));

export const writeQuestionWords = (shown: CohorteTicketDetail, question: number, words: string): void =>
  draftRequest(shown, (d) => writeWords(d, question, words));

export function dismissNotice(shown: CohorteTicketDetail): void {
  useCohorteStore.setState((s) => ({ gone: without(s.gone, ticketKey(shown)) }));
  retab();
}

/** One click or chord, one send (SEC-1). Like an answer: nothing moves before Cohorte reports it. */
export async function answerQuestion(shown: CohorteTicketDetail): Promise<void> {
  const { projectId, id, ask } = shown;
  const request = ask?.request;
  const key = ticketKey(shown);
  const { acting, answers, requests } = useCohorteStore.getState();
  const draft = requests[key];
  if (!request?.answerable || acting[key] || answers[key]?.status === 'busy') return;
  if (draft?.status !== 'editing' || draft.request.id !== request.id) return;
  const chosen = payload(draft);
  if (!chosen || !clearForAnother(key)) return;
  putRequest(key, { ...draft, status: 'busy', failure: undefined });
  let failure: CohorteAnswerFailure | null = null;
  try {
    const r = await cohorteAnswerQuestion({ projectId, id, request: request.id, answers: chosen });
    if (!r.ok) failure = { code: r.error.code, message: r.error.message };
  } catch {
    failure = { code: 'INTERNAL', message: NOT_CONFIRMED };
  }
  const ticket = { projectId, id };
  // Refused as gone (FR-6): the notice is what Cohorte reports.
  if (failure?.message === GONE_MESSAGE) {
    addNotice(key, noticeOf(draft, GONE_MESSAGE));
    putRequest(key, null);
    await readAgain(ticket);
    return retab();
  }
  const sentAt = Date.now();
  await readAgain(ticket);
  // `draft` is from before the send and may still hold the last refusal.
  putRequest(key, failure ? { ...draft, status: 'editing', failure } : { ...draft, status: 'sent', sentAt, failure: undefined });
  const { detail, failed } = useCohorteStore.getState();
  if (detail && !failed && ticketKey(detail) === key) settleQuestion(key, detail, sentAt);
  retab();
  if (failure) return;
  setTimeout(
    () => {
      if (useCohorteStore.getState().requests[key]?.sentAt === sentAt) void readAgain(ticket);
    },
    Math.max(0, sentAt + SETTLE_MS + TIMER_MARGIN_MS - Date.now()),
  );
}

export const askStop = (): void => useCohorteStore.setState({ confirming: true, repairAsked: null });

export const cancelStop = (): void => useCohorteStore.setState({ confirming: false });

useCohorteStore.subscribe((s, prev) => {
  if (s.snapshot !== prev.snapshot) sync();
});

// A tab came or went: a selected one that is gone gives way (tabs spec, rule 5). The end of the wait
// for the detailed read (decide-tab spec FR-4) is when the first choice is made.
useCohorteChangesStore.subscribe((s, prev) => {
  const { repairAsked } = useCohorteStore.getState();
  if (repairAsked !== null && (s.more?.red?.repair !== 'start' || s.more.red.pr !== repairAsked)) cancelRepair();
  const { detail, tab } = useCohorteStore.getState();
  if (s.held) {
    // A wait that starts on a page already read: the release chooses afresh (FR-3, FR-4).
    if (prev.held !== true && tab && !tab.picked) useCohorteStore.setState({ tab: null });
    return;
  }
  // The read a new ask was chosen under has said where that ask is, or has ended.
  if (detail && tab?.awaitsRead && (hasDecideTab(s.more) || !s.reading)) {
    useCohorteStore.setState({ tab: { tab: askTab(detail.ask, s.more) ?? tab.tab, picked: false, askId: tab.askId } });
  }
  const released = prev.held === true && s.held === false;
  const same =
    hasChangesTab(s) === hasChangesTab(prev) && hasDecideTab(s.more) === hasDecideTab(prev.more) && hasActivityTab(s.more) === hasActivityTab(prev.more);
  if (!released && same) return;
  useCohorteStore.setState((c) =>
    c.detail && (c.tab || released)
      ? { tab: nextTabChoice(c.tab, c.detail, hasChangesTab(s), s.more, holdsQuestion(c, ticketKey(c.detail))) }
      : {},
  );
});

/** Leaves what was chosen, ticket or conversation, and the form, for what `next` chooses. */
function replaceChoice(next: Partial<CohorteState>): void {
  const { chosen, failures, gone } = useCohorteStore.getState();
  hideDecision();
  disposeEnded();
  changesLeft();
  readAt = null;
  useCohorteStore.setState({
    chosen: null,
    talk: null,
    composing: false,
    detail: null,
    failed: false,
    atList: false,
    reveal: false,
    focusPanel: false,
    confirming: false,
    repairAsked: null,
    // A failure leaves with the ticket it was shown on (FR-9).
    failures: chosen ? without(failures, ticketKey(chosen)) : failures,
    // So does the notice of a gone question (FR-15); the drafts stay.
    gone: chosen ? without(gone, ticketKey(chosen)) : gone,
    deciding: null,
    decideError: null,
    hand: null,
    decisionWords: {},
    returnFocus: null,
    focusShell: null,
    refocus: false,
    tab: null,
    focusField: false,
    wordsAsked: null,
    ...next,
  });
  giveUp();
}

export function chooseTicket({ projectId, id }: CohorteTicketRequest, { focusPanel = false } = {}): void {
  if (sameTicket(useCohorteStore.getState().chosen, { projectId, id })) {
    const { detail } = useCohorteStore.getState();
    useCohorteStore.setState({ composing: false, atList: false, reveal: true, focusPanel, tab: detail && tabAfter(useCohorteStore.getState(), null, detail) });
    return;
  }
  replaceChoice({ chosen: { projectId, id }, reveal: true, focusPanel });
  sync();
}

export function chooseTalk({ projectId, runId }: { projectId: string; runId: string }): void {
  const { talk } = useCohorteStore.getState();
  if (talk?.projectId === projectId && talk.runId === runId) {
    useCohorteStore.setState({ composing: false, atList: false });
    return;
  }
  replaceChoice({ talk: { projectId, runId } });
}

/** The ticket takes the place of the choice under the open form, which stays open. */
export function chooseUnderForm({ projectId, id }: CohorteTicketRequest): void {
  replaceChoice({ chosen: { projectId, id }, composing: true, atList: useCohorteStore.getState().atList });
}

/** Opens the form OVER the current choice: `chosen`, `talk`, `detail`, `failures` and `terminals` stay. */
export function openNewTicket(): void {
  hideDecision();
  useCohorteStore.setState({ composing: true, atList: false, confirming: false });
}

/** Closes it. The draft is not touched. No-op while the form is not open. */
export function closeNewTicket(): void {
  if (!useCohorteStore.getState().composing) return;
  // Nothing but the list takes the focus.
  useCohorteStore.setState({ composing: false, atList: true, reveal: false, focusPanel: false, refocus: false, focusShell: null });
}

/** An epic was chosen: no ticket, conversation or form stays, and a ticket's failure leaves too. */
export function leaveChoice(): void {
  const { chosen, talk, composing } = useCohorteStore.getState();
  if (chosen !== null || talk !== null || composing) replaceChoice({});
}

// ---------- the ticket's terminal (FR-6 to FR-10) ----------

/** FR-10: the ticket is read again even if its project's revision did not move. */
function rereadForTerminal(): void {
  readAt = null;
  stale = true;
  sync();
}

const patchTerminal = (shellId: ShellId, patch: CohorteTerminalState) =>
  useCohorteStore.setState((s) => ({ terminals: { ...s.terminals, [shellId]: { ...s.terminals[shellId], ...patch } } }));

function forgetTerminal(shellId: ShellId): void {
  useCohorteStore.setState((s) => {
    const terminals = { ...s.terminals };
    delete terminals[shellId];
    return { terminals };
  });
}

/** FR-9: an ended terminal is kept until another ticket is chosen. */
function disposeEnded(): void {
  const { detail, terminals } = useCohorteStore.getState();
  const shellId = detail?.terminal?.shellId;
  if (shellId === undefined || !terminals[shellId]?.ended) return;
  forgetTerminal(shellId);
  void shellDispose(shellId).catch(() => {});
}

/** The `cohorte_decide` calls not yet answered. Kept apart from `deciding`, which is dropped when
    another ticket is chosen. */
const pending = new Set<CohorteTicketRequest>();

/** Whether this shell's past output was already written once, asked as its terminal mounts. A ticket
    read can bring a new terminal before its decide resolves: that is a first opening, whose queries
    must be answered. Any other shell with no entry (a reload) gets no answer (FR-5). */
export function attachedBefore(owner: ShellOwner, shellId: ShellId): boolean {
  const entry = useCohorteStore.getState().terminals[shellId];
  if (entry) return entry.attached ?? false;
  if (owner.kind !== 'cohorte') return true;
  const ticket = { projectId: owner.projectId, id: owner.ticketId };
  if (![...pending].some((p) => sameTicket(p, ticket))) return true;
  patchTerminal(shellId, { typed: false });
  return false;
}

/** Opens the ticket's terminal on `decision`. It decides nothing: the user types it there. */
export async function decide(decision: CohorteDecision): Promise<void> {
  const { chosen, deciding, hand } = useCohorteStore.getState();
  if (chosen === null || deciding !== null) return;
  // An old refusal says nothing about the terminal being opened.
  useCohorteStore.setState({ deciding: decision, decideError: null, ...(hand?.phase === 'failed' ? { hand: null } : {}) });
  let error: string;
  const opening = { ...chosen };
  pending.add(opening);
  try {
    const r = await cohorteDecide({ ...chosen, decision });
    if (r.ok) {
      const { shellId } = r.data;
      // A live terminal returned again keeps what was typed in it.
      if (!useCohorteStore.getState().terminals[shellId]) patchTerminal(shellId, { typed: false });
      const s = useCohorteStore.getState();
      if (!sameTicket(s.chosen, chosen)) return;
      useCohorteStore.setState({
        deciding: null,
        focusShell: shellId,
        detail: s.detail && { ...s.detail, terminal: r.data },
      });
      rereadForTerminal();
      return;
    }
    error = r.error.message;
  } catch (e) {
    error = String(e);
  } finally {
    pending.delete(opening);
  }
  if (!sameTicket(useCohorteStore.getState().chosen, chosen)) return;
  useCohorteStore.setState({ deciding: null, decideError: error });
  rereadForTerminal();
}

// ---------- deciding with a button (FR-3 to FR-15) ----------

let runs = 0;

const putHand = (hand: DecisionHand | null): void => useCohorteStore.setState({ hand });

/** The hand still awaits this run; else the ticket was left and its result is dropped. */
function awaits(run: number): boolean {
  const { hand } = useCohorteStore.getState();
  return hand !== null && 'run' in hand && hand.run === run;
}

function ticketBusy(key: string): boolean {
  const { acting, answers, requests, deciding } = useCohorteStore.getState();
  return !!acting[key] || answers[key]?.status === 'busy' || requests[key]?.status === 'busy' || deciding !== null;
}

/** Cohorte is closed unanswered; a token no longer known is fine. */
const closeConfirmation = (token: string): Promise<unknown> => cohorteEndDecision({ token, confirm: false }).catch(() => {});

/** Before anything else is asked of the ticket (FR-7). False: a decision is in flight, ask nothing. */
function clearForAnother(key: string): boolean {
  const { hand, chosen } = useCohorteStore.getState();
  if (chosen === null || ticketKey(chosen) !== key) return true;
  if (inFlight(hand)) return false;
  if (hand?.phase === 'confirm') void cancelDecision();
  if (hand?.phase === 'failed') putHand(null);
  return true;
}

/** The bar goes out of sight (FR-11): an open confirmation is cancelled, one on its way too. A
    decision the click confirms goes on, so its hand stays to report it. */
function hideDecision(): void {
  const { hand } = useCohorteStore.getState();
  if (hand?.phase === 'starting' && needsConfirmation(hand.decision)) return putHand(null);
  if (hand?.phase !== 'confirm') return;
  const { chosen } = useCohorteStore.getState();
  putHand(null);
  void closeConfirmation(hand.token).then(() => chosen && readAgain(chosen));
}

/** *Reframe…* and *Defer…*: the field, and nothing run. */
export function openDecisionWords(decision: WordsDecision): void {
  const { chosen, hand } = useCohorteStore.getState();
  if (chosen === null || inFlight(hand) || ticketBusy(ticketKey(chosen))) return;
  useCohorteStore.setState({ hand: { phase: 'words', decision }, decideError: null, confirming: false, repairAsked: null });
}

/** Ignored while the words are on their way. */
export function writeDecisionWords(decision: WordsDecision, words: string): void {
  if (inFlight(useCohorteStore.getState().hand)) return;
  useCohorteStore.setState((s) => ({ decisionWords: { ...s.decisionWords, [decision]: words } }));
}

/**
 * What became of a run. The state shown is Cohorte's: the ticket is read again after every result but
 * a confirmation (FR-15), and nothing is retried.
 */
async function settleStep(
  run: number,
  ticket: CohorteTicketRequest,
  decision: CohorteClickDecision,
  step: CohorteDecisionStep | null,
  failure: CohorteAnswerFailure | null,
): Promise<void> {
  const next = step ? handAfter(decision, step, performance.now()) : null;
  if (next?.phase === 'confirm') {
    if (awaits(run)) return putHand(next);
    await closeConfirmation(next.token);
    return readAgain(ticket);
  }
  if (next?.phase === 'unexpected') {
    if (awaits(run)) putHand(next);
    return readAgain(ticket);
  }
  await readAgain(ticket);
  if (!awaits(run)) return;
  if (failure) {
    useCohorteStore.setState(
      takesWords(decision)
        ? { hand: { phase: 'words', decision, failure } }
        : { hand: { phase: 'failed', decision, failure }, returnFocus: decision },
    );
    return;
  }
  useCohorteStore.setState((s) => ({ hand: null, decisionWords: takesWords(decision) ? without(s.decisionWords, decision) : s.decisionWords }));
}

type DecisionResult = { ok: true; data: CohorteDecisionStep | null } | { ok: false; error: CohorteAnswerFailure };

async function awaitStep(run: number, ticket: CohorteTicketRequest, decision: CohorteClickDecision, call: Promise<DecisionResult>) {
  let result: DecisionResult;
  try {
    result = await call;
  } catch {
    result = { ok: false, error: { code: 'INTERNAL', message: NOT_CONFIRMED } };
  }
  const failure = result.ok ? null : { code: result.error.code, message: result.error.message };
  await settleStep(run, ticket, decision, result.ok ? result.data : null, failure);
}

/** One click on a button of the bar, one run. For a decision of `COHORTE_CONFIRMED` nothing is decided yet. */
export async function startDecision(shown: CohorteTicketDetail, decision: CohorteClickDecision): Promise<void> {
  const { chosen, hand, decisionWords, failures } = useCohorteStore.getState();
  const key = ticketKey(shown);
  if (!sameTicket(chosen, shown) || inFlight(hand) || ticketBusy(key) || !decisionOffered(shown, decision)) return;
  const words = takesWords(decision) ? (decisionWords[decision] ?? '') : '';
  if (takesWords(decision) && !mayStartWords(decision, words)) return;
  if (hand?.phase === 'confirm') void closeConfirmation(hand.token);
  const run = ++runs;
  useCohorteStore.setState({
    hand: { phase: 'starting', decision, run },
    decideError: null,
    failures: without(failures, key),
    confirming: false,
    repairAsked: null,
  });
  const ticket = { projectId: shown.projectId, id: shown.id };
  await awaitStep(run, ticket, decision, cohorteStartDecision(startRequest(shown, decision, words)));
}

/** The click on the verb of an open confirmation, ignored for the first 0.8 s. */
export async function confirmDecision(now = performance.now()): Promise<void> {
  const { hand, chosen } = useCohorteStore.getState();
  if (chosen === null || hand?.phase !== 'confirm' || !mayConfirm(hand, now)) return;
  const { decision, token, asks } = hand;
  const run = ++runs;
  putHand({ phase: 'sending', decision, asks, run });
  await awaitStep(run, chosen, decision, cohorteEndDecision({ token, confirm: true }));
}

/** *Cancel*, *Dismiss* and Escape. Nothing that is in flight can be cancelled. */
export async function cancelDecision(): Promise<void> {
  const { hand, chosen } = useCohorteStore.getState();
  if (hand === null || inFlight(hand)) return;
  useCohorteStore.setState({ hand: null, returnFocus: hand.decision });
  if (hand.phase !== 'confirm') return;
  await closeConfirmation(hand.token);
  if (chosen) await readAgain(chosen);
}

/** *Open the terminal* of an unexpected step: the only way these decisions reach a terminal (FR-14). */
export async function openTerminalFor(): Promise<void> {
  const { hand } = useCohorteStore.getState();
  if (hand?.phase !== 'unexpected') return;
  await decide(hand.decision);
  const s = useCohorteStore.getState();
  if (s.hand === hand && s.decideError === null) putHand(null);
}

export const consumeReturnFocus = (): void => useCohorteStore.setState({ returnFocus: null });

export function markTyped(shellId: ShellId): void {
  if (useCohorteStore.getState().terminals[shellId]?.typed !== true) patchTerminal(shellId, { typed: true });
}

export const markAttached = (shellId: ShellId): void => patchTerminal(shellId, { attached: true });

/** The command ended (or its shell is gone): the output stays, the ticket is read again. */
export function markEnded(shellId: ShellId): void {
  if (useCohorteStore.getState().terminals[shellId]?.ended) return;
  patchTerminal(shellId, { ended: true });
  rereadForTerminal();
}

export const consumeFocus = (): void => useCohorteStore.setState({ focusShell: null });
export const keepFocus = (shellId: ShellId): void => useCohorteStore.setState({ focusShell: shellId });
export const consumeRefocus = (): void => useCohorteStore.setState({ refocus: false });

export async function closeTerminal(shellId: ShellId): Promise<void> {
  await shellDispose(shellId).catch(() => {});
  forgetTerminal(shellId);
  const { detail } = useCohorteStore.getState();
  if (detail?.terminal?.shellId !== shellId) return;
  useCohorteStore.setState({ detail: { ...detail, terminal: undefined }, refocus: true });
  rereadForTerminal();
}

/** Held by the view of the chosen ticket while it is on screen. Returns the release. */
export function watchTicket(): () => void {
  watchers += 1;
  sync();
  const { detail } = useCohorteStore.getState();
  if (detail) changesShown(detail);
  return () => {
    watchers -= 1;
    if (watchers === 0) {
      giveUp();
      changesHidden();
      hideDecision();
    }
  };
}

export function retryTicket(): void {
  readAt = null;
  useCohorteStore.setState({ failed: false });
  sync();
}

// ---------- its tabs (FR-6, FR-11) ----------

/** The tab the user chose, kept while the ticket has it. */
export function pickTab(tab: CohorteTab): void {
  useCohorteStore.setState((s) => ({ tab: { askId: s.tab?.askId ?? null, tab, picked: true } }));
}

/** A click on an answer whose words are not in view: the ask's tab, the field, and nothing sent.
    `null`: the tabs still wait (FR-4), and the field takes the focus once the ask's tab shows. */
export function goToField(ticket: CohorteTicketRequest, tab: CohorteTab | null, blank: boolean): void {
  if (tab !== null) pickTab(tab);
  useCohorteStore.setState({ focusField: true, wordsAsked: blank ? ticketKey(ticket) : null });
}

export const consumeFocusField = (): void => useCohorteStore.setState({ focusField: false });

export const backToTickets = (): void => {
  hideDecision();
  useCohorteStore.setState({ atList: true, confirming: false, repairAsked: null });
};

export const consumeReveal = (): void => useCohorteStore.setState({ reveal: false, focusPanel: false });
