// PLIC-31 — the card that approves a plan shows every session it starts, and waits until it was read.

import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { FleetState, PlanStep, SpawnPlan } from '../../../contract/orchestrator';
import { useAskZone } from '../../lib/askZoneStore';
import { useOrchestratorStore } from '../../lib/orchestratorStore';
import { isApproveChord, planStepsText } from './plan-draft';
import PlanZone from './PlanZone';
import { SpawnPlanCard } from './SpawnPlanCard';
import type { PlanReview } from './usePlanReview';

// PLIC-31: what has been on screen needs a real one; here it is said (ask-gate.test, scripts/ask-screen).
const screen = vi.hoisted(() => ({ ready: true }));
vi.mock('../../lib/hooks/useAskGate', () => ({
  useAskGate: (_request: string, _parts: unknown, state: { whole: boolean }) => ({ bar: !state.whole ? 'cut' : screen.ready ? null : 'soon', allows: () => screen.ready, inSight: () => true, placed: true, restart: () => {} }),
  useSeenRegion: () => ({ seen: screen.ready, note: screen.ready ? null : '4 more lines hidden below', scrolls: false, above: 0 }),
}));
vi.mock('../../lib/orchestratorStore', async (original) => {
  const { useOrchestratorStore: store } = await original<typeof import('../../lib/orchestratorStore')>();
  return { useOrchestratorStore: Object.assign((selector: (s: ReturnType<typeof store.getState>) => unknown) => selector(store.getState()), store) };
});
vi.mock('../../lib/askZoneStore', async (original) => {
  const { useAskZone: store, ...rest } = await original<typeof import('../../lib/askZoneStore')>();
  return { ...rest, useAskZone: Object.assign((selector: (s: ReturnType<typeof store.getState>) => unknown) => selector(store.getState()), store) };
});
beforeEach(() => {
  screen.ready = true;
  useAskZone.setState({ heldPlans: new Set() });
});

const step = (name: string, over: Partial<PlanStep> = {}): PlanStep => ({
  name, task: `do ${name}`, projectId: 'p', projectName: 'orbit', modelId: 'm-1', modelLabel: 'Model 1',
  permissionMode: 'default', worktree: true, branch: `orch/${name}`, baseRef: 'main', after: [], ...over,
});

const planOf = (steps: PlanStep[]): SpawnPlan => ({ requestId: 'r', orchestratorId: 'o', createdAt: 0, steps, argv: 'francois session spawn' });
/** The plan in the approval zone. */
function zone(steps: PlanStep[]): string {
  useOrchestratorStore.setState({ fleets: { o: { pending: planOf(steps), steps: [] } as unknown as FleetState }, configs: {} });
  return renderToStaticMarkup(createElement(PlanZone, { orchestratorId: 'o' }));
}
const approve = (html: string) => (html.match(/<button[^>]*>.*?<\/button>/gs) ?? []).find((b) => b.includes('Approve')) ?? '';

describe('the plan in the approval zone', () => {
  it('shows the task, the place, the model and the rights of every step', () => {
    const html = zone([step('one'), step('two', { task: 'line 1\nline 2', worktree: false, permissionMode: 'bypassPermissions', after: [1] })]);
    for (const s of ['do one', 'orch/one', 'off main', 'Model 1 (m-1)', 'line 1\nline 2', 'the project checkout', 'permissions bypass', 'after 1']) expect(html).toContain(s);
    expect(approve(html)).not.toContain('disabled');
  });

  it('offers Approve only once the plan has settled on screen and was read to its end', () => {
    screen.ready = false;
    expect(approve(zone([step('one')]))).toContain('disabled');
  });

  it('approves nothing while the person is writing another plan', () => {
    useAskZone.getState().holdPlan('r', true);
    const html = zone([step('one')]);
    expect(approve(html)).toContain('disabled');
    expect(html).toContain('unsaved edits');
  });

  it('is only reviewed, edited or denied from the card in the conversation', () => {
    const review = { pending: planOf([step('one')]), deciding: false, editing: false, dirty: false, denying: false, reason: '', cardError: null } as unknown as PlanReview;
    const html = renderToStaticMarkup(createElement(SpawnPlanCard, { review }));
    expect([...html.matchAll(/<button[^>]*>([^<]*)/g)].map((m) => m[1])).toEqual(['Review', 'Edit plan', 'Deny']);
  });

  it('names hidden characters, and a line break in a name cannot forge a step', () => {
    const text = planStepsText([step('a\n2. b', { task: 'x\u200by' })]);
    expect(text.split('\n')).toHaveLength(2);
    expect(text).toContain('x⟨U+200B⟩y');
  });

  it('ignores a held key', () => {
    const e = { key: 'Enter', metaKey: false, ctrlKey: true };
    expect(isApproveChord(e)).toBe(true);
    expect(isApproveChord({ ...e, repeat: true })).toBe(false);
  });
});
