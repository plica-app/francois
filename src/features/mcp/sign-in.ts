// mcp-manager FR-42, FR-43 — window 82 and its final states, as data: which of them a sign-in is in,
// and its words. Pure; SignInDialog.tsx draws it, the table reads the same titles for its tooltips.
//
// Every sentence here is Francois' own. A name comes from a third party and is only ever text (FR-60).

import type { AppError } from '../../../contract/common';
import type { McpErrorDetail, McpInputErrorDetail, McpSignIn, McpSignInEndReason } from '../../../contract/mcp-manager';
import { signInIsOver, type McpSignInRequest } from '../../lib/mcpManagerStore';

export type SignInPhaseView = 'starting' | 'waiting' | 'finishing';

export interface FinalView {
  kind: 'final';
  title: string;
  text: string;
  /** The button that starts again, if there is any point. */
  retry: 'Try again' | 'Sign in' | null;
}

export type SignInView =
  | { kind: 'waiting'; phase: SignInPhaseView; signIn: McpSignIn | null }
  | FinalView
  /** 82c takes over (MC-9). */
  | { kind: 'clientId' }
  /** Connected, cancelled, or nothing to say: the window closes. */
  | { kind: 'done' };

export const capitalized = (name: string): string => name.charAt(0).toUpperCase() + name.slice(1);

/** Null for a sign-in that ended with nothing to explain: the user cancelled it. */
export function endedView(reason: McpSignInEndReason | undefined, name: string): FinalView | null {
  const final = (title: string, text: string, retry: FinalView['retry']): FinalView => ({ kind: 'final', title, text, retry });
  switch (reason) {
    case 'cancelled':
      return null;
    case 'refused':
      return final(
        `${capitalized(name)} refused the sign-in`,
        'The access was declined, or the server rejected the answer. Nothing changed.',
        'Try again',
      );
    case 'timedOut':
      return final('No answer from the browser', `The sign-in to ${name} stopped after 5 minutes.`, 'Try again');
    case 'accountChanged':
      return final(
        `Sign-in to ${name} stopped`,
        'The Claude account changed while the browser was open. Start again for the account you want.',
        'Sign in',
      );
    case 'linkBlocked':
      return final('Francois did not open this link', `${name} gave an address that is neither https nor on this machine.`, null);
    case 'clientIdRequired':
      // Only for a server whose entry Francois cannot edit; the others get 82c.
      return final(`${name} needs a client ID`, 'Only its plugin can set it.', null);
    case 'stopped':
    case undefined:
      return final(`The sign-in to ${name} stopped`, 'Claude Code did not say why.', 'Try again');
  }
}

export interface SignInFacts {
  name: string;
  signIn: McpSignIn | undefined;
  request: McpSignInRequest | undefined;
  /** False for a server whose entry Francois cannot edit: no window 82c (FR-14). */
  canSetClientId: boolean;
}

export function signInInProgress(signIn: McpSignIn | undefined, request: McpSignInRequest | undefined): boolean {
  if (signIn && !signInIsOver(signIn)) return true;
  return request?.state === 'asking' && !request.cancel;
}

export function signInView({ name, signIn, request, canSetClientId }: SignInFacts): SignInView {
  if (signIn && !signInIsOver(signIn)) return { kind: 'waiting', phase: signIn.phase as SignInPhaseView, signIn };
  if (request?.state === 'asking') return request.cancel ? { kind: 'done' } : { kind: 'waiting', phase: 'starting', signIn: null };
  if (request?.state === 'failed') {
    return { kind: 'final', title: `The sign-in to ${name} did not start`, text: request.error.message, retry: 'Try again' };
  }
  if (signIn?.phase !== 'ended') return { kind: 'done' };
  if (signIn.reason === 'clientIdRequired' && canSetClientId) return { kind: 'clientId' };
  return endedView(signIn.reason, name) ?? { kind: 'done' };
}

/** The last sign-in's title, for the row of a server that still needs one (FR-43). */
export function lastSignInTitle(facts: SignInFacts): string | undefined {
  const view = signInView(facts);
  if (view.kind === 'final') return view.title;
  return view.kind === 'clientId' ? `${facts.name} needs a client ID` : undefined;
}

export function waitingLede(name: string, phase: SignInPhaseView): string {
  const verb = phase === 'starting' ? 'opens' : 'opened';
  return `${capitalized(name)} ${verb} in your browser. Approve the access there and this window closes by itself.`;
}

export function waitingLine(phase: SignInPhaseView, host: string | undefined, name: string): string {
  if (phase === 'starting') return 'Asking for the link…';
  return phase === 'finishing' ? 'Finishing…' : `Waiting for ${host ?? name}`;
}

/** FR-22: whether a browser on Windows reaches a port inside WSL is not known, so the words differ. */
export const pasteTitle = (wsl: boolean): string =>
  wsl ? 'If the browser cannot come back, paste the address here.' : 'The browser shows an error, or is on another machine?';

export const PASTE_HINT = 'Paste the full address of the last page.';

/**
 * What to say under the field. Null when the sign-in ended meanwhile: its final state says it. The
 * core's message is not used, so nothing that was pasted can come back through it.
 */
export function pasteError(error: AppError): string | null {
  const detail = error.detail as Partial<McpInputErrorDetail> & Partial<McpErrorDetail> | undefined;
  switch (detail?.problem) {
    case 'required':
      return PASTE_HINT;
    case 'noCode':
      return 'This address has no sign-in code. Copy the whole address.';
    case 'otherSignIn':
      return 'This address is from another attempt.';
  }
  return detail?.reason === 'signInEnded' ? null : 'Francois could not send this address. Paste it again.';
}
