// Window 82 and its final states 82a, 82b, 82d (mcp-manager FR-42, FR-43; Figma 499:63039, 499:64198,
// 499:64211, 499:64262 and their light twins). It only shows a sign-in: `startMcpSignIn` starts one,
// and closing this window never cancels it. One Modal stays mounted across the states, so that the
// focus goes back to what opened it.
//
// The pasted address lives in `address` below and nowhere else: it is cleared as it is sent, and is
// never logged nor stored.

import { useEffect, useId, useState, type FormEvent } from 'react';
import type { McpTarget } from '../../../contract/mcp-manager';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import { useMounted } from '../../lib/hooks/useMounted';
import { mcpSignInCopyLink, mcpSignInFinish, mcpSignInOpen } from '../../lib/mcp-api';
import { cancelMcpSignIn, startMcpSignIn } from '../../lib/mcpManagerStore';
import { formatStepElapsed } from '../../lib/tool-step';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import { Modal } from '../../ui/Modal';
import { StateIcon } from '../../ui/StateIcon';
import { PASTE_HINT, pasteError, pasteTitle, signInView, waitingLede, waitingLine, type FinalView, type SignInPhaseView } from './sign-in';
import { useMcpActivity } from './useMcpManager';
import './sign-in.css';

export interface SignInDialogProps {
  /** The project and account, or the session, the sign-in was started for. */
  target: McpTarget;
  serverId: string;
  serverName: string;
  /** The context runs in WSL: the paste field explains itself differently (FR-22). */
  wsl: boolean;
  /** Where *Try again* and *Sign in* start: another account than `target` after 82d. Null hides them. */
  restartTarget: McpTarget | null;
  /** A new sign-in was started on `restartTarget`: keep this window open on it. */
  onRestart: (target: McpTarget) => void;
  /** The server wants a client ID: open 82c in this window's place. Omit it when its entry cannot be edited. */
  onNeedsClientId?: () => void;
  onClose: () => void;
}

export default function SignInDialog({
  target,
  serverId,
  serverName,
  wsl,
  restartTarget,
  onRestart,
  onNeedsClientId,
  onClose,
}: SignInDialogProps): JSX.Element | null {
  const { signIn, request } = useMcpActivity(target)(serverId);
  const view = signInView({ name: serverName, signIn, request, canSetClientId: onNeedsClientId !== undefined });
  const titleId = useId();

  useEffect(() => {
    if (view.kind === 'done') onClose();
    else if (view.kind === 'clientId') onNeedsClientId?.();
    // Once per state: the callbacks are new on each render of the page.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view.kind]);

  if (view.kind === 'done' || view.kind === 'clientId') return null;
  const waiting = view.kind === 'waiting';
  const restart = () => {
    if (!restartTarget) return;
    void startMcpSignIn(restartTarget, serverId);
    onRestart(restartTarget);
  };

  return (
    <Modal
      width={waiting ? 520 : 440}
      align="center"
      className="mcp-sign-in"
      closeOnEscape
      closeOnBackdropClick
      ariaLabelledBy={titleId}
      onClose={onClose}
    >
      <div className="mcp-sign-in__body">
        <div className="mcp-sign-in__head">
          <h2 id={titleId} className="mcp-sign-in__title">
            {waiting ? `Sign in to ${serverName}` : view.title}
          </h2>
          <IconButton size={24} title={waiting ? 'Close, the sign-in goes on' : 'Close'} onClick={onClose}>
            <Icon name="x" size={15} />
          </IconButton>
        </div>
        {/* One region for the window's whole life, so that each phase and the end are read out. */}
        <p className="mcp-sign-in__live" role="status">
          {waiting ? waitingLine(view.phase, view.signIn?.host, serverName) : `${view.title}. ${view.text}`}
        </p>
        {view.kind === 'waiting' ? (
          <Waiting
            name={serverName}
            phase={view.phase}
            signInId={view.signIn?.id ?? null}
            startedAt={view.signIn?.startedAt ?? null}
            host={view.signIn?.host}
            wsl={wsl}
            onCancel={() => {
              void cancelMcpSignIn(target, serverId, 'user');
              onClose();
            }}
          />
        ) : (
          <Final view={view} canRestart={restartTarget !== null} onRestart={restart} onClose={onClose} />
        )}
      </div>
    </Modal>
  );
}

function Final({ view, canRestart, onRestart, onClose }: { view: FinalView; canRestart: boolean; onRestart: () => void; onClose: () => void }) {
  const retry = canRestart ? view.retry : null;
  return (
    <>
      <p className="mcp-sign-in__text">{view.text}</p>
      <div className="mcp-sign-in__footer">
        <Button variant="ghost" autoFocus={!retry} onClick={onClose}>
          Close
        </Button>
        {retry && (
          <Button variant="primary" autoFocus onClick={onRestart}>
            {retry}
          </Button>
        )}
      </div>
    </>
  );
}

interface WaitingProps {
  name: string;
  phase: SignInPhaseView;
  /** Null until the core has registered the sign-in. */
  signInId: string | null;
  startedAt: number | null;
  host: string | undefined;
  wsl: boolean;
  onCancel: () => void;
}

function Waiting({ name, phase, signInId, startedAt, host, wsl, onCancel }: WaitingProps) {
  const [address, setAddress] = useState('');
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [link, setLink] = useState<{ copied: boolean; problem: string | null }>({ copied: false, problem: null });
  const now = useElapsedClock(startedAt !== null);
  const mounted = useMounted();
  const fieldId = useId();
  const hintId = useId();
  const linkReady = signInId !== null && phase !== 'starting';

  const finish = async (e: FormEvent) => {
    e.preventDefault();
    if (!signInId || sending) return;
    const callbackUrl = address.trim();
    setAddress('');
    if (!callbackUrl) return setError(PASTE_HINT);
    setError(null);
    setSending(true);
    const problem = await mcpSignInFinish({ signInId, callbackUrl }).then(
      (res) => (res.ok ? null : pasteError(res.error)),
      () => 'Could not reach the core',
    );
    if (!mounted.current) return;
    setSending(false);
    setError(problem);
  };

  const withLink = async (call: typeof mcpSignInOpen, problem: string, copied: boolean) => {
    if (!signInId) return;
    const done = await call({ signInId }).then(
      (res) => res.ok,
      () => false,
    );
    if (mounted.current) setLink({ copied: done && copied, problem: done ? null : problem });
  };

  useEffect(() => {
    if (!link.copied) return;
    const id = window.setTimeout(() => setLink({ copied: false, problem: null }), 2000);
    return () => window.clearTimeout(id);
  }, [link.copied]);

  return (
    <>
      <p className="mcp-sign-in__text">{waitingLede(name, phase)}</p>
      <div className="mcp-sign-in__wait">
        <StateIcon kind="running" size={14} />
        <span className="mcp-sign-in__wait-text">{waitingLine(phase, host, name)}</span>
        {startedAt !== null && <span className="mcp-sign-in__elapsed">{formatStepElapsed(now - startedAt)}</span>}
      </div>
      <div className="mcp-sign-in__link">
        <Button size="sm" disabled={!linkReady} onClick={() => void withLink(mcpSignInOpen, 'Francois could not open the browser. Copy the link.', false)}>
          Open again
        </Button>
        <Button size="sm" disabled={!linkReady} onClick={() => void withLink(mcpSignInCopyLink, 'Francois could not copy the link.', true)}>
          {link.copied ? 'Copied' : 'Copy link'}
        </Button>
        <span className="mcp-sign-in__link-problem" role="status">
          {link.problem ?? (link.copied && <span className="mcp-sign-in__live">Copied</span>)}
        </span>
      </div>
      <form className="mcp-sign-in__paste" onSubmit={(e) => void finish(e)}>
        <label className="mcp-sign-in__paste-title" htmlFor={fieldId}>
          {pasteTitle(wsl)}
        </label>
        <div className="mcp-sign-in__paste-row">
          <input
            id={fieldId}
            className="settings-input settings-input--mono mcp-sign-in__field"
            value={address}
            onChange={(e) => setAddress(e.target.value)}
            placeholder="http://localhost:…/callback?code=…"
            autoComplete="off"
            spellCheck={false}
            autoFocus
            aria-invalid={error !== null}
            aria-describedby={hintId}
          />
          <Button type="submit" disabled={!signInId} busy={sending}>
            Finish
          </Button>
        </div>
        <span id={hintId} role="status" className={error ? 'mcp-sign-in__hint mcp-sign-in__hint--error' : 'mcp-sign-in__hint'}>
          {error ?? PASTE_HINT}
        </span>
      </form>
      <div className="mcp-sign-in__footer">
        <Button variant="ghost" onClick={onCancel}>
          Cancel sign-in
        </Button>
      </div>
    </>
  );
}
