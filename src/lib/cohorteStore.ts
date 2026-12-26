// The Cohorte tickets, as the core last reported them, and the one the user chose. A store of
// its own, apart from the app store: the choice is kept while the app stays open, nothing is
// persisted.

import { create } from 'zustand';
import type { CohorteAction, CohorteAnswer, CohorteSnapshot, CohorteTicketDetail, CohorteTicketRequest } from '../../contract/cohorte-tickets';
import { cohorteAct, cohorteAnswer, cohorteCheck, cohorteTicket, cohorteTickets, onCohorteEvent } from './api';
import { askId, canSend, SETTLE_MS, settledDraft, type CohorteAnswerFailure, type CohorteDraft } from './cohorte-answers';
import { lateResume } from './cohorte-late-resume';

/** Why the last action on a ticket did not go through, as the core said it. */
export interface CohorteFailure {
  action: CohorteAction;
  code: string;
  message: string;
}

const NOT_CONFIRMED = 'Cohorte did not confirm. The ticket shows what it reports.';

/** A timer can fire a little early: the read it starts must still be `SETTLE_MS` after the send. */
const TIMER_MARGIN_MS = 50;

export const ticketKey = ({ projectId, id }: CohorteTicketRequest): string => `${projectId}\u0000${id}`;

const without = <T>(record: Record<string, T>, key: string): Record<string, T> => {
  const rest = { ...record };
  delete rest[key];
  return rest;
};

interface CohorteState {
  /** The actions in flight, by `ticketKey`. */
  acting: Record<string, CohorteAction>;
  /** The last failure of each ticket, by `ticketKey`. */
  failures: Record<string, CohorteFailure>;
  /** The words typed for each ticket and what became of them, by `ticketKey`. In memory only. */
  answers: Record<string, CohorteDraft>;
  /** *Stop now* was clicked once on the chosen ticket (FR-7). */
  confirming: boolean;
  /** `null` until the first read or event lands. */
  snapshot: CohorteSnapshot | null;
  /** Why the first read failed; cleared by the next event. */
  error: string | null;
  chosen: CohorteTicketRequest | null;
  /** The last read of `chosen`; `null` until it lands. A failed refresh keeps it. */
  detail: CohorteTicketDetail | null;
  /** The last read of `chosen` failed. */
  failed: boolean;
  /** *Back to tickets*: a narrow screen shows the list again, the choice is kept. */
  atList: boolean;
  /** The ticket was just chosen: its ask is still to be scrolled into view (FR-11). */
  reveal: boolean;
}

export const useCohorteStore = create<CohorteState>(() => ({
  acting: {},
  failures: {},
  answers: {},
  confirming: false,
  snapshot: null,
  error: null,
  chosen: null,
  detail: null,
  failed: false,
  atList: false,
  reveal: false,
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
    await onCohorteEvent((e) => useCohorteStore.setState({ snapshot: e.snapshot, error: null })).catch(() => {});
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

// ---------- the chosen ticket (FR-3, FR-10) ----------

/** How many views of the chosen ticket are on screen. No read while it is zero. */
let watchers = 0;
let reading = false;
/** The project's revision when the last read of the choice started; `null`: none yet. */
let readAt: number | null = null;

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
  if (detail !== null) settleAnswer(ticketKey(ticket), detail, startedAt);
  if (sameTicket(useCohorteStore.getState().chosen, ticket)) {
    useCohorteStore.setState(detail === null ? { failed: true } : { detail, failed: false });
    if (detail !== null && !detail.actions.includes('stop')) useCohorteStore.setState({ confirming: false });
    forgetMootFailure();
  }
  release(waiting);
  sync();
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
  const { acting, answers } = useCohorteStore.getState();
  // An action and an answer never run at once on one ticket.
  if (acting[key] || answers[key]?.status === 'busy') return;
  useCohorteStore.setState((s) => ({ acting: { ...s.acting, [key]: action }, failures: without(s.failures, key), confirming: false }));
  let failure: CohorteFailure | null = null;
  try {
    const r = await cohorteAct({ projectId, id, action });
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
  putDraft(key, { ...draft, words, status: 'editing', failedOn: undefined });
}

/**
 * One click or chord, one send (SEC-1), of the words as they are. Nothing on screen moves before
 * Cohorte reports it: the ticket is read again whatever the answer.
 */
export async function answerTicket(shown: CohorteTicketDetail, answer: CohorteAnswer): Promise<void> {
  const { projectId, id, ask } = shown;
  const key = ticketKey(shown);
  const { acting, answers } = useCohorteStore.getState();
  const draft = answers[key];
  if (!ask?.answers.includes(answer) || acting[key] || draft?.status !== 'editing' || !canSend(draft.words)) return;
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

export const askStop = (): void => useCohorteStore.setState({ confirming: true });

export const cancelStop = (): void => useCohorteStore.setState({ confirming: false });

useCohorteStore.subscribe((s, prev) => {
  if (s.snapshot !== prev.snapshot) sync();
});

export function chooseTicket({ projectId, id }: CohorteTicketRequest): void {
  const { chosen, failures } = useCohorteStore.getState();
  if (sameTicket(chosen, { projectId, id })) {
    useCohorteStore.setState({ atList: false, reveal: true });
    return;
  }
  readAt = null;
  useCohorteStore.setState({
    chosen: { projectId, id },
    detail: null,
    failed: false,
    atList: false,
    reveal: true,
    confirming: false,
    // A failure leaves with the ticket it was shown on (FR-9).
    failures: chosen ? without(failures, ticketKey(chosen)) : failures,
  });
  giveUp();
  sync();
}

/** Held by the view of the chosen ticket while it is on screen. Returns the release. */
export function watchTicket(): () => void {
  watchers += 1;
  sync();
  return () => {
    watchers -= 1;
    if (watchers === 0) giveUp();
  };
}

export function retryTicket(): void {
  readAt = null;
  useCohorteStore.setState({ failed: false });
  sync();
}

export const backToTickets = (): void => useCohorteStore.setState({ atList: true, confirming: false });

export const consumeReveal = (): void => useCohorteStore.setState({ reveal: false });
