// The failure line of a sync (FR-9), among the view's problem lines.
import { describe, expect, it } from 'vitest';
import { actionLabel, syncLines } from './cohorte-problems';

const failure = (projectId: string, name: string, reason: string) => ({ projectId, name, tracker: 'Jira', reason });

describe('the sync lines', () => {
  it('names the project, gives the reason and offers to try that project again', () => {
    const lines = syncLines([failure('p1', 'Orbit', 'one\ntwo'), failure('p2', 'Ledger', 'no')], null);
    expect(lines).toHaveLength(2);
    expect(lines[0]).toMatchObject({
      tone: 'danger',
      names: ['Orbit'],
      title: 'Not synced with Jira',
      reason: 'one\ntwo',
      actions: [{ type: 'sync', projectId: 'p1' }],
    });
    expect(new Set(lines.map((l) => l.key)).size).toBe(2);
  });

  it('has no name for a request that was refused', () => {
    const [line] = syncLines([], { projectId: null, message: 'Nothing to sync.' });
    expect(line).toMatchObject({
      names: [],
      title: 'Not synced with Jira',
      reason: 'Nothing to sync.',
      actions: [{ type: 'sync', projectId: null }],
    });
  });

  it('is nothing without a failure', () => {
    expect(syncLines([], null)).toEqual([]);
  });

  it('calls the button Try again', () => {
    expect(actionLabel({ type: 'sync', projectId: 'p1' }, false)).toBe('Try again');
  });
});
