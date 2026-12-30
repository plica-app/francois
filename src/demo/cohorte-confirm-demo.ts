// Demo decisions taken with a button: a confirmation, one that asks something Francois does not
// answer, one Cohorte refuses. Imported only by demo.ts, so it is dropped from a normal build.

import {
  COHORTE_CONFIRMED,
  type CohorteEndDecisionRequest,
  type CohorteEndDecisionResponse,
  type CohorteStartDecisionRequest,
  type CohorteStartDecisionResponse,
} from '../../contract/cohorte-tickets';
import { cohorteDetail, type CohorteDemoState } from './cohorte-fixtures';

/** Abandoning this one asks a question instead of a yes. */
const UNEXPECTED = 'freeze-contract';
/** Abandoning this one is refused. */
const REFUSED = 'reconcile-the-supplier-invoices-imported-twice';

const pending = new Map<string, CohorteStartDecisionRequest>();
let seq = 0;

const asks = ({ decision, id }: CohorteStartDecisionRequest) =>
  decision === 'ship'
    ? `Ship ${id} as a pull request? 1 criterion is not proven, and 2 choices were made for you.\nType yes to ship: `
    : `Type yes to ${decision === 'takeOver' ? 'take over' : decision} ${id}: `;

function take(state: CohorteDemoState, id: string): void {
  state.tickets[id] = 'answered';
  state.revision += 1;
}

const failed = (code: 'INVALID_INPUT' | 'COHORTE_REFUSED' | 'COHORTE_ACTION_FAILED', message: string) =>
  ({ ok: false as const, error: { code, message } });

export function cohorteDemoStartDecision(state: CohorteDemoState, request: CohorteStartDecisionRequest): CohorteStartDecisionResponse {
  const { projectId, id, decision } = request;
  const read = cohorteDetail(projectId, id, state);
  const offered =
    read.ok && (decision === 'approve' ? read.data.ask?.answers.includes('approve') : read.data.decisions.includes(decision));
  if (!offered) return failed('COHORTE_ACTION_FAILED', 'The ticket has moved on. Nothing was done.');
  if (decision === 'abandon' && id === REFUSED) return failed('COHORTE_REFUSED', 'Only a person at a terminal can abandon this ticket.');
  if (decision === 'abandon' && id === UNEXPECTED) {
    return { ok: true, data: { kind: 'unexpected', says: 'This ticket has a worktree.\nKeep it? [y/N]', confirmed: false } };
  }
  if (!(COHORTE_CONFIRMED as readonly string[]).includes(decision)) {
    take(state, id);
    return { ok: true, data: { kind: 'taken' } };
  }
  seq += 1;
  const token = `demo-decision-${seq}`;
  pending.set(token, request);
  return { ok: true, data: { kind: 'confirm', token, asks: asks(request) } };
}

export function cohorteDemoEndDecision(state: CohorteDemoState, { token, confirm }: CohorteEndDecisionRequest): CohorteEndDecisionResponse {
  const request = pending.get(token);
  pending.delete(token);
  if (!confirm) return { ok: true, data: null };
  if (!request) return failed('COHORTE_ACTION_FAILED', 'This confirmation has expired. Nothing was done.');
  take(state, request.id);
  return { ok: true, data: { kind: 'taken' } };
}
