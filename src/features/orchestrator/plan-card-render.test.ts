// PLIC-31 — the card that approves a plan shows every session it starts, and waits until it was read.

import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PlanStep, SpawnPlan } from '../../../contract/orchestrator';
import { isApproveChord, planStepsText } from './plan-draft';
import { SpawnPlanCard } from './SpawnPlanCard';
import type { PlanReview } from './usePlanReview';

const screen = vi.hoisted(() => ({ armed: true, unseen: false }));
vi.mock('../../lib/hooks/useAskGuard', async (original) => ({
  ...(await original<typeof import('../../lib/hooks/useAskGuard')>()),
  useAskGuard: () => ({ armed: screen.armed, accepts: () => screen.armed }),
  useUnseen: () => ({ unseen: screen.unseen, report: () => {} }),
}));
beforeEach(() => Object.assign(screen, { armed: true, unseen: false }));

const step = (name: string, over: Partial<PlanStep> = {}): PlanStep => ({
  name, task: `do ${name}`, projectId: 'p', projectName: 'orbit', modelId: 'm-1', modelLabel: 'Model 1',
  permissionMode: 'default', worktree: true, branch: `orch/${name}`, baseRef: 'main', after: [], ...over,
});

function card(steps: PlanStep[]): string {
  const pending: SpawnPlan = { requestId: 'r', orchestratorId: 'o', createdAt: 0, steps, argv: 'francois session spawn' };
  const review = { pending, deciding: null, canApprove: true, editing: false, dirty: false, denying: false, reason: '', cardError: null, gate: { current: null } } as unknown as PlanReview;
  return renderToStaticMarkup(createElement(SpawnPlanCard, { review }));
}
const approve = (html: string) => (html.match(/<button[^>]*>.*?<\/button>/gs) ?? []).find((b) => b.includes('Approve')) ?? '';

describe('the spawn plan card', () => {
  it('shows the task, the place, the model and the rights of every step', () => {
    const html = card([step('one'), step('two', { task: 'line 1\nline 2', worktree: false, permissionMode: 'bypassPermissions', after: [1] })]);
    for (const s of ['do one', 'orch/one', 'off main', 'Model 1 (m-1)', 'line 1\nline 2', 'the project checkout', 'permissions bypass', 'after 1']) expect(html).toContain(s);
    expect(approve(html)).not.toContain('disabled');
  });

  it('offers Approve only once the plan has settled on screen and was read to its end', () => {
    screen.armed = false;
    expect(approve(card([step('one')]))).toContain('disabled');
    Object.assign(screen, { armed: true, unseen: true });
    expect(approve(card([step('one')]))).toContain('disabled');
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
