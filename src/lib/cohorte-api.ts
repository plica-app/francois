// Typed wrappers over the Cohorte commands (francois:cohorte:*) and their event stream. Each
// resolves a Result<T> (never rejects) per the contract.

import type { UnlistenFn } from '@tauri-apps/api/event';
import type {
  CohorteActRequest,
  CohorteActResponse,
  CohorteAnswerQuestionRequest,
  CohorteAnswerQuestionResponse,
  CohorteAnswerRequest,
  CohorteAnswerResponse,
  CohorteCheckResponse,
  CohorteDecideRequest,
  CohorteDecideResponse,
  CohorteDropTalkRequest,
  CohorteDropTalkResponse,
  CohorteEpicActRequest,
  CohorteEpicActResponse,
  CohorteEpicRequest,
  CohorteEpicResponse,
  CohorteEndDecisionRequest,
  CohorteEndDecisionResponse,
  CohorteEvent,
  CohorteFileDiffRequest,
  CohorteFileDiffResponse,
  CohorteFollowLogRequest,
  CohorteFollowLogResponse,
  CohorteFoldersRequest,
  CohorteFoldersResponse,
  CohorteRepairRequest,
  CohorteRepairResponse,
  CohorteReplyTalkRequest,
  CohorteReplyTalkResponse,
  CohorteStartDecisionRequest,
  CohorteStartDecisionResponse,
  CohorteStartTalkRequest,
  CohorteStartTalkResponse,
  CohorteSyncRequest,
  CohorteSyncResponse,
  CohorteTicketMoreResponse,
  CohorteTicketRequest,
  CohorteTicketResponse,
  CohorteTicketsResponse,
  CohorteUnfollowLogRequest,
  CohorteUnfollowLogResponse,
} from '../../contract/cohorte-tickets';
import { ipc, stream } from './api';

/** The last known state; the core spawns nothing for it. */
export const cohorteTickets = () => ipc<CohorteTicketsResponse>('cohorte_tickets');
/** francois:cohorte:check — the screen opened, or *Look again*. */
export const cohorteCheck = () => ipc<CohorteCheckResponse>('cohorte_check');
/** francois:cohorte:sync — asks Cohorte to read the tracker again; results come as snapshots. */
export const cohorteSync = (req: CohorteSyncRequest) => ipc<CohorteSyncResponse>('cohorte_sync', req);
/** francois:cohorte:folders — the Claude folders of this computer that hold something for this project. */
export const cohorteFolders = (req: CohorteFoldersRequest) => ipc<CohorteFoldersResponse>('cohorte_folders', req);

/** francois:cohorte:ticket — reads one ticket now. */
export const cohorteTicket = (req: CohorteTicketRequest) => ipc<CohorteTicketResponse>('cohorte_ticket', req);
/** francois:cohorte:ticketMore — what `ticket show --detail` adds; a short process of its own. */
export const cohorteTicketMore = (req: CohorteTicketRequest) => ipc<CohorteTicketMoreResponse>('cohorte_ticket_more', req);
/** francois:cohorte:repair — lets Cohorte repair the red checks; answers once Cohorte has. */
export const cohorteRepair = (req: CohorteRepairRequest) => ipc<CohorteRepairResponse>('cohorte_repair', req);
/** francois:cohorte:fileDiff — the diff of one changed file. */
export const cohorteFileDiff = (req: CohorteFileDiffRequest) => ipc<CohorteFileDiffResponse>('cohorte_file_diff', req);
/** francois:cohorte:act — runs one action on a ticket; answers once Cohorte has. */
export const cohorteAct = (req: CohorteActRequest) => ipc<CohorteActResponse>('cohorte_act', req);
/** francois:cohorte:epic — reads one epic and its run now. */
export const cohorteEpic = (req: CohorteEpicRequest) => ipc<CohorteEpicResponse>('cohorte_epic', req);
/** francois:cohorte:epicAct — resolves when Cohorte has answered. */
export const cohorteEpicAct = (req: CohorteEpicActRequest) => ipc<CohorteEpicActResponse>('cohorte_epic_act', req);
/** francois:cohorte:answer — sends one answer in the user's words; answers once Cohorte has. */
export const cohorteAnswer = (req: CohorteAnswerRequest) => ipc<CohorteAnswerResponse>('cohorte_answer', req);
/** francois:cohorte:answerQuestion — answers one stage request, whole. */
export const cohorteAnswerQuestion = (req: CohorteAnswerQuestionRequest) =>
  ipc<CohorteAnswerQuestionResponse>('cohorte_answer_question', req);

/** francois:cohorte:decide — opens the ticket's terminal on a decision. Decides nothing. */
export const cohorteDecide = (req: CohorteDecideRequest) => ipc<CohorteDecideResponse>('cohorte_decide', req);

/** francois:cohorte:startDecision — runs a decision up to Cohorte's confirmation. */
export const cohorteStartDecision = (req: CohorteStartDecisionRequest) =>
  ipc<CohorteStartDecisionResponse>('cohorte_start_decision', req);
/** francois:cohorte:endDecision — the user's click on a confirmation, or its Cancel. */
export const cohorteEndDecision = (req: CohorteEndDecisionRequest) => ipc<CohorteEndDecisionResponse>('cohorte_end_decision', req);

/** francois:cohorte:startTalk — sends a need to the product owner. */
export const cohorteStartTalk = (req: CohorteStartTalkRequest) => ipc<CohorteStartTalkResponse>('cohorte_start_talk', req);
/** francois:cohorte:replyTalk — one reply to a conversation. */
export const cohorteReplyTalk = (req: CohorteReplyTalkRequest) => ipc<CohorteReplyTalkResponse>('cohorte_reply_talk', req);
/** francois:cohorte:dropTalk — drops a conversation. */
export const cohorteDropTalk = (req: CohorteDropTalkRequest) => ipc<CohorteDropTalkResponse>('cohorte_drop_talk', req);

/** francois:cohorte:followLog — follows the ticket's log; returns at once, the log comes as events. */
export const cohorteFollowLog = (req: CohorteFollowLogRequest) => ipc<CohorteFollowLogResponse>('cohorte_follow_log', req);
/** francois:cohorte:unfollowLog — ends the follow named. */
export const cohorteUnfollowLog = (req: CohorteUnfollowLogRequest) => ipc<CohorteUnfollowLogResponse>('cohorte_unfollow_log', req);

/** Subscribe to francois://cohorte/event. */
export function onCohorteEvent(cb: (e: CohorteEvent) => void): Promise<UnlistenFn> {
  return stream<CohorteEvent>('francois://cohorte/event', cb);
}
