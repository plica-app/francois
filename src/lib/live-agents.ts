// What a session READS as while its subagents work. The core settles a session to `idle` as soon as
// its own turn ends, on purpose: the live child then takes the next message directly. Background
// subagents may still be running at that point, so every surface that DISPLAYS a state goes through
// here. Anything that asks "is a turn in flight?" (Stop, the composer, removal) keeps the raw status.

import type { SessionId, SessionMeta, SessionStatus } from '../../contract/common';
import type { SessionDerived } from '../../contract/fleet-board';

/** `idle` with subagents still running reads `running`; every other status is its own. */
export function shownStatus(status: SessionStatus, runningAgents: number): SessionStatus {
  return status === 'idle' && runningAgents > 0 ? 'running' : status;
}

/** `sessions` as displayed — the same array when no session is concerned. */
export function withShownStatus(
  sessions: SessionMeta[],
  derived: ReadonlyMap<SessionId, Pick<SessionDerived, 'runningAgentCount'>>,
): SessionMeta[] {
  let changed = false;
  const out = sessions.map((s) => {
    const status = shownStatus(s.status, derived.get(s.id)?.runningAgentCount ?? 0);
    if (status === s.status) return s;
    changed = true;
    // A retry left over from the settled turn must not read as under way.
    return { ...s, status, retry: undefined };
  });
  return changed ? out : sessions;
}

/** `2 subagents running` — what a session does when only its subagents work; null for none. */
export function runningAgentsLine(count: number): string | null {
  return count > 0 ? `${count} ${count === 1 ? 'subagent' : 'subagents'} running` : null;
}

/**
 * The working clock (`runningSince`) once a status or an agent count moved. It runs from the turn's
 * start until both the turn and its subagents are over, so a handover between them never resets it.
 */
export function workingSince(status: SessionStatus, runningAgents: number, since: number | undefined, now: number): number | null {
  const working = shownStatus(status, runningAgents) !== 'idle' && status !== 'done' && status !== 'error';
  return working ? (since ?? now) : null;
}
