import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cohorteDemoState, cohorteSnapshot } from './cohorte-fixtures';
import { cohorteDemoSync, SYNC_MS } from './cohorte-sync-demo';
import { PROJECT_LEDGER, PROJECT_ORBIT } from './fixtures';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const of = (state: ReturnType<typeof cohorteDemoState>, id: string) => cohorteSnapshot(state).projects.find((p) => p.projectId === id);

describe('the demo sync', () => {
  it('has one project synced and one never synced', () => {
    const state = cohorteDemoState();
    expect(of(state, PROJECT_ORBIT)).toMatchObject({ tracker: 'jira', sync: { state: 'idle' } });
    expect(of(state, PROJECT_ORBIT)?.sync?.at).toBeDefined();
    expect(of(state, PROJECT_LEDGER)).toMatchObject({ tracker: 'jira', sync: { state: 'idle' } });
    expect(of(state, PROJECT_LEDGER)?.sync?.at).toBeUndefined();
  });

  it('runs them in turn and moves the revision', () => {
    const state = cohorteDemoState();
    const emit = vi.fn();
    const before = of(state, PROJECT_ORBIT)?.revision ?? 0;
    expect(cohorteDemoSync(state, {}, emit).ok).toBe(true);
    expect([of(state, PROJECT_LEDGER)?.sync?.state, of(state, PROJECT_ORBIT)?.sync?.state]).toEqual(['running', 'waiting']);
    expect(cohorteDemoSync(state, {}, emit).ok).toBe(true);
    vi.advanceTimersByTime(SYNC_MS);
    expect([of(state, PROJECT_LEDGER)?.sync?.state, of(state, PROJECT_ORBIT)?.sync?.state]).toEqual(['idle', 'running']);
    expect(of(state, PROJECT_LEDGER)?.sync?.at).toBeDefined();
    vi.advanceTimersByTime(SYNC_MS);
    expect(of(state, PROJECT_ORBIT)?.sync?.state).toBe('idle');
    expect(of(state, PROJECT_ORBIT)?.revision).toBeGreaterThan(before);
    expect(vi.getTimerCount()).toBe(0);
    expect(emit).toHaveBeenCalled();
  });

  it('refuses a project with no tracker', () => {
    expect(cohorteDemoSync(cohorteDemoState(), { projectId: 'nope' }, () => {})).toMatchObject({
      ok: false,
      error: { code: 'INVALID_INPUT' },
    });
  });
});
