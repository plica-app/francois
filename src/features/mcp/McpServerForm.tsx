// Screen 83, add or edit a server (mcp-manager FR-46, FR-47, FR-52 to FR-55; Figma 499:63295, light
// 499:64846). None of its props is tied to Settings: the session's MCP tab opens it too.
//
// What is typed, secrets included, lives in this component's state and nowhere else (FR-58). It goes to
// the core once, and is gone with the window.

import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import type { AppError } from '../../../contract/common';
import type { McpEditForm, McpProbeAddressResult, McpTarget } from '../../../contract/mcp-manager';
import { useMounted } from '../../lib/hooks/useMounted';
import { mcpAddServer, mcpEditForm, mcpProbeAddress, mcpUpdateServer } from '../../lib/mcp-api';
import { snapshotOf, useMcpManagerStore } from '../../lib/mcpManagerStore';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import { LoaderCaret } from '../../ui/Loaders';
import { Modal } from '../../ui/Modal';
import { Radio } from '../../ui/Radio';
import { StateIcon } from '../../ui/StateIcon';
import { Tab, TabGroup } from '../../ui/Tab';
import CatalogTab from './CatalogTab';
import FormField from './FormField';
import {
  addAsksSignIn,
  addErrors,
  addressError,
  definitionOf,
  draftOf,
  editErrors,
  editSignIn,
  emptyDraft,
  fieldErrorOf,
  hasErrors,
  nameError,
  newRow,
  patchOf,
  scopeOptions,
  suggestName,
  transportOf,
  type CatalogPrefill,
  type FieldError,
  type FormErrors,
  type ServerDraft,
  type ServerFormTab,
  type ServerKind,
} from './server-form';
import { useOpener } from './useOpener';
import ValueRows from './ValueRows';
import './server-form.css';

export type McpServerFormMode = { kind: 'add' } | { kind: 'edit'; serverId: string };

export interface McpServerFormProps {
  target: McpTarget;
  /** For "Only me, in `<project>`"; null for a session without a project. */
  projectName: string | null;
  mode: McpServerFormMode;
  onClose: () => void;
  /** Added or saved, and a sign-in comes next: the caller starts it and opens window 82 in this one's place. */
  onSignIn: (serverId: string, serverName: string) => void;
}

const TABS: { id: ServerFormTab; label: string }[] = [
  { id: 'catalog', label: 'Catalog' },
  { id: 'address', label: 'Address' },
  { id: 'command', label: 'Command' },
];

const UNREACHABLE: AppError = { code: 'INTERNAL', message: 'Could not reach the core' };
const unreachable = () => ({ ok: false as const, error: UNREACHABLE });

type Probe = McpProbeAddressResult['signIn'];

export default function McpServerForm({ target, projectName, mode, onClose, onSignIn }: McpServerFormProps): JSX.Element {
  const snapshot = useMcpManagerStore((s) => snapshotOf(s, target));
  const editing = mode.kind === 'edit';
  const editedId = editing ? mode.serverId : null;
  const server = snapshot?.servers.find((s) => s.id === editedId);

  const [tab, setTab] = useState<ServerFormTab>('address');
  const [stored, setStored] = useState<McpEditForm | null>(null);
  const [draft, setDraft] = useState<ServerDraft>(emptyDraft);
  /** The name follows the address until it is typed. */
  const [nameTyped, setNameTyped] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  const [errors, setErrors] = useState<FormErrors>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [probes, setProbes] = useState<Record<string, Probe>>({});
  const asked = useRef(new Map<string, Promise<Probe>>());
  /** Bumped by a refused submit: the focus then goes to the first field at fault. */
  const [refusals, setRefusals] = useState(0);
  const form = useRef<HTMLFormElement>(null);
  const submitButton = useRef<HTMLSpanElement>(null);
  const giveBackFocus = useOpener();
  const mounted = useMounted();
  const titleId = useId();
  const scopeId = useId();

  const kind: ServerKind = stored ? (stored.transport === 'stdio' ? 'command' : 'address') : tab === 'command' ? 'command' : 'address';
  const address = draft.url.trim();
  const facts = { draft, probe: probes[address], canSignIn: snapshot?.source !== 'files' };
  const patch = stored ? patchOf(stored, draft) : null;
  const edit = patch && editSignIn(patch, server, facts);
  const signsIn = edit ? edit.offer : kind === 'address' && addAsksSignIn(facts);

  // ---------- opening it on a server ----------

  useEffect(() => {
    if (editedId === null) return;
    void mcpEditForm({ target, serverId: editedId })
      .catch(unreachable)
      .then((res) => {
        if (!mounted.current) return;
        if (!res.ok) return setFailure(res.error.message);
        setStored(res.data);
        setDraft(draftOf(res.data));
        setAdvanced(res.data.headers.length + res.data.env.length > 0);
      });
    // `target` is a new object on each render of the page, and the window is for one server.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editedId]);

  useEffect(() => {
    if (refusals > 0) form.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
  }, [refusals]);

  // ---------- typing ----------

  const change = (over: Partial<ServerDraft>, ...fields: (keyof FormErrors)[]) => {
    setDraft((d) => ({ ...d, ...over }));
    setFailure(null);
    if (fields.some((f) => errors[f])) setErrors((e) => Object.fromEntries(Object.entries(e).filter(([f]) => !fields.includes(f as keyof FormErrors))));
  };
  const flag = (field: 'url' | 'name', error: FieldError | null) => {
    if (error) setErrors((e) => ({ ...e, [field]: error }));
  };

  /** One request per address (FR-53), whoever asks. */
  const probe = (url: string): Promise<Probe> => {
    const known = asked.current.get(url);
    if (known) return known;
    const answer = mcpProbeAddress({ target, url }).then(
      (res): Probe => (res.ok ? res.data.signIn : 'unknown'),
      (): Probe => 'unknown',
    );
    asked.current.set(url, answer);
    void answer.then((signIn) => {
      if (mounted.current) setProbes((p) => ({ ...p, [url]: signIn }));
    });
    return answer;
  };
  const addressLeft = () => {
    if (!address || address === stored?.url) return;
    const error = addressError(address);
    flag('url', error);
    if (!error) void probe(address);
  };

  const pick = (prefill: CatalogPrefill) => {
    const secrets = prefill.secrets.map((name) => newRow({ name }));
    const command = prefill.kind === 'command';
    setDraft((d) => ({
      ...d,
      ...(command ? { command: prefill.launch, env: secrets } : { url: prefill.launch, headers: secrets }),
      name: prefill.name,
    }));
    setNameTyped(true);
    setAdvanced(secrets.length > 0);
    setErrors({});
    setFailure(null);
    setTab(prefill.kind);
    if (!command && !addressError(prefill.launch)) void probe(prefill.launch);
  };

  // ---------- sending ----------

  const refuse = (next: FormErrors) => {
    setErrors(next);
    if (next.headers || next.env || next.clientId || next.clientSecret || next.callbackPort) setAdvanced(true);
    setRefusals((n) => n + 1);
  };
  const failed = (error: AppError) => {
    setBusy(false);
    const under = fieldErrorOf(error);
    if (under) refuse(under);
    else setFailure(error.message);
  };

  const add = async () => {
    const wrong = addErrors(kind, draft, snapshot?.servers ?? []);
    if (hasErrors(wrong)) return refuse(wrong);
    setBusy(true);
    // The browser never opens unannounced: if the address asks for a sign-in after all, the note and
    // the button say so first, and the user presses again.
    if (kind === 'address' && !signsIn) {
      const signIn = await probe(address);
      if (!mounted.current) return;
      if (addAsksSignIn({ ...facts, probe: signIn })) {
        setBusy(false);
        window.setTimeout(() => submitButton.current?.querySelector('button')?.focus(), 0);
        return;
      }
    }
    const name = draft.name.trim();
    const res = await mcpAddServer({ target, name, scope: draft.scope, definition: definitionOf(kind, draft) }).catch(unreachable);
    if (!mounted.current) return;
    if (!res.ok) return failed(res.error);
    if (!signsIn) return onClose();
    giveBackFocus();
    onSignIn(res.data.serverId, name);
  };

  const save = async (form: McpEditForm) => {
    const wrong = editErrors(form, draft);
    if (hasErrors(wrong)) return refuse(wrong);
    const changes = patchOf(form, draft);
    if (Object.keys(changes).length === 0) return onClose();
    setBusy(true);
    const res = await mcpUpdateServer({ target, serverId: form.serverId, patch: changes }).catch(unreachable);
    if (!mounted.current) return;
    if (!res.ok) return failed(res.error);
    if (!signsIn || !res.data.signInLost) return onClose();
    giveBackFocus();
    onSignIn(form.serverId, server?.name ?? form.serverId);
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (busy || (!stored && (editing || tab === 'catalog'))) return;
    setFailure(null);
    setErrors({});
    void (stored ? save(stored) : add());
  };

  // ---------- render ----------

  const scopes = scopeOptions(projectName);
  const keepPrivate = editing ? null : { label: scopes[0].title, choose: () => change({ scope: 'local' }, 'url', 'command', 'headers', 'env') };
  const wayOut = (error: FieldError | undefined) =>
    error?.problem === 'secretInProject' &&
    keepPrivate && (
      <Button size="sm" className="mcp-form__way-out" onClick={keepPrivate.choose}>
        {keepPrivate.label}
      </Button>
    );
  const title = editing ? `Edit ${server?.name ?? editedId}` : 'Add an MCP server';
  const ready = editing ? stored !== null : tab !== 'catalog';
  const masked = stored?.masked ? 'Part of it is hidden. To change it, type it again in full.' : undefined;
  const advancedLabel = kind === 'address' ? 'Headers, client ID and callback port' : 'Environment variables';

  return (
    // A click outside does not close it: it would lose what was typed.
    <Modal width={600} className="mcp-form" closeOnEscape ariaLabelledBy={titleId} onClose={onClose}>
      <form ref={form} className="mcp-form__body" noValidate onSubmit={submit}>
        <div className="mcp-form__head">
          <h2 id={titleId} className="mcp-form__title">
            {title}
          </h2>
          <IconButton size={24} title="Close" onClick={onClose}>
            <Icon name="x" size={15} />
          </IconButton>
        </div>

        {!editing && (
          <TabGroup className="mcp-form__tabs" label="How to add it">
            {TABS.map((t) => (
              <Tab
                key={t.id}
                selected={tab === t.id}
                disabled={busy}
                onSelect={() => {
                  setTab(t.id);
                  setErrors({});
                  setFailure(null);
                }}
              >
                {t.label}
              </Tab>
            ))}
          </TabGroup>
        )}

        {editing && !stored && !failure && <LoaderCaret label="Reading this server" />}
        {!editing && tab === 'catalog' && <CatalogTab onPick={pick} />}

        {ready && (
          <>
            {kind === 'address' ? (
              <FormField
                key="url"
                label="Address"
                mono
                autoFocus
                placeholder="https://"
                value={draft.url}
                error={errors.url?.message}
                hint={masked ?? (!editing && transportOf(address) === 'sse' ? 'Added with the older SSE transport, as its address ends in /sse.' : undefined)}
                onChange={(url) => change(nameTyped || editing ? { url } : { url, name: suggestName(url) }, 'url', ...(nameTyped ? [] : ['name' as const]))}
                onBlur={addressLeft}
              >
                {wayOut(errors.url)}
              </FormField>
            ) : (
              <FormField
                key="command"
                label="Command"
                mono
                autoFocus
                placeholder="npx -y @scope/server"
                value={draft.command}
                error={errors.command?.message}
                hint={masked}
                onChange={(command) => change({ command }, 'command')}
              >
                {wayOut(errors.command)}
              </FormField>
            )}

            {editing ? (
              <div className="mcp-form__field">
                <span className="mcp-form__label">Name and who gets it</span>
                <span className="mcp-form__fixed">
                  {server?.name ?? editedId} · {scopes.find((s) => s.scope === draft.scope)?.title}
                </span>
                <span className="mcp-form__hint">To change these, remove it and add it again.</span>
              </div>
            ) : (
              <>
                <FormField
                  label="Name"
                  value={draft.name}
                  error={errors.name?.message}
                  onChange={(name) => {
                    setNameTyped(name !== '');
                    change({ name }, 'name');
                  }}
                  onBlur={() => draft.name.trim() && flag('name', nameError(draft.name.trim(), snapshot?.servers ?? []))}
                />
                <div className="mcp-form__field">
                  <span id={scopeId} className="mcp-form__label">
                    Who gets it
                  </span>
                  <div className="mcp-form__box" role="radiogroup" aria-labelledby={scopeId}>
                    {scopes.map((s) => {
                      const on = draft.scope === s.scope;
                      return (
                        <label key={s.scope} className={on ? 'mcp-form__option mcp-form__option--on' : 'mcp-form__option'}>
                          <input
                            type="radio"
                            className="mcp-form__radio"
                            name={scopeId}
                            checked={on}
                            // A refusal of the shared file says nothing about another scope.
                            onChange={() => change({ scope: s.scope }, 'url', 'command', 'headers', 'env')}
                          />
                          <Radio on={on} />
                          <span className="mcp-form__option-title">{s.title}</span>
                          <span className="mcp-form__option-detail">{s.detail}</span>
                        </label>
                      );
                    })}
                  </div>
                </div>
              </>
            )}

            <button type="button" className="mcp-form__fold" aria-expanded={advanced} onClick={() => setAdvanced((open) => !open)}>
              <Icon name={advanced ? 'chevron-down' : 'chevron-right'} size={12} />
              {advancedLabel}
            </button>
            {advanced && (
              <div className="mcp-form__advanced">
                <ValueRows
                  key={kind}
                  kind={kind}
                  rows={kind === 'address' ? draft.headers : draft.env}
                  onChange={(rows) => (kind === 'address' ? change({ headers: rows }, 'headers') : change({ env: rows }, 'env'))}
                  error={kind === 'address' ? errors.headers : errors.env}
                  scope={draft.scope}
                  serverName={draft.name}
                  keepPrivate={keepPrivate}
                />
                {kind === 'address' && (
                  <>
                    <FormField
                      label="Client ID"
                      mono
                      value={draft.clientId}
                      placeholder={stored?.hasClientId ? 'Saved. Leave empty to keep it.' : 'Only if the server asks for one'}
                      error={errors.clientId?.message}
                      hint={draft.scope === 'project' ? 'Written to .mcp.json. The client secret stays with your Claude account.' : undefined}
                      onChange={(clientId) => change({ clientId }, 'clientId')}
                    />
                    <FormField
                      label="Client secret, if it has one"
                      mono
                      secret
                      value={draft.clientSecret}
                      placeholder="Stored by Claude Code"
                      error={errors.clientSecret?.message}
                      onChange={(clientSecret) => change({ clientSecret }, 'clientSecret', 'clientId')}
                    />
                    <FormField
                      label="Callback port"
                      mono
                      inputMode="numeric"
                      value={draft.callbackPort}
                      placeholder="Chosen by Claude Code"
                      error={errors.callbackPort?.message}
                      onChange={(callbackPort) => change({ callbackPort }, 'callbackPort')}
                    />
                  </>
                )}
              </div>
            )}
          </>
        )}

        {/* One region for the window's life, so that the note is read out when it comes. */}
        <div className="mcp-form__live" role="status">
          {ready && (signsIn || edit?.lost) && (
            <div className="mcp-form__note">
              <StateIcon kind="approval" size={14} />
              <span>
                {edit?.lost ? 'You will have to sign in again.' : 'This server asks you to sign in.'}
                {signsIn && ' Your browser opens next.'}
              </span>
            </div>
          )}
        </div>
        {failure && (
          <p className="mcp-form__failure" role="alert">
            {failure}
          </p>
        )}
        {(ready || editing) && (
          <div className="mcp-form__footer">
            <Button variant="ghost" onClick={onClose}>
              Cancel
            </Button>
            {ready && (
              <span ref={submitButton}>
                <Button type="submit" variant="primary" busy={busy}>
                  {editing ? (signsIn ? 'Save and sign in' : 'Save') : signsIn ? 'Add and sign in' : 'Add server'}
                </Button>
              </span>
            )}
          </div>
        )}
      </form>
    </Modal>
  );
}
