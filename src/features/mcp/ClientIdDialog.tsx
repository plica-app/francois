// Window 82c, a server that needs a client ID (mcp-manager FR-44; Figma 499:64224, light 499:65174).
// The secret lives in this component's state only, and goes to the core once.

import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import type { AppError } from '../../../contract/common';
import type { McpEditForm, McpTarget } from '../../../contract/mcp-manager';
import { useMounted } from '../../lib/hooks/useMounted';
import { mcpEditForm, mcpUpdateServer } from '../../lib/mcp-api';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import { Modal } from '../../ui/Modal';
import FormField from './FormField';
import { clientIdErrors, DEFAULT_CALLBACK_PORT, fieldErrorOf, hasErrors, redirectAddress, type FormErrors } from './server-form';
import { useOpener } from './useOpener';
import './server-form.css';

export interface ClientIdDialogProps {
  target: McpTarget;
  serverId: string;
  serverName: string;
  onClose: () => void;
  /** The client ID is saved: the caller starts the sign-in and opens window 82 in this one's place. */
  onSignIn: (serverId: string, serverName: string) => void;
}

const UNREACHABLE: AppError = { code: 'INTERNAL', message: 'Could not reach the core' };
const unreachable = () => ({ ok: false as const, error: UNREACHABLE });

export default function ClientIdDialog({ target, serverId, serverName, onClose, onSignIn }: ClientIdDialogProps): JSX.Element {
  const [stored, setStored] = useState<McpEditForm | null>(null);
  const [clientId, setClientId] = useState('');
  const [clientSecret, setClientSecret] = useState('');
  /** Null until it is typed: the port already saved then shows. */
  const [typedPort, setTypedPort] = useState<string | null>(null);
  const [errors, setErrors] = useState<FormErrors>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [refusals, setRefusals] = useState(0);
  const form = useRef<HTMLFormElement>(null);
  const giveBackFocus = useOpener();
  const mounted = useMounted();
  const titleId = useId();
  const port = typedPort ?? stored?.callbackPort?.toString() ?? DEFAULT_CALLBACK_PORT;

  // Its scope and its port. Without them the window still works, so a failure is not shown.
  useEffect(() => {
    void mcpEditForm({ target, serverId }).then(
      (res) => mounted.current && res.ok && setStored(res.data),
      () => undefined,
    );
    // `target` is a new object on each render of the page, and the window is for one server.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [serverId]);

  useEffect(() => {
    if (refusals > 0) form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [refusals]);

  const refuse = (next: FormErrors) => {
    setErrors(next);
    setRefusals((n) => n + 1);
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setFailure(null);
    const wrong = clientIdErrors(clientId, port, stored?.hasClientId ?? false);
    setErrors(wrong);
    if (hasErrors(wrong)) return refuse(wrong);
    setBusy(true);
    const oauth = {
      ...(clientId.trim() && { clientId: clientId.trim() }),
      ...(clientSecret.trim() && { clientSecret: clientSecret.trim() }),
      callbackPort: Number(port.trim()),
    };
    const res = await mcpUpdateServer({ target, serverId, patch: { oauth } }).catch(unreachable);
    if (!mounted.current) return;
    if (res.ok) {
      giveBackFocus();
      return onSignIn(serverId, serverName);
    }
    setBusy(false);
    const under = fieldErrorOf(res.error);
    if (under) refuse(under);
    else setFailure(res.error.message);
  };

  const redirect = redirectAddress(port);
  return (
    <Modal width={460} align="center" className="mcp-form" closeOnEscape ariaLabelledBy={titleId} onClose={onClose}>
      <form ref={form} className="mcp-form__body mcp-form__body--tight" noValidate onSubmit={(e) => void submit(e)}>
        <div className="mcp-form__head">
          <h2 id={titleId} className="mcp-form__title">
            {serverName} needs a client ID
          </h2>
          <IconButton size={24} title="Close" onClick={onClose}>
            <Icon name="x" size={15} />
          </IconButton>
        </div>
        <p className="mcp-form__text">This server does not register apps by itself. Create an OAuth app there, then paste its details.</p>
        <FormField
          label="Client ID"
          mono
          autoFocus
          value={clientId}
          placeholder={stored?.hasClientId ? 'Saved. Leave empty to keep it.' : 'Paste the client ID'}
          error={errors.clientId?.message}
          hint={stored?.scope === 'project' ? 'Written to .mcp.json. The client secret stays with your Claude account.' : undefined}
          onChange={setClientId}
        />
        <FormField
          label="Client secret, if it has one"
          mono
          secret
          value={clientSecret}
          placeholder="Stored by Claude Code"
          error={errors.clientSecret?.message}
          onChange={setClientSecret}
        />
        <FormField
          label="Callback port"
          mono
          inputMode="numeric"
          value={port}
          error={errors.callbackPort?.message}
          hint={
            redirect && (
              <>
                Redirect address to give the app: <code className="mcp-form__code">{redirect}</code>
              </>
            )
          }
          onChange={setTypedPort}
        />
        {failure && (
          <p className="mcp-form__failure" role="alert">
            {failure}
          </p>
        )}
        <div className="mcp-form__footer">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" variant="primary" busy={busy}>
            Save and sign in
          </Button>
        </div>
      </form>
    </Modal>
  );
}
