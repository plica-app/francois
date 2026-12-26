// Screen 84 (mcp-manager FR-61 to FR-65; Figma 499:64172, light 499:65110): under the current turn, the
// servers Claude is working without because nobody has signed in to them. Not a transcript block, not a
// question: the turn goes on and the session does not wait. What it says is in sign-in-card.ts.

import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { McpServerInfo, SessionId, SessionMeta } from '../../../contract/common';
import { useMounted } from '../../lib/hooks/useMounted';
import { useSessionMeta } from '../../lib/hooks/useSessionMeta';
import { cancelMcpSignIn, setMcpServerEnabled } from '../../lib/mcpManagerStore';
import { sessionSignsInToMcp } from '../../lib/runtimeCapability';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import { StateIcon } from '../../ui/StateIcon';
import { SessionSignInButton, SessionSignInWindow } from './SessionSignIn';
import {
  closeSignInCard,
  FOLD_AFTER_MS,
  foldSignInCard,
  followSignInCard,
  keepEnter,
  serverDisplayName,
  sessionTarget,
  signInCardView,
  signInRoute,
  useSignInCards,
  type SignInCardView,
  type SignInMemory,
} from './sign-in-card';
import { lastSignInTitle } from './sign-in';
import { useMcpActivity } from './useMcpManager';
import './sign-in-card.css';

/** The CSS animation of `.mcp-card-slot--folding`. */
const FOLD_MS = 240;

const NO_SERVERS: McpServerInfo[] = [];
const NO_MEMORY: SignInMemory = {};

export interface McpSignInCardProps {
  sessionId: SessionId;
  /** The transcript is on screen: a card nobody sees does not fold. */
  visible: boolean;
  /** The card grew or changed: keep the end of the transcript in view. */
  onGrow: () => void;
}

export default function McpSignInCard(props: McpSignInCardProps): JSX.Element | null {
  const session = useSessionMeta(props.sessionId);
  return session && sessionSignsInToMcp(session) ? <Card {...props} session={session} /> : null;
}

function Card({ sessionId, session, visible, onGrow }: McpSignInCardProps & { session: SessionMeta }) {
  const followed = useSignInCards((s) => s.sessions[sessionId]);
  const activity = useMcpActivity(sessionTarget(sessionId));
  const view = signInCardView(followed?.memory ?? NO_MEMORY, followed?.servers ?? NO_SERVERS, activity);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => followSignInCard(sessionId), [sessionId]);

  // FR-63: what it says of a connected server goes after a while.
  const told = view?.connected.join('\n') ?? '';
  useEffect(() => {
    if (!told || !visible) return;
    const timer = window.setTimeout(() => foldSignInCard(sessionId, told.split('\n')), FOLD_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [sessionId, told, visible]);

  // The last card stays for the time it takes to fold.
  const last = useRef<SignInCardView | null>(null);
  const [folding, setFolding] = useState<SignInCardView | null>(null);
  const gone = view === null;
  useLayoutEffect(() => {
    if (!gone || !last.current) return;
    setFolding(last.current);
    last.current = null;
    const timer = window.setTimeout(() => setFolding(null), FOLD_MS);
    return () => {
      window.clearTimeout(timer);
      setFolding(null);
    };
  }, [gone]);
  useLayoutEffect(() => {
    if (view) last.current = view;
  });

  const said = view ? `${view.title}${view.kind === 'connected' ? '' : '.'} ${view.text}` : '';
  useLayoutEffect(() => {
    if (said) onGrow();
    // Once per change of the card: `onGrow` is new on each render of the transcript.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [said]);

  const shown = view ?? folding;
  return (
    <>
      {/* Always there, so that a card that appears is read out. */}
      <span className="mcp-card-live" role="status">
        {said}
      </span>
      {shown && (
        <div className={view ? 'conv-item mcp-card-slot' : 'conv-item mcp-card-slot mcp-card-slot--folding'} aria-hidden={view ? undefined : true}>
          <CardBody session={session} view={shown} onOpen={setOpen} />
        </div>
      )}
      {open !== null && <SessionSignInWindow session={session} serverId={open} onClose={() => setOpen(null)} />}
    </>
  );
}

function CardBody({ session, view, onOpen }: { session: SessionMeta; view: SignInCardView; onOpen: (serverId: string) => void }) {
  const target = sessionTarget(session.id);
  const serverId = view.kind === 'one' ? view.serverId : null;
  const activity = useMcpActivity(target)(serverId ?? '');
  const projectName = useStore((s) => s.projects.find((p) => p.id === session.projectId)?.name) ?? 'this project';
  const [failed, setFailed] = useState<string | null>(null);
  const mounted = useMounted();
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => setFailed(null), [serverId, view.kind]);

  // The button that was pressed goes when it has worked: the focus stays on the card, not on the page.
  const hadFocus = useRef(false);
  useEffect(() => {
    const note = (e: FocusEvent) => {
      const el = e.target instanceof Element ? e.target : null;
      if (!el?.closest('[role="dialog"]')) hadFocus.current = !!el && !!root.current?.contains(el);
    };
    document.addEventListener('focusin', note);
    return () => document.removeEventListener('focusin', note);
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (hadFocus.current && document.activeElement === document.body) root.current?.focus({ preventScroll: true });
    }, 0);
    return () => window.clearTimeout(timer);
  }, [view.kind, serverId]);

  const turnOff = (id: string) => {
    setFailed(null);
    void setMcpServerEnabled(target, id, false).then((res) => {
      if (res && !res.ok && mounted.current) setFailed(res.error.message);
    });
  };
  const review = () => {
    const { setFocusedPane, setMainTab } = useStore.getState();
    setFocusedPane('main');
    setMainTab('mcp');
  };

  const route = serverId === null ? null : signInRoute(serverId);
  const facts = route && { name: serverDisplayName(serverId ?? ''), canSetClientId: route.canSetClientId, signIn: activity.signIn, request: activity.request };
  const waiting = view.kind === 'one' && view.waiting;
  return (
    <div ref={root} tabIndex={-1} role="group" aria-label="MCP sign-in" onKeyDown={keepEnter} className={`mcp-card mcp-card--${view.kind === 'connected' ? 'connected' : 'asking'}`}>
      <StateIcon kind={view.kind === 'connected' ? 'done' : waiting ? 'running' : 'approval'} size={15} className="mcp-card__icon" />
      <div className="mcp-card__text">
        <span className="mcp-card__title">{view.title}</span>
        {failed ? (
          <span className="mcp-card__failed" role="alert">
            {failed}
          </span>
        ) : (
          <span className="mcp-card__line" title={facts && !waiting ? lastSignInTitle(facts) : undefined}>
            {view.text}
          </span>
        )}
      </div>
      {view.kind !== 'connected' && (
        <div className="mcp-card__actions">
          {serverId === null ? (
            <Button size="sm" variant="attention" onClick={review}>
              Review
            </Button>
          ) : (
            <>
              {waiting ? (
                <Button size="sm" variant="ghost" onClick={() => void cancelMcpSignIn(target, serverId, 'user')}>
                  Cancel sign-in
                </Button>
              ) : (
                !route?.connector && (
                  <Button size="sm" variant="ghost" className="mcp-card__off" busy={activity.pending?.kind === 'toggle'} title={`Turn off in ${projectName}`} onClick={() => turnOff(serverId)}>
                    <span className="truncate">Turn off in {projectName}</span>
                  </Button>
                )
              )}
              <SessionSignInButton session={session} serverId={serverId} onOpen={() => onOpen(serverId)} />
            </>
          )}
        </div>
      )}
      <IconButton size={24} title="Close" onClick={() => (view.kind === 'connected' ? foldSignInCard : closeSignInCard)(session.id, view.servers)}>
        <Icon name="x" size={13} />
      </IconButton>
    </div>
  );
}
