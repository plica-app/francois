// The demo half of screens 83 and 82c (mcp-manager): the catalog, the probe of an address, and adding or
// editing a server, with the refusals of the core. No top-level call: see demo.ts.
//
// An address on a host that starts with `mcp.` asks for a sign-in. How that sign-in then ends depends on
// the server's name: see mcp-manager-fixtures.ts.

import type {
  McpAddServerInput,
  McpEditForm,
  McpField,
  McpInputErrorDetail,
  McpManagedServer,
  McpServerDefinition,
  McpServerInput,
  McpStoredField,
  McpUpdateServerInput,
} from '../../contract/mcp-manager';
import type { McpRegistryEntry } from '../../contract/mcp-panel';

type Entry = Omit<McpManagedServer, 'actions' | 'name'> & { name?: string };

const CATALOG: McpRegistryEntry[] = [
  {
    name: 'filesystem',
    description: 'Local filesystem access',
    transport: 'stdio',
    commandTemplate: 'npx -y @modelcontextprotocol/server-filesystem {path}',
    params: [{ key: 'path', label: 'Root directory', required: true }],
  },
  {
    name: 'github',
    description: 'GitHub repos, issues, PRs',
    transport: 'stdio',
    commandTemplate: 'npx -y @modelcontextprotocol/server-github',
    params: [{ key: 'GITHUB_PERSONAL_ACCESS_TOKEN', label: 'GitHub token', required: true, secret: true }],
  },
  { name: 'fetch', description: 'Fetch and read web pages', transport: 'stdio', commandTemplate: 'uvx mcp-server-fetch', params: [] },
];

const ok = <T>(data: T) => ({ ok: true, data });
const refuse = (field: McpInputErrorDetail['field'], problem: McpInputErrorDetail['problem'], message: string, item?: string) => ({
  ok: false,
  error: { code: 'INVALID_INPUT', message, detail: { field, problem, item } },
});

const hostOf = (url: string) => new URL(url).host;
const asksSignIn = (url: string) => hostOf(url).startsWith('mcp.');

function refusedField(field: 'headers' | 'env', fields: McpField[], shared: boolean) {
  for (const { name, value } of fields) {
    if (!name) return refuse(field, 'required', 'Give every value a name.');
    if (shared && value.kind === 'secret')
      return refuse(field, 'secretInProject', 'This looks like a secret, and .mcp.json is shared. Use a variable, or keep the server to yourself.', name);
    if (value.kind === 'secret' && !value.value.trim()) return refuse(field, 'required', 'Type a value.', name);
  }
  return null;
}

const storedFields = (fields: McpField[], before: McpStoredField[] = []): McpStoredField[] =>
  fields.map(({ name, value }) => {
    if (value.kind === 'variable') return { name, value };
    return (value.kind === 'keep' && before.find((f) => f.name === name)) || { name, value: { kind: 'stored' } };
  });

/** What each added or edited server's form was, by context and server: names only, as the core answers. */
const forms = new Map<string, McpEditForm>();

function formOf(contextId: string, server: Entry): McpEditForm {
  const known = forms.get(`${contextId} ${server.id}`);
  if (known) return known;
  const launch = server.launch ?? '';
  const stdio = server.transport === 'stdio';
  return {
    serverId: server.id,
    scope: server.scope as McpEditForm['scope'],
    transport: stdio ? 'stdio' : 'http',
    ...(stdio ? { command: launch } : { url: launch }),
    masked: false,
    headers: stdio ? [] : [{ name: 'X-Team', value: { kind: 'stored' } }],
    env: stdio ? [{ name: 'API_KEY', value: { kind: 'stored' } }] : [],
    hasClientId: false,
  };
}

export interface DemoMcpContext {
  id: string;
  servers: Entry[];
}

/** `undefined` = not ours. `publish` sends the new list. */
export function routeMcpForm(cmd: string, input: Record<string, unknown>, here: () => DemoMcpContext, publish: () => void): unknown {
  switch (cmd) {
    case 'mcp_registry':
      return ok(CATALOG);
    case 'mcp_probe_address':
      return new Promise((done) => setTimeout(() => done(ok({ signIn: asksSignIn(String(input.url)) ? 'required' : 'notRequired' })), 400));
    case 'mcp_add_server': {
      const { name, scope, definition: typed } = input as unknown as McpAddServerInput;
      const c = here();
      const refused = typed.transport === 'stdio' ? refusedField('env', typed.env, scope === 'project') : refusedField('headers', typed.headers, scope === 'project');
      if (refused) return refused;
      if (c.servers.some((s) => (s.name ?? s.id).toLowerCase() === name.toLowerCase())) return refuse('name', 'taken', 'A server already has this name.');
      forms.set(`${c.id} ${name}`, {
        serverId: name,
        scope,
        transport: typed.transport,
        ...(typed.transport === 'stdio' ? { command: typed.command } : { url: typed.url }),
        masked: false,
        headers: typed.transport === 'stdio' ? [] : storedFields(typed.headers),
        env: typed.transport === 'stdio' ? storedFields(typed.env) : [],
        hasClientId: typed.transport !== 'stdio' && !!typed.oauth?.clientId,
        callbackPort: typed.transport === 'stdio' ? undefined : typed.oauth?.callbackPort,
      });
      c.servers = [...c.servers, { id: name, scope, ...started(typed) }];
      publish();
      return ok({ serverId: name });
    }
    case 'mcp_edit_form': {
      const c = here();
      const server = c.servers.find((s) => s.id === (input as unknown as McpServerInput).serverId);
      return server ? ok(formOf(c.id, server)) : { ok: false, error: { code: 'MCP_ERROR', message: 'This MCP server is no longer in the list.', detail: { reason: 'serverNotFound' } } };
    }
    case 'mcp_update_server': {
      const { serverId, patch } = input as unknown as McpUpdateServerInput;
      const c = here();
      const server = c.servers.find((s) => s.id === serverId);
      if (!server) return undefined;
      const form = formOf(c.id, server);
      const shared = server.scope === 'project';
      const refused = refusedField('headers', patch.headers ?? [], shared) ?? refusedField('env', patch.env ?? [], shared);
      if (refused) return refused;
      const next: McpEditForm = {
        ...form,
        url: patch.url ?? form.url,
        command: patch.command ?? form.command,
        headers: patch.headers ? storedFields(patch.headers, form.headers) : form.headers,
        env: patch.env ? storedFields(patch.env, form.env) : form.env,
        hasClientId: form.hasClientId || !!patch.oauth?.clientId,
        callbackPort: patch.oauth?.callbackPort ?? form.callbackPort,
      };
      forms.set(`${c.id} ${serverId}`, next);
      const signInLost = patch.url !== undefined || patch.headers !== undefined || !!patch.oauth?.clientSecret;
      const signedOut = (signInLost && server.auth === 'signedIn') || server.status === 'needsClientId';
      c.servers = c.servers.map((s) =>
        s.id === serverId
          ? { ...s, launch: next.url ?? next.command ?? null, ...(next.url && { host: hostOf(next.url) }), ...(signedOut && { status: 'needsSignIn', auth: 'signedOut', toolCount: undefined }) }
          : s,
      );
      publish();
      return ok({ signInLost });
    }
    default:
      return undefined;
  }
}

function started(typed: McpServerDefinition): Pick<Entry, 'transport' | 'launch' | 'host' | 'status' | 'auth' | 'toolCount'> {
  if (typed.transport === 'stdio') return { transport: 'stdio', launch: typed.command, status: 'connected', auth: 'none', toolCount: 9 };
  const { transport, url } = typed;
  const place = { transport, launch: url, host: hostOf(url) };
  return asksSignIn(url) ? { ...place, status: 'needsSignIn', auth: 'signedOut' } : { ...place, status: 'connected', auth: 'unknown', toolCount: 9 };
}
