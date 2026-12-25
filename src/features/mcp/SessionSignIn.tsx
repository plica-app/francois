// mcp-manager FR-63, FR-66 — signing in to a server of a session: the one button and the one window
// that the card, the MCP tab and the Context tab share. Always on the session's own target.

import { useState, type KeyboardEvent } from 'react';
import { createPortal } from 'react-dom';
import type { SessionMeta } from '../../../contract/common';
import { editorOpenTarget } from '../../lib/api';
import { showToast } from '../../lib/toast';
import { Button } from '../../ui/Button';
import ClientIdDialog from './ClientIdDialog';
import { CONNECTORS_URL } from './mcp-settings';
import { serverDisplayName, sessionTarget, signInFromSession, signInRoute, WAITING_TEXT } from './sign-in-card';
import { signInInProgress } from './sign-in';
import SignInDialog from './SignInDialog';
import { useMcpActivity } from './useMcpManager';
import './sign-in-card.css';

/** The roster opens its row on ⏎ from a window listener: a button of ours must not also do that. */
export function keepEnter(e: KeyboardEvent) {
  if (e.key === 'Enter') e.stopPropagation();
}

/** Window 82, or 82c when the server wants a client ID. Drawn on the body: a transcript scrolls and clips. */
export function SessionSignInWindow({ session, serverId, onClose }: { session: SessionMeta; serverId: string; onClose: () => void }) {
  const [askClientId, setAskClientId] = useState(false);
  const target = sessionTarget(session.id);
  const serverName = serverDisplayName(serverId);
  const dialog = askClientId ? (
    <ClientIdDialog
      target={target}
      serverId={serverId}
      serverName={serverName}
      onClose={onClose}
      onSignIn={() => {
        void signInFromSession(session.id, serverId);
        setAskClientId(false);
      }}
    />
  ) : (
    <SignInDialog
      target={target}
      serverId={serverId}
      serverName={serverName}
      wsl={session.runtime === 'wsl'}
      restartTarget={target}
      onRestart={() => undefined}
      onNeedsClientId={signInRoute(serverId).canSetClientId ? () => setAskClientId(true) : undefined}
      onClose={onClose}
    />
  );
  // The keys of a portal bubble to its React parent.
  return (
    <div className="mcp-sign-in-host" onKeyDown={keepEnter}>
      {createPortal(dialog, document.body)}
    </div>
  );
}

export interface SessionSignInButtonProps {
  session: SessionMeta;
  serverId: string;
  autoFocus?: boolean;
  /** Start, or join, the sign-in and show its window. */
  onOpen: () => void;
}

/** **Sign in**; *Waiting for your browser…* while one is in progress; the way out to claude.ai for a connector. */
export function SessionSignInButton({ session, serverId, autoFocus, onOpen }: SessionSignInButtonProps) {
  const { signIn, request } = useMcpActivity(sessionTarget(session.id))(serverId);
  const name = serverDisplayName(serverId);
  if (signInRoute(serverId).connector) {
    return (
      <Button size="sm" autoFocus={autoFocus} aria-label={`Manage on claude.ai: ${name}`} onKeyDown={keepEnter} onClick={openConnectors}>
        Manage on claude.ai
      </Button>
    );
  }
  const waiting = signInInProgress(signIn, request);
  const label = waiting ? WAITING_TEXT : 'Sign in';
  return (
    <Button
      size="sm"
      variant={waiting ? 'secondary' : 'attention'}
      autoFocus={autoFocus}
      aria-label={`${label}: ${name}`}
      onKeyDown={keepEnter}
      onClick={() => {
        void signInFromSession(session.id, serverId);
        onOpen();
      }}
    >
      {label}
    </Button>
  );
}

function openConnectors() {
  void editorOpenTarget({ target: CONNECTORS_URL }).then(
    (res) => !res.ok && showToast(res.error.message, 'error'),
    () => showToast('Could not reach the core', 'error'),
  );
}
