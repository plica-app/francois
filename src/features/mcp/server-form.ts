// mcp-manager FR-44, FR-46, FR-47, FR-52 to FR-55 — the pure half of screens 83 and 82c: what is typed,
// its checks, and what is sent to the core. The components keep the draft in their own state and
// nowhere else: it may hold secrets (FR-58).
//
// The core checks everything again. The checks here only save a round trip, in the same words.

import type { AppError, McpScope, SessionMeta } from '../../../contract/common';
import type {
  McpAuth,
  McpEditForm,
  McpField,
  McpInputErrorDetail,
  McpManagedServer,
  McpManagerStatus,
  McpOAuthInput,
  McpProbeAddressResult,
  McpServerDefinition,
  McpServerPatch,
  McpTarget,
} from '../../../contract/mcp-manager';
import type { McpRegistryEntry } from '../../../contract/mcp-panel';
import { runtimeCapabilities, runtimeDescriptor } from '../../../contract/multi-provider-seam';

/** What the core puts in place of a hidden part. */
const MASK = '••••';

export const DEFAULT_CALLBACK_PORT = '8080';

// ---------- the draft ----------

export type ServerKind = 'address' | 'command';
export type ServerFormTab = 'catalog' | ServerKind;

/** One header or environment variable. */
export interface ValueRow {
  key: number;
  name: string;
  kind: 'value' | 'variable';
  value: string;
  notSecret: boolean;
  variable: string;
  /** The entry already holds a value for this name: left empty, it stays. */
  stored: boolean;
}

export interface ServerDraft {
  url: string;
  command: string;
  name: string;
  scope: McpScope;
  headers: ValueRow[];
  env: ValueRow[];
  clientId: string;
  clientSecret: string;
  callbackPort: string;
}

let rowKey = 0;
export const newRow = (over: Partial<ValueRow> = {}): ValueRow => ({
  key: ++rowKey,
  name: '',
  kind: 'value',
  value: '',
  notSecret: false,
  variable: '',
  stored: false,
  ...over,
});

export const emptyDraft = (): ServerDraft => ({
  url: '',
  command: '',
  name: '',
  scope: 'local',
  headers: [],
  env: [],
  clientId: '',
  clientSecret: '',
  callbackPort: '',
});

export function draftOf(form: McpEditForm): ServerDraft {
  const rows = (fields: McpEditForm['headers']) =>
    fields.map(({ name, value }) =>
      value.kind === 'variable' ? newRow({ name, kind: 'variable', variable: value.variable, stored: true }) : newRow({ name, stored: true }),
    );
  return {
    ...emptyDraft(),
    url: form.url ?? '',
    command: form.command ?? '',
    name: form.serverId,
    scope: form.scope,
    headers: rows(form.headers),
    env: rows(form.env),
    callbackPort: form.callbackPort?.toString() ?? '',
  };
}

// ---------- the name ----------

/** `https://mcp.linear.app/mcp` → `linear`. Empty when the address suggests nothing. */
export function suggestName(address: string): string {
  let host: string;
  try {
    host = new URL(address.trim()).hostname;
  } catch {
    return '';
  }
  if (host.includes(':') || /^[\d.]+$/.test(host)) return '';
  const labels = host.split('.').filter(Boolean);
  if (labels.length > 1) labels.pop();
  // `example.co.uk`
  if (labels.length > 1 && ['co', 'com', 'org', 'net', 'ac', 'gov'].includes(labels[labels.length - 1])) labels.pop();
  return (labels.pop() ?? '').replace(/[^A-Za-z0-9_-]/g, '-').slice(0, 64);
}

// ---------- the command line ----------

/** The core's own rule (command_line.rs): a backslash is ordinary, except in `\"` inside double quotes. */
export function quotesAreClosed(line: string): boolean {
  let quote: string | null = null;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote === '"' && c === '\\' && line[i + 1] === '"') i++;
    else if (quote) quote = c === quote ? null : quote;
    else if (c === '"' || c === "'") quote = c;
  }
  return quote === null;
}

/** One argument, so that the core reads it back whole. */
export function quoteArgument(word: string): string {
  if (word && !/[\s"']/.test(word)) return word;
  if (!word.includes('"') && !word.endsWith('\\')) return `"${word}"`;
  return word
    .split("'")
    .map((part) => (part ? `'${part}'` : ''))
    .join(`"'"`);
}

// ---------- the catalog ----------

/** What picking a catalog entry fills in. */
export interface CatalogPrefill {
  kind: ServerKind;
  launch: string;
  name: string;
  /** The secrets it asks for: headers for an address, variables for a command. */
  secrets: string[];
}

/** The parameters to ask for before the form: the others are secrets, which are typed in it. */
export const catalogParams = (entry: McpRegistryEntry) => entry.params.filter((p) => !p.secret);

export function prefillOf(entry: McpRegistryEntry, values: Readonly<Record<string, string>>): CatalogPrefill {
  const kind = entry.transport === 'http' ? 'address' : 'command';
  let launch = (kind === 'address' ? entry.urlTemplate : entry.commandTemplate) ?? '';
  for (const { key } of catalogParams(entry)) {
    const value = (values[key] ?? '').trim();
    const written = kind === 'address' ? encodeURIComponent(value) : value && quoteArgument(value);
    launch = launch.split(`{${key}}`).join(written);
  }
  return { kind, launch: launch.trim(), name: entry.name, secrets: entry.params.filter((p) => p.secret).map((p) => p.key) };
}

// ---------- errors, each under its field ----------

export type ServerFormField = McpInputErrorDetail['field'];
export interface FieldError {
  message: string;
  problem: McpInputErrorDetail['problem'];
  item?: string;
}
export type FormErrors = Partial<Record<ServerFormField, FieldError>>;

/** Null: the error is not about a field. */
export function fieldErrorOf(error: AppError): FormErrors | null {
  const detail = error.detail as Partial<McpInputErrorDetail> | undefined;
  if (error.code !== 'INVALID_INPUT' || !detail?.field || !detail.problem) return null;
  return { [detail.field]: { message: error.message, problem: detail.problem, item: detail.item } };
}

export function nameError(name: string, servers: readonly Pick<McpManagedServer, 'id' | 'name'>[]): FieldError | null {
  if (!name) return { problem: 'required', message: 'Give the server a name.' };
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(name)) return { problem: 'invalid', message: 'Use 1 to 64 letters, digits, - or _.' };
  const same = (other: string) => other.toLowerCase() === name.toLowerCase();
  if (servers.some((s) => same(s.id) || same(s.name))) return { problem: 'taken', message: 'A server already has this name.' };
  return null;
}

export function addressError(address: string): FieldError | null {
  const text = address.trim();
  if (!text) return { problem: 'required', message: "Give the server's address." };
  if (text.includes(MASK)) return { problem: 'masked', message: 'Part of this address is hidden. Type it again in full.' };
  const invalid: FieldError = {
    problem: 'invalid',
    message: 'Use an address that starts with https:// or http://, without a user or password.',
  };
  if (/\s/.test(text) || !/^https?:\/\//i.test(text)) return invalid;
  try {
    const url = new URL(text);
    return url.hostname && !url.username && !url.password ? null : invalid;
  } catch {
    return invalid;
  }
}

export function commandError(command: string): FieldError | null {
  if (command.includes(MASK)) return { problem: 'masked', message: 'Part of this command is hidden. Type it again in full.' };
  if (!quotesAreClosed(command)) return { problem: 'invalid', message: 'A quote is not closed.' };
  return /^\s*(""|'')*(\s|$)/.test(command) ? { problem: 'required', message: 'Give the command to run.' } : null;
}

export function portError(port: string): FieldError | null {
  const text = port.trim();
  const fits = /^\d{4,5}$/.test(text) && Number(text) >= 1024 && Number(text) <= 65535;
  return fits ? null : { problem: 'invalid', message: 'Use a port from 1024 to 65535.' };
}

const only = (errors: Record<string, FieldError | null>): FormErrors =>
  Object.fromEntries(Object.entries(errors).filter(([, error]) => error)) as FormErrors;

export function addErrors(kind: ServerKind, draft: ServerDraft, servers: readonly Pick<McpManagedServer, 'id' | 'name'>[]): FormErrors {
  const address = kind === 'address';
  return only({
    url: address ? addressError(draft.url) : null,
    command: address ? null : commandError(draft.command),
    name: nameError(draft.name.trim(), servers),
    callbackPort: address && draft.callbackPort.trim() ? portError(draft.callbackPort) : null,
  });
}

/** Only what was changed: a masked address left alone is not an error. */
export function editErrors(form: McpEditForm, draft: ServerDraft): FormErrors {
  const address = form.transport !== 'stdio';
  const port = draft.callbackPort.trim();
  return only({
    url: address && draft.url.trim() !== form.url ? addressError(draft.url) : null,
    command: !address && draft.command !== form.command ? commandError(draft.command) : null,
    // A port that is there can be changed, not taken out.
    callbackPort: address && (port || form.callbackPort) ? portError(port) : null,
  });
}

/** Window 82c: the ID may stay as it is when one is saved, to change the secret or the port alone. */
export function clientIdErrors(clientId: string, port: string, saved: boolean): FormErrors {
  const missing = !clientId.trim() && !saved;
  return only({ clientId: missing ? { problem: 'required', message: 'Paste the client ID.' } : null, callbackPort: portError(port) });
}

/** What the user gives the OAuth app. Null while the port is not one. */
export const redirectAddress = (port: string): string | null => (portError(port) ? null : `http://localhost:${port.trim()}/callback`);

export const hasErrors = (errors: FormErrors): boolean => Object.keys(errors).length > 0;

// ---------- what is sent ----------

/** A row nobody filled in is not sent. */
export function fieldsOf(rows: readonly ValueRow[]): McpField[] {
  const blank = (r: ValueRow) => !r.stored && !r.name.trim() && !r.value && !r.variable.trim();
  return rows
    .filter((r) => !blank(r))
    .map((r) => {
      const name = r.name.trim();
      if (r.kind === 'variable') return { name, value: { kind: 'variable', variable: r.variable.trim() } };
      if (r.stored && !r.value) return { name, value: { kind: 'keep' } };
      return { name, value: { kind: r.notSecret ? 'plain' : 'secret', value: r.value } };
    });
}

function oauthOf(draft: ServerDraft): McpOAuthInput | undefined {
  const clientId = draft.clientId.trim();
  const clientSecret = draft.clientSecret.trim();
  const port = draft.callbackPort.trim();
  if (!clientId && !clientSecret && !port) return undefined;
  return {
    ...(clientId && { clientId }),
    ...(clientSecret && { clientSecret }),
    ...(port && { callbackPort: Number(port) }),
  };
}

/** Francois does not ask which of the two HTTP transports: the older one's addresses end in `/sse`. */
export function transportOf(address: string): 'http' | 'sse' {
  return /^[^?#]*\/sse\/?([?#]|$)/i.test(address.trim()) ? 'sse' : 'http';
}

export function definitionOf(kind: ServerKind, draft: ServerDraft): McpServerDefinition {
  if (kind === 'command') return { transport: 'stdio', command: draft.command.trim(), env: fieldsOf(draft.env) };
  const url = draft.url.trim();
  const oauth = oauthOf(draft);
  return { transport: transportOf(url), url, headers: fieldsOf(draft.headers), ...(oauth && { oauth }) };
}

/** FR-50: a field left alone is not sent. An empty patch: nothing to save. */
export function patchOf(form: McpEditForm, draft: ServerDraft): McpServerPatch {
  const before = draftOf(form);
  const changed = (a: readonly ValueRow[], b: readonly ValueRow[]) => JSON.stringify(fieldsOf(a)) !== JSON.stringify(fieldsOf(b));
  const patch: McpServerPatch = {};
  if (form.transport === 'stdio') {
    if (draft.command !== before.command) patch.command = draft.command.trim();
    if (changed(before.env, draft.env)) patch.env = fieldsOf(draft.env);
    return patch;
  }
  if (draft.url.trim() !== before.url) patch.url = draft.url.trim();
  if (changed(before.headers, draft.headers)) patch.headers = fieldsOf(draft.headers);
  const samePort = draft.callbackPort.trim() === before.callbackPort;
  const oauth = oauthOf(samePort ? { ...draft, callbackPort: '' } : draft);
  if (oauth) patch.oauth = oauth;
  return patch;
}

// ---------- the sign-in ahead (FR-53, FR-55) ----------

/** With an `Authorization` header Claude Code offers no sign-in. */
export const hasAuthorization = (rows: readonly ValueRow[]): boolean => rows.some((r) => r.name.trim().toLowerCase() === 'authorization');

export interface SignInAheadFacts {
  draft: ServerDraft;
  probe: McpProbeAddressResult['signIn'] | undefined;
  /** False while Francois only reads the config files: no sign-in can start. */
  canSignIn: boolean;
}

/** *Add and sign in* rather than *Add server*. */
export const addAsksSignIn = ({ draft, probe, canSignIn }: SignInAheadFacts): boolean =>
  canSignIn && probe === 'required' && !hasAuthorization(draft.headers);

export interface EditSignIn {
  /** *You will have to sign in again.* */
  lost: boolean;
  /** *Save and sign in* rather than *Save*. */
  offer: boolean;
}

const NOT_STARTED: McpManagerStatus[] = ['off', 'needsApproval', 'refused'];

export function editSignIn(
  patch: McpServerPatch,
  server: { auth: McpAuth; status: McpManagerStatus } | undefined,
  { draft, probe, canSignIn }: SignInAheadFacts,
): EditSignIn {
  // Storing a client secret goes through `claude mcp remove`, which erases the sign-in too.
  const erases = patch.url !== undefined || patch.headers !== undefined || patch.oauth?.clientSecret !== undefined;
  const lost = erases && server?.auth === 'signedIn' && !hasAuthorization(draft.headers);
  const asked = patch.url !== undefined && addAsksSignIn({ draft, probe, canSignIn });
  return { lost, offer: canSignIn && (lost || asked) && !(server && NOT_STARTED.includes(server.status)) };
}

// ---------- words ----------

export interface ScopeOption {
  scope: McpScope;
  title: string;
  detail: string;
}

export function scopeOptions(projectName: string | null): ScopeOption[] {
  const here = projectName ?? 'this folder';
  return [
    { scope: 'local', title: `Only me, in ${here}`, detail: 'Kept in your Claude config' },
    {
      scope: 'project',
      title: projectName ? `Everyone on ${projectName}` : 'Everyone who has this folder',
      detail: 'Written to .mcp.json, each person signs in for themselves',
    },
    { scope: 'user', title: 'Only me, in every project', detail: 'Kept in your Claude config' },
  ];
}

/** The variable to propose: `GITHUB_TOKEN` for itself, `LINEAR_X_API_KEY` for a header. */
export function suggestVariable(kind: ServerKind, serverName: string, name: string): string {
  const words = kind === 'address' ? `${serverName} ${name}` : name;
  const text = words.trim().replace(/[^A-Za-z0-9]+/g, '_').replace(/^_+|_+$/g, '');
  const upper = kind === 'address' ? text.toUpperCase() : text;
  return /^\d/.test(upper) ? `_${upper}` : upper;
}

// ---------- from a session (FR-55) ----------

/** Whether the MCP manager works for this session: until MC-11, only where the servers are Claude Code's. */
export const managesClaudeMcp = ({ agentRuntime }: Pick<SessionMeta, 'agentRuntime'>): boolean =>
  runtimeCapabilities(agentRuntime).mcp.available && !runtimeDescriptor(agentRuntime).nativeMcpAuth;

/** The session's project and account; a session without a project is its own target. */
export function sessionFormTarget(session: Pick<SessionMeta, 'id' | 'accountId'>, project: { id: string } | undefined): McpTarget {
  return project
    ? { kind: 'project', projectId: project.id, accountId: session.accountId }
    : { kind: 'session', sessionId: session.id };
}
