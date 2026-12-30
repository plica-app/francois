// The demo's Cohorte commands, on the fixtures beside it. Imported only by demo.ts, so it is dropped
// from a normal build with the rest of the fake fleet.

import type {
  CohorteActRequest,
  CohorteAnswerQuestionRequest,
  CohorteAnswerRequest,
  CohorteDecision,
  CohorteDropTalkRequest,
  CohorteEndDecisionRequest,
  CohorteEpicActRequest,
  CohorteEpicRequest,
  CohorteFollowLogRequest,
  CohorteRepairRequest,
  CohorteReplyTalkRequest,
  CohorteStartDecisionRequest,
  CohorteStartTalkRequest,
  CohorteSyncRequest,
  CohorteUnfollowLogRequest,
} from '../../contract/cohorte-tickets';
import type { Result } from '../../contract/common';
import type { ShellEvent } from '../../contract/shell-terminal';
import { demoActivity, demoFollowLog, demoUnfollowLog } from './cohorte-activity-demo';
import { cohorteFileDiff, cohorteTicketMore } from './cohorte-changes-fixtures';
import { cohorteDemoEndDecision, cohorteDemoStartDecision } from './cohorte-confirm-demo';
import { cohorteEpic, cohorteEpicAct } from './cohorte-epic-fixtures';
import {
  cohorteAct,
  cohorteAnswer,
  cohorteAnswerQuestion,
  cohorteDemoState,
  cohorteDetail,
  cohorteRepair,
  cohorteSnapshot,
  type CohorteDemoState,
} from './cohorte-fixtures';
import { cohorteDemoSync } from './cohorte-sync-demo';
import { cohorteDemoAdvance, cohorteDemoDrop, cohorteDemoReply, cohorteDemoStart } from './cohorte-talk-fixtures';
import { cohorteDemoDecide, cohorteDemoShell, cohorteDemoTerminal } from './cohorte-terminal-demo';
import { PROJECT_INFRA } from './fixtures';

type Args = Record<string, unknown> | undefined;

export interface CohorteDemoIo {
  emit: (channel: string, payload: unknown) => void;
  shell: (e: ShellEvent) => void;
}

const ok = <T>(data: T): Result<T> => ({ ok: true, data });

// Where the demo's actions have left its tickets; made on first use: nothing may run at module scope.
let acted: CohorteDemoState | null = null;
const cohorteState = () => (acted ??= cohorteDemoState());

const emitSnapshot = (io: CohorteDemoIo, state: CohorteDemoState) =>
  io.emit('francois://cohorte/event', { type: 'cohorte.snapshot', snapshot: cohorteSnapshot(state) });

/** A conversation command, then the product owner's next move a moment later. */
function talk(cmd: string, a: Args, io: CohorteDemoIo): unknown {
  const state = cohorteState();
  const response =
    cmd === 'cohorte_start_talk'
      ? cohorteDemoStart(state, a as unknown as CohorteStartTalkRequest)
      : cmd === 'cohorte_reply_talk'
        ? cohorteDemoReply(state, a as unknown as CohorteReplyTalkRequest)
        : cohorteDemoDrop(state, a as unknown as CohorteDropTalkRequest);
  if (!response.ok) return response;
  emitSnapshot(io, state);
  const runId = response.data?.runId ?? String(a?.runId);
  setTimeout(() => {
    cohorteDemoAdvance(state, runId);
    emitSnapshot(io, state);
  }, 2500);
  return response;
}

/** `undefined`: not a Cohorte command. */
export function routeCohorte(cmd: string, a: Args, io: CohorteDemoIo): unknown {
  const ticketShell = cohorteDemoShell(cmd, a, io.shell);
  if (ticketShell !== undefined) return ticketShell;
  switch (cmd) {
    case 'cohorte_tickets':
      return ok(cohorteSnapshot(cohorteState()));
    case 'cohorte_sync':
      return cohorteDemoSync(cohorteState(), (a ?? {}) as CohorteSyncRequest, () => emitSnapshot(io, cohorteState()));
    case 'cohorte_folders':
      return ok({ folders: a?.projectId === PROJECT_INFRA ? [{ path: '~/.claude-perso', tickets: 12 }] : [] });
    // No native dialog in the demo: as if cancelled.
    case 'project_pick_cohorte_folder':
      return ok(null);
    case 'cohorte_ticket': {
      const read = cohorteDetail(String(a?.projectId), String(a?.id), cohorteState());
      if (!read.ok) return read;
      return ok({ ...read.data, terminal: cohorteDemoTerminal(String(a?.projectId), String(a?.id)) });
    }
    case 'cohorte_ticket_more': {
      const id = String(a?.id);
      const more = cohorteTicketMore(id, cohorteState().tickets[id] === 'repairing');
      return more.ok ? ok({ ...more.data, activity: demoActivity(id) }) : more;
    }
    case 'cohorte_follow_log':
      return demoFollowLog(a as unknown as CohorteFollowLogRequest, io.emit);
    case 'cohorte_unfollow_log':
      return demoUnfollowLog(a as unknown as CohorteUnfollowLogRequest);
    case 'cohorte_file_diff':
      return cohorteFileDiff(String(a?.path));
    case 'cohorte_epic':
      return cohorteEpic(cohorteState(), a as unknown as CohorteEpicRequest);
    case 'cohorte_epic_act': {
      const state = cohorteState();
      const response = cohorteEpicAct(state, a as unknown as CohorteEpicActRequest);
      if (response.ok) emitSnapshot(io, state);
      return response;
    }
    case 'cohorte_start_decision':
    case 'cohorte_end_decision': {
      const state = cohorteState();
      const before = state.revision;
      const response =
        cmd === 'cohorte_start_decision'
          ? cohorteDemoStartDecision(state, a as unknown as CohorteStartDecisionRequest)
          : cohorteDemoEndDecision(state, a as unknown as CohorteEndDecisionRequest);
      if (state.revision !== before) emitSnapshot(io, state);
      return response;
    }
    case 'cohorte_act':
    case 'cohorte_answer':
    case 'cohorte_answer_question':
    case 'cohorte_repair': {
      const state = cohorteState();
      const before = state.revision;
      const response =
        cmd === 'cohorte_act'
          ? cohorteAct(state, a as unknown as CohorteActRequest)
          : cmd === 'cohorte_answer'
            ? cohorteAnswer(state, a as unknown as CohorteAnswerRequest)
            : cmd === 'cohorte_repair'
              ? cohorteRepair(state, a as unknown as CohorteRepairRequest)
              : cohorteAnswerQuestion(state, a as unknown as CohorteAnswerQuestionRequest);
      // A question answered elsewhere moves the ticket and still refuses.
      if (state.revision !== before) emitSnapshot(io, state);
      return response;
    }
    case 'cohorte_start_talk':
    case 'cohorte_reply_talk':
    case 'cohorte_drop_talk':
      return talk(cmd, a, io);
    case 'cohorte_decide':
      return cohorteDemoDecide(String(a?.projectId), String(a?.id), a?.decision as CohorteDecision);
    default:
      return undefined;
  }
}
