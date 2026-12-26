// mcp-manager FR-42, FR-43 — the window's states and their words.

import { describe, expect, it } from 'vitest';
import type { AppError } from '../../../contract/common';
import type { McpSignIn, McpSignInEndReason } from '../../../contract/mcp-manager';
import { lastSignInTitle, pasteError, pasteTitle, signInInProgress, signInView, waitingLede, waitingLine } from './sign-in';

const signIn = (phase: McpSignIn['phase'], reason?: McpSignInEndReason): McpSignIn => ({
  id: 's',
  contextId: 'c',
  serverId: 'notion',
  serverName: 'notion',
  host: 'mcp.notion.com',
  accountId: 'a',
  phase,
  reason,
  startedAt: 0,
  deadlineAt: 300_000,
});
const facts = { name: 'notion', signIn: undefined, request: undefined, canSetClientId: true };
const asking = { state: 'asking' } as const;

describe('signInView', () => {
  it('goes from the click to the connection', () => {
    expect(signInView({ ...facts, request: asking })).toEqual({ kind: 'waiting', phase: 'starting', signIn: null });
    for (const phase of ['starting', 'waiting', 'finishing'] as const) {
      // The request may still wait for its answer: the events know better.
      expect(signInView({ ...facts, request: asking, signIn: signIn(phase) })).toMatchObject({ kind: 'waiting', phase });
    }
    expect(signInView({ ...facts, signIn: signIn('connected') })).toEqual({ kind: 'done' });
  });

  it('a new request hides how the last attempt ended', () => {
    expect(signInView({ ...facts, request: asking, signIn: signIn('ended', 'refused') }).kind).toBe('waiting');
  });

  it('closes when the user cancelled, with or without an id', () => {
    expect(signInView({ ...facts, signIn: signIn('ended', 'cancelled') })).toEqual({ kind: 'done' });
    expect(signInView({ ...facts, request: { state: 'asking', cancel: 'user' } })).toEqual({ kind: 'done' });
    expect(signInView(facts)).toEqual({ kind: 'done' });
  });

  it.each([
    ['refused', 'Notion refused the sign-in', 'Try again'],
    ['timedOut', 'No answer from the browser', 'Try again'],
    ['accountChanged', 'Sign-in to notion stopped', 'Sign in'],
    ['stopped', 'The sign-in to notion stopped', 'Try again'],
    ['linkBlocked', 'Francois did not open this link', null],
  ] as const)('%s', (reason, title, retry) => {
    expect(signInView({ ...facts, signIn: signIn('ended', reason) })).toMatchObject({ kind: 'final', title, retry });
  });

  it('a server that needs a client ID goes to 82c, unless its plugin owns the entry', () => {
    const ended = signIn('ended', 'clientIdRequired');
    expect(signInView({ ...facts, signIn: ended })).toEqual({ kind: 'clientId' });
    expect(signInView({ ...facts, signIn: ended, canSetClientId: false })).toMatchObject({ kind: 'final', retry: null });
  });

  it('says why a sign-in could not start', () => {
    const error: AppError = { code: 'MCP_ERROR', message: 'Claude Code could not do that.' };
    expect(signInView({ ...facts, request: { state: 'failed', error } })).toMatchObject({
      title: 'The sign-in to notion did not start',
      text: error.message,
    });
  });
});

it('signInInProgress: asked, or anything not over', () => {
  expect(signInInProgress(undefined, undefined)).toBe(false);
  expect(signInInProgress(undefined, asking)).toBe(true);
  expect(signInInProgress(undefined, { state: 'asking', cancel: 'user' })).toBe(false);
  expect(signInInProgress(signIn('finishing'), undefined)).toBe(true);
  expect(signInInProgress(signIn('connected'), undefined)).toBe(false);
  expect(signInInProgress(signIn('ended', 'refused'), undefined)).toBe(false);
});

it('lastSignInTitle: only when there is something to explain', () => {
  expect(lastSignInTitle({ ...facts, signIn: signIn('ended', 'timedOut') })).toBe('No answer from the browser');
  expect(lastSignInTitle({ ...facts, signIn: signIn('ended', 'clientIdRequired') })).toBe('notion needs a client ID');
  expect(lastSignInTitle({ ...facts, signIn: signIn('ended', 'cancelled') })).toBeUndefined();
  expect(lastSignInTitle({ ...facts, signIn: signIn('waiting') })).toBeUndefined();
});

it('the waiting lines', () => {
  expect(waitingLine('starting', 'h', 'n')).toBe('Asking for the link…');
  expect(waitingLine('waiting', 'mcp.notion.com', 'notion')).toBe('Waiting for mcp.notion.com');
  expect(waitingLine('waiting', undefined, 'notion')).toBe('Waiting for notion');
  expect(waitingLine('finishing', 'h', 'n')).toBe('Finishing…');
  expect(waitingLede('notion', 'starting')).toContain('Notion opens');
  expect(waitingLede('notion', 'waiting')).toContain('Notion opened');
  expect(pasteTitle(true)).not.toBe(pasteTitle(false));
});

describe('pasteError', () => {
  const error = (detail: unknown): AppError => ({ code: 'INVALID_INPUT', message: 'from the core', detail });
  it('has its own words for each problem', () => {
    expect(pasteError(error({ field: 'callbackUrl', problem: 'noCode' }))).toContain('no sign-in code');
    expect(pasteError(error({ field: 'callbackUrl', problem: 'otherSignIn' }))).toContain('another attempt');
    expect(pasteError(error({ field: 'callbackUrl', problem: 'required' }))).toContain('full address');
  });
  it('leaves the end of the sign-in to its final state', () => {
    expect(pasteError(error({ reason: 'signInEnded' }))).toBeNull();
  });
  it('never repeats the message it was given', () => {
    expect(pasteError(error(undefined))).not.toContain('from the core');
  });
});
