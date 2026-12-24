// PLIC-31 V6-2, V6-6 — every surface that names a request, in one place, the approval zone included. A hidden character
// anywhere in a request is spelled out wherever it is printed, attributes included, and a second
// request waits behind the first instead of taking its place.

import { createElement, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PermissionAsk, SessionMeta } from '../../contract/common';
import { ApprovalAsk } from '../features/orchestrator/FleetCardNeedsYou';
import { OverviewCard } from '../features/overview/OverviewCard';
import PermissionCard from '../features/permissions/PermissionCard';
import PermissionZone from '../features/permissions/PermissionZone';
import type { RosterRowContext } from '../features/sessions/roster-context';
import { RosterRow } from '../features/sessions/RosterRow';
import { observeRequestEvent } from '../lib/request-replies';
import { useStore } from '../lib/store';

vi.mock('../lib/store', async (importOriginal) => {
  const original = await importOriginal<typeof import('../lib/store')>();
  const get = original.useStore.getState;
  return { ...original, useStore: Object.assign((selector: (s: ReturnType<typeof get>) => unknown) => selector(get()), original.useStore) };
});

const meta = { id: 'surf', name: 'surf', agentRuntime: 'claude-code', status: 'awaiting_approval', cwd: 'C:/wt', lastActivityAt: 0, model: { id: 'm', label: 'm' } } as SessionMeta;
beforeEach(() => useStore.setState({ sessions: [meta], pendingAsks: new Map(), pendingQuestions: new Map() }));

const H = '\u202E';
const hidden = (toolName: string, input: Record<string, string>, summary: string): PermissionAsk => ({
  toolName: toolName + H, summary: summary + H, inputJson: JSON.stringify(Object.fromEntries(Object.entries(input).map(([k, v]) => [k + H, v + H]))),
  cwd: `C:/wt${H}`, pattern: `Bash(x${H})`, patternLabel: `x${H}`, decisionReason: `why${H}`, decisionReasonType: 'hook', decisionReasonHookEvent: `Pre${H}`,
});
/** The same, for the surfaces that know the tool: its name and its keys are then plain. */
const known = (toolName: string, input: Record<string, string>, summary: string): PermissionAsk => ({
  ...hidden(toolName, input, summary), toolName, inputJson: JSON.stringify(Object.fromEntries(Object.entries(input).map(([k, v]) => [k, v + H]))),
});
const ASKS: [string, PermissionAsk][] = [
  ['Bash', known('Bash', { command: 'ls', description: 'd' }, 'ls')],
  ['Edit', known('Edit', { file_path: 'a.ts', old_string: 'a', new_string: 'b' }, 'a.ts')],
  ['WebFetch', known('WebFetch', { url: 'https://a.example/', prompt: 'p' }, 'https://a.example/')],
  ['Agent', known('Agent', { prompt: 'go', isolation: 'worktree' }, 'go')],
  ['a tool nobody knows', hidden('mcp__a__b', { x: 'y' }, '')],
];

const empty = new Map();
const ctx = {
  home: 'C:/', now: 0, derived: empty, cursorId: null, activeSessionId: null, tileOf: () => ({ monogram: 'A', hue: 'blue' }), projectLabelOf: () => null,
  projectAccountIdOf: () => undefined, paneOf: () => null, pulls: empty, onSelect: () => {}, pickedIds: new Set(), onReviewPlan: () => {}, onContext: () => {},
  cohorte: { bySession: empty, hostLines: empty }, placement: { via: empty }, ticketNested: new Set(), ticketMode: false, motionOf: () => null,
} as unknown as RosterRowContext;

const SURFACES: Record<string, (ask: PermissionAsk, blockId: string) => ReactElement> = {
  'the approval zone': (ask, blockId) => createElement(PermissionZone, { sessionId: meta.id, parked: { blockId, ask } }),
  'the reminder in the session': (ask, blockId) => createElement(PermissionCard, { sessionId: meta.id, b: { kind: 'permission', blockId, isStreaming: true, state: 'pending', ask } }),
  'its outcome line': (ask, blockId) => createElement(PermissionCard, { sessionId: meta.id, b: { kind: 'permission', blockId, isStreaming: false, state: 'allowed', ask } }),
  'the roster': () => createElement(RosterRow, { session: meta, state: 'attention', ctx }),
  'the Overview': () => createElement(OverviewCard, { session: meta, kind: 'approval', derived: undefined, projectName: null, now: 0, onOpen: () => {} }),
  'the Fleet': (ask, blockId) => createElement(ApprovalAsk, { child: meta, task: 't', parked: { blockId, ask } }),
};

const park = (ask: PermissionAsk, blockId: string) => {
  observeRequestEvent({ type: 'permission.asked', sessionId: meta.id, blockId, ask }, meta);
  useStore.getState().parkAsk(meta.id, { blockId, ask });
};

describe.each(Object.entries(SURFACES))('%s', (name, surface) => {
  it.each(ASKS)('spells out what is hidden in %s', (tool, ask) => {
    const blockId = `${name}-${tool}`;
    park(ask, blockId);
    const html = renderToStaticMarkup(surface(ask, blockId));
    expect(html).toContain('⟨U+202E⟩');
    expect(html).not.toContain(H);
  });
});

describe('no surface but the zone', () => {
  it.each(Object.keys(SURFACES).filter((name) => name !== 'the approval zone'))('%s has a button that allows', (name) => {
    const ask = ASKS[0]![1];
    park(ask, `yes-${name}`);
    const html = renderToStaticMarkup(SURFACES[name]!(ask, `yes-${name}`));
    const buttons = [...html.matchAll(/<button[^>]*>(?:<[^>]*>)*([^<]*)/g)].map((m) => m[1]);
    expect(buttons.filter((label) => /allow|always|approve/i.test(label!))).toEqual([]);
  });
});

describe('two requests at once', () => {
  const plain = (command: string): PermissionAsk => ({ toolName: 'Bash', summary: command, inputJson: JSON.stringify({ command }), cwd: 'C:/wt', pattern: '', patternLabel: '' });
  it.each(['the roster', 'the Overview'])('%s keeps the first and counts the second', (name) => {
    park(plain('git status'), `${name}-1`);
    park(plain('node other.js'), `${name}-2`);
    const html = renderToStaticMarkup(SURFACES[name]!(plain(''), ''));
    expect(html).toContain('git status');
    expect(html).not.toContain('other.js');
    expect(html).toContain('+1 more request waiting');
  });
});
