// Writing to the product owner: the drafts, the three sends and what a later snapshot does to them
// (write-a-new-ticket FR-6, FR-10, FR-13). The drafts are held in cohorteStore, in memory only. One
// click or chord, one send (SEC-1); nothing here logs or stores the words (SEC-3).

import type { CohorteLeadQuestion, CohorteProjectState, CohorteSnapshot, CohorteTalk, CohorteTalkState } from '../../contract/cohorte-tickets';
import type { ProjectId } from '../../contract/common';
import { cohorteDropTalk, cohorteReplyTalk, cohorteStartTalk } from './cohorte-api';
import { canSend, SETTLE_MS } from './cohorte-answers';
import { chooseTalk, chooseTicket, chooseUnderForm, openNewTicket, useCohorteStore } from './cohorteStore';
import { useStore } from './store';

export interface CohorteFailureText {
  code: string;
  message: string;
}

export interface TalkPick {
  /** Indexes of the chosen options. */
  chosen: number[];
  /** *Your own words…* is chosen. */
  own: boolean;
}

export interface TalkDraft {
  /** The free field: *Reply freely*, and the only field of `waits`, `failed` and `lost`. */
  words: string;
  /** *Reply freely* was chosen. */
  free: boolean;
  step: number;
  /** Which questions `picks` answers. */
  asked: string;
  picks: TalkPick[];
  /** The typed own words, by question. */
  own: Record<string, string>;
  status: 'editing' | 'busy' | 'sent';
  action?: 'reply' | 'drop';
  sent?: { state: CohorteTalkState; since?: number; at: number };
  failure?: CohorteFailureText;
}

export interface NewTicketDraft {
  /** Chosen in the form; the selected project wins when there is one. */
  projectId: ProjectId | null;
  need: string;
  /** `waiting`: Cohorte took it, the conversation is not reported yet. */
  status: 'editing' | 'busy' | 'waiting';
  runId?: string;
  failure?: CohorteFailureText;
}

export const EMPTY_NEW_TICKET: NewTicketDraft = { projectId: null, need: '', status: 'editing' };

export const STILL_WAITS: CohorteFailureText = {
  code: 'STILL_WAITS',
  message: 'Cohorte took your reply, but the conversation still waits here.',
};
const NOT_SHOWN: CohorteFailureText = {
  code: 'NOT_SHOWN',
  message: 'Cohorte took it, but has not shown the conversation yet. Look in the list before sending again.',
};
const NOT_CONFIRMED: CohorteFailureText = {
  code: 'INTERNAL',
  message: 'Cohorte did not confirm. Look in the list before sending again.',
};

/** A timer can fire a little early: it must still be `SETTLE_MS` after the send. */
const TIMER_MARGIN_MS = 50;

type TalkRef = { projectId: ProjectId; runId: string };

export const talkKey = ({ projectId, runId }: TalkRef): string => `${projectId}\u0000${runId}`;

export const questionKey = ({ question, options }: CohorteLeadQuestion): string =>
  JSON.stringify([question, options.map((o) => o.label)]);

const askedId = (questions: CohorteLeadQuestion[]) => JSON.stringify(questions.map(questionKey));

const findTalk = (snapshot: CohorteSnapshot | null, ref: TalkRef) =>
  snapshot?.talks.find((t) => t.projectId === ref.projectId && t.runId === ref.runId);

const newDraft = (talk: CohorteTalk): TalkDraft => ({
  words: '',
  free: false,
  step: 0,
  asked: askedId(talk.questions),
  picks: [],
  own: {},
  status: 'editing',
});

const draftOf = (talk: CohorteTalk): TalkDraft => useCohorteStore.getState().talkDrafts[talkKey(talk)] ?? newDraft(talk);

function putDraft(key: string, draft: TalkDraft | null): void {
  useCohorteStore.setState((s) => {
    const talkDrafts = { ...s.talkDrafts };
    if (draft) talkDrafts[key] = draft;
    else delete talkDrafts[key];
    return { talkDrafts };
  });
}

/** Ignored while the draft is read-only. */
function edit(talk: CohorteTalk, change: (draft: TalkDraft) => Partial<TalkDraft>): void {
  const draft = draftOf(talk);
  if (draft.status === 'editing') putDraft(talkKey(talk), { ...draft, ...change(draft) });
}

export const writeReply = (talk: CohorteTalk, words: string): void => edit(talk, () => ({ words }));

export const setFree = (talk: CohorteTalk, free: boolean): void => edit(talk, () => ({ free }));

export const goStep = (talk: CohorteTalk, step: number): void => edit(talk, () => ({ step }));

export const writeOwn = (talk: CohorteTalk, question: number, text: string): void =>
  edit(talk, (d) => ({ own: { ...d.own, [questionKey(talk.questions[question])]: text } }));

const EMPTY_PICK: TalkPick = { chosen: [], own: false };

function pickAt(talk: CohorteTalk, question: number, change: (pick: TalkPick, multi: boolean) => TalkPick): void {
  edit(talk, (d) => {
    const picks = talk.questions.map((_, i) => d.picks[i] ?? EMPTY_PICK);
    picks[question] = change(picks[question], talk.questions[question].multiSelect);
    return { picks };
  });
}

/** A radio replaces the choice; a checkbox adds and removes. */
export const togglePick = (talk: CohorteTalk, question: number, option: number): void =>
  pickAt(talk, question, (pick, multi) => {
    if (!multi) return { chosen: [option], own: false };
    const has = pick.chosen.includes(option);
    const chosen = has ? pick.chosen.filter((i) => i !== option) : [...pick.chosen, option].sort((a, b) => a - b);
    return { ...pick, chosen };
  });

export const toggleOwn = (talk: CohorteTalk, question: number): void =>
  pickAt(talk, question, (pick, multi) => (multi ? { ...pick, own: !pick.own } : { chosen: [], own: true }));

const failureOf = (error: { code: string; message: string }): CohorteFailureText => ({ code: error.code, message: error.message });

/** Sends one reply or drop, then waits for a snapshot to move the conversation. */
async function send(
  shown: CohorteTalk,
  action: 'reply' | 'drop',
  invoke: () => Promise<{ ok: true } | { ok: false; error: { code: string; message: string } }>,
): Promise<void> {
  const key = talkKey(shown);
  putDraft(key, { ...draftOf(shown), status: 'busy', action, failure: undefined, sent: undefined });
  let failure: CohorteFailureText | null = null;
  try {
    const r = await invoke();
    if (!r.ok) failure = failureOf(r.error);
  } catch {
    failure = NOT_CONFIRMED;
  }
  const draft = draftOf(shown);
  if (failure) {
    putDraft(key, { ...draft, status: 'editing', failure });
    // Snapshots skip a busy draft: what arrived meanwhile applies now.
    return settle(useCohorteStore.getState().snapshot);
  }
  const sent = { state: shown.state, since: shown.since, at: Date.now() };
  putDraft(key, { ...draft, status: 'sent', sent });
  settle(useCohorteStore.getState().snapshot);
  setTimeout(() => {
    if (useCohorteStore.getState().talkDrafts[key]?.sent === sent) settle(useCohorteStore.getState().snapshot);
  }, SETTLE_MS + TIMER_MARGIN_MS);
}

const REPLIES: CohorteTalkState[] = ['asks', 'waits', 'failed', 'lost'];

/** `words` are sent as they are. */
export async function sendReply(shown: CohorteTalk, words: string): Promise<void> {
  const draft = draftOf(shown);
  if (draft.status !== 'editing' || !REPLIES.includes(shown.state) || !canSend(words)) return;
  const { projectId, runId, since } = shown;
  await send(shown, 'reply', () => cohorteReplyTalk({ projectId, runId, words, ...(since !== undefined && { askedAt: since }) }));
}

export async function dropTalk(shown: CohorteTalk): Promise<void> {
  if (draftOf(shown).status !== 'editing' || shown.state === 'filed') return;
  useCohorteStore.setState({ confirming: false });
  const { projectId, runId } = shown;
  await send(shown, 'drop', () => cohorteDropTalk({ projectId, runId }));
}

// ---------- the new ticket (FR-6) ----------

const putNew = (newTicket: NewTicketDraft) => useCohorteStore.setState({ newTicket });
const currentNew = () => useCohorteStore.getState().newTicket;

export function writeNeed(need: string): void {
  if (currentNew().status === 'editing') putNew({ ...currentNew(), need });
}

export function pickProject(projectId: ProjectId): void {
  if (currentNew().status === 'editing') putNew({ ...currentNew(), projectId, failure: undefined });
}

/** `projectId`: the project the form shows. The need is sent as it is. */
export async function sendNeed(projectId: ProjectId): Promise<void> {
  const { need, status } = currentNew();
  if (status !== 'editing' || !canSend(need)) return;
  putNew({ projectId, need, status: 'busy' });
  const back = (failure: CohorteFailureText) => putNew({ projectId, need, status: 'editing', failure });
  try {
    const r = await cohorteStartTalk({ projectId, need });
    if (!r.ok) return back(failureOf(r.error));
    if (r.data.runId === undefined) return back(NOT_SHOWN);
    const waiting: NewTicketDraft = { projectId, need, status: 'waiting', runId: r.data.runId };
    putNew(waiting);
    settle(useCohorteStore.getState().snapshot);
    setTimeout(() => {
      if (currentNew() === waiting) back(NOT_SHOWN);
    }, SETTLE_MS + TIMER_MARGIN_MS);
  } catch {
    back(NOT_CONFIRMED);
  }
}

// ---------- what a snapshot does ----------

/** The new conversation is reported: its draft goes, and it is chosen unless the user went elsewhere. */
function settleNewTicket(snapshot: CohorteSnapshot): void {
  const { newTicket, composing, atList } = useCohorteStore.getState();
  const { status, runId, projectId } = newTicket;
  if (status !== 'waiting' || runId === undefined || projectId === null) return;
  if (!findTalk(snapshot, { projectId, runId })) return;
  putNew(EMPTY_NEW_TICKET);
  if (composing && !atList) chooseTalk({ projectId, runId });
}

function settleDraft(snapshot: CohorteSnapshot, key: string, draft: TalkDraft): void {
  if (draft.status === 'busy') return;
  const [projectId, runId] = key.split('\u0000');
  const talk = findTalk(snapshot, { projectId, runId });
  if (!talk) {
    // Dropped, here or elsewhere. A project that cannot be read says nothing about it.
    if (snapshot.projects.some((p) => p.projectId === projectId && p.read === 'ready')) putDraft(key, null);
    return;
  }
  const { sent } = draft;
  if (draft.status === 'sent' && sent) {
    if (talk.state !== sent.state || talk.since !== sent.since) return putDraft(key, null);
    if (Date.now() - sent.at < SETTLE_MS) return;
    return putDraft(key, { ...draft, status: 'editing', sent: undefined, failure: draft.action === 'drop' ? NOT_CONFIRMED : STILL_WAITS });
  }
  const asked = askedId(talk.questions);
  if (asked !== draft.asked) putDraft(key, { ...draft, asked, picks: [], step: 0 });
}

/** FR-13: the conversation on screen was filed, so the first of its tickets with a row takes its place. */
function settleFiled(snapshot: CohorteSnapshot): void {
  const { talk: chosen, atList, composing } = useCohorteStore.getState();
  if (!chosen) return;
  const talk = findTalk(snapshot, chosen);
  if (talk?.state !== 'filed' || talk.lane !== undefined) return;
  const id = talk.tickets.find((t) => snapshot.tickets.some((row) => row.projectId === talk.projectId && row.id === t));
  if (id === undefined) return;
  if (composing) return chooseUnderForm({ projectId: talk.projectId, id });
  chooseTicket({ projectId: talk.projectId, id });
  if (atList) useCohorteStore.setState({ atList: true });
}

function settle(snapshot: CohorteSnapshot | null): void {
  if (!snapshot) return;
  settleNewTicket(snapshot);
  for (const [key, draft] of Object.entries(useCohorteStore.getState().talkDrafts)) settleDraft(snapshot, key, draft);
  settleFiled(snapshot);
}

useCohorteStore.subscribe((s, prev) => {
  if (s.snapshot !== prev.snapshot) settle(s.snapshot);
});

// ---------- opening the form (FR-5, FR-14) ----------

/** The projects in view a ticket can be for. A wrong Cohorte folder is not one that uses Cohorte. */
export function newTicketProjects(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): CohorteProjectState[] {
  return (snapshot?.projects ?? []).filter(
    (p) => p.problem?.kind !== 'wrongFolder' && (activeProjectId === null || p.projectId === activeProjectId),
  );
}

/** Some project in view uses Cohorte: the only case with a *New ticket* button. */
export function cohorteInView(snapshot: CohorteSnapshot | null, activeProjectId: ProjectId | null): boolean {
  return !!snapshot?.planned && newTicketProjects(snapshot, activeProjectId).length > 0;
}

/**
 * The `N` key. `true`: the Cohorte view is up, so the key is spoken for there (it never opens *New
 * task*), whether or not a project in view uses Cohorte.
 */
export function takeNewTicketKey(): boolean {
  const { mainTab, activeProjectId } = useStore.getState();
  if (mainTab !== 'cohorte') return false;
  if (cohorteInView(useCohorteStore.getState().snapshot, activeProjectId)) openNewTicket();
  return true;
}
