// The demo's MCP servers (mcp-manager screens 80 and 82), with the behaviour of the core: a watch, a
// sign-in that ends by itself, and the events that say so. No top-level call: see demo.ts.
//
// A sign-in waits ANSWER_MS, then ends the way its server's name says:
//   linear connects · figma is refused (82a) · canva times out (82b) · slack needs a client ID (82c)
// notion waits until it is cancelled. An address pasted with a `code=` connects any of them.
//
// chrome (orbit, Personal) comes from a plugin of another name and has 64 tools; redis is declared by the
// .mcp.json of a parent folder.
//
// orbit has the mock's eight servers; infra an old CLI, so the files; ledger nothing yet.

import type {
  McpActions,
  McpEvent,
  McpManagedServer,
  McpNotice,
  McpSignIn,
  McpSignInEndReason,
  McpSnapshot,
  McpTarget,
  McpTool,
} from '../../contract/mcp-manager';
import { routeMcpForm } from './mcp-form-fixtures';

const ANSWER_MS = 9_000;
const SIGN_IN_MS = 5 * 60_000;
const OPENING_MS = 900;

const NO_ACTIONS: McpActions = { signIn: false, signOut: false, toggle: false, reconnect: false, edit: false, remove: false, decide: false };

type Entry = Omit<McpManagedServer, 'actions' | 'name'> & { name?: string };

const plugin = (name: string, host: string, over: Partial<Entry>): Entry => ({
  id: `plugin:${name}:${name}`,
  name,
  pluginName: name,
  scope: 'plugin',
  transport: 'http',
  launch: `https://${host}/mcp`,
  host,
  status: 'needsSignIn',
  auth: 'signedOut',
  ...over,
});

const ORBIT = (): Entry[] => [
  plugin('linear', 'mcp.linear.app', {}),
  plugin('figma', 'mcp.figma.com', { auth: 'expired' }),
  plugin('notion', 'mcp.notion.com', {}),
  { id: 'sentry', scope: 'project', transport: 'http', launch: 'https://mcp.sentry.dev/mcp', host: 'mcp.sentry.dev', status: 'connected', auth: 'signedIn', toolCount: 14 },
  { id: 'serena', scope: 'user', transport: 'stdio', launch: 'uvx serena start-mcp-server', status: 'connected', auth: 'none', toolCount: 24 },
  { id: 'postgres', scope: 'project', transport: 'stdio', launch: 'npx @mcp/postgres $DATABASE_URL', status: 'connected', auth: 'none', toolCount: 6 },
  { id: 'jira', scope: 'project', transport: 'http', launch: 'https://mcp.atlassian.com/v1/mcp', host: 'mcp.atlassian.com', status: 'failed', errorMessage: 'Handshake timed out after 10 s', auth: 'unknown' },
  { id: 'github', scope: 'user', transport: 'http', launch: 'https://api.githubcopilot.com/mcp', host: 'api.githubcopilot.com', status: 'off', auth: 'unknown' },
];

/** orbit under the other account: the states the mock's table does not show. */
const ORBIT_PERSONAL = (): Entry[] => [
  ...ORBIT().slice(0, 5),
  plugin('canva', 'mcp.canva.com', {}),
  { id: 'plugin:devtools:chrome', name: 'chrome', pluginName: 'devtools', scope: 'plugin', transport: 'stdio', launch: 'npx chrome-devtools-mcp@latest', status: 'connected', auth: 'none', toolCount: 64 },
  { id: 'slack', scope: 'user', transport: 'http', launch: 'https://mcp.slack.com/mcp', host: 'mcp.slack.com', status: 'needsSignIn', auth: 'signedOut' },
  { id: 'datadog', scope: 'local', transport: 'http', launch: 'https://mcp.datadoghq.com/api/unstable/mcp-server/mcp', host: 'mcp.datadoghq.com', status: 'needsClientId', auth: 'signedOut' },
  { id: 'playwright', scope: 'project', transport: 'stdio', launch: 'npx @playwright/mcp@latest', status: 'needsApproval', auth: 'none' },
  { id: 'redis', scope: 'project', transport: 'stdio', launch: 'uvx redis-mcp-server --url $REDIS_URL', status: 'refused', auth: 'none' },
  { id: 'claude.ai Gmail', name: 'Gmail', scope: 'claudeai', transport: 'claudeai', launch: null, status: 'needsSignIn', auth: 'signedOut' },
];

const FROM_FILES = (): Entry[] =>
  ORBIT()
    .slice(3, 6)
    .map((s) => ({ ...s, status: 'notChecked', auth: s.transport === 'http' ? 'unknown' : 'none', toolCount: undefined }));

interface DemoContext {
  id: string;
  accountId: string;
  revision: number;
  checkedAt: number;
  notice?: McpNotice;
  servers: Entry[];
  signIns: McpSignIn[];
}

export interface McpManagerDemoState {
  contexts: Map<string, DemoContext>;
  seq: number;
}

export function mcpManagerDemoState(): McpManagerDemoState {
  return { contexts: new Map(), seq: 0 };
}

function actionsOf(s: Entry): McpActions {
  if (s.scope === 'claudeai') return NO_ACTIONS;
  const mine = s.scope !== 'plugin';
  // Read from the files: only what touches files works (FR-9).
  if (s.status === 'notChecked') return { ...NO_ACTIONS, edit: mine, remove: mine };
  const undecided = s.status === 'needsApproval' || s.status === 'refused';
  return {
    signIn: s.status === 'needsSignIn',
    signOut: s.status === 'connected' && s.auth === 'signedIn',
    toggle: !undecided,
    reconnect: ['connected', 'failed', 'needsSignIn'].includes(s.status),
    edit: mine,
    remove: mine,
    decide: undecided,
  };
}

/** Names only, as Claude Code gives them (FR-30). */
function toolsOf(s: Entry): McpTool[] {
  if (s.status !== 'connected') return [];
  const known = ['search_issues', 'get_issue_details', 'list_projects', 'update_issue'];
  const verbs = ['get', 'list', 'create', 'update', 'delete'];
  const things = ['page', 'comment', 'release', 'event', 'team', 'monitor', 'dashboard', 'trace', 'replay', 'attachment', 'member', 'environment'];
  const made = things.flatMap((thing) => verbs.map((verb) => `${verb}_${thing}`));
  return [...known, ...made].slice(0, s.toolCount).map((name) => ({ name, readOnly: /^(get|list|search)_/.test(name) || undefined }));
}

function definedInOf(s: Entry, project: string): string | null {
  if (s.scope === 'project') return s.id === 'redis' ? '~/code/.mcp.json' : `~/code/${project}/.mcp.json`;
  return s.scope === 'user' || s.scope === 'local' ? '~/.claude.json' : null;
}

const over = (s: McpSignIn) => s.phase === 'connected' || s.phase === 'ended';

function snapshot(c: DemoContext): McpSnapshot {
  return {
    contextId: c.id,
    revision: c.revision,
    source: c.notice ? 'files' : 'live',
    notice: c.notice,
    settling: c.servers.some((s) => s.status === 'checking'),
    checkedAt: c.checkedAt,
    // The core tells of a sign-in only while the server answers (FR-15).
    servers: c.servers.map((s) => ({ ...s, name: s.name ?? s.id, auth: s.status === 'off' && s.auth === 'signedIn' ? 'unknown' : s.auth, actions: actionsOf(s) })),
    signIns: c.signIns.filter((s) => !over(s)),
  };
}

function contextOf(st: McpManagerDemoState, target: McpTarget): DemoContext {
  const [project, accountId] = target.kind === 'project' ? [target.projectId, target.accountId] : ['proj-orbit', 'acct-work'];
  const id = `${project}/${accountId}`;
  const known = st.contexts.get(id);
  if (known) return known;
  const orbit = project === 'proj-orbit';
  const infra = project === 'proj-infra';
  const c: DemoContext = {
    id,
    accountId,
    revision: 1,
    checkedAt: Date.now(),
    notice: infra ? { kind: 'cliTooOld', found: '2.0.76', minimum: '2.1.63' } : undefined,
    servers: orbit ? (accountId === 'acct-work' ? ORBIT() : ORBIT_PERSONAL()) : infra ? FROM_FILES() : [],
    signIns: [],
  };
  if (orbit && accountId === 'acct-work') c.signIns.push(attempt(st, c, 'plugin:notion:notion', 'waiting'));
  st.contexts.set(id, c);
  return c;
}

function attempt(st: McpManagerDemoState, c: DemoContext, serverId: string, phase: McpSignIn['phase']): McpSignIn {
  const server = c.servers.find((s) => s.id === serverId);
  const startedAt = Date.now();
  return {
    id: `demo-sign-in-${++st.seq}`,
    contextId: c.id,
    serverId,
    serverName: server?.name ?? serverId,
    host: server?.host,
    accountId: c.accountId,
    phase,
    startedAt,
    deadlineAt: startedAt + SIGN_IN_MS,
  };
}

const ok = <T>(data: T) => ({ ok: true, data });
const refused = (code: string, message: string, detail?: unknown) => ({ ok: false, error: { code, message, detail } });

/** Answers the MCP manager's commands. `undefined` = not ours, fall through to demo.ts's router. */
export function routeMcpManager(st: McpManagerDemoState, emit: (e: McpEvent) => void, cmd: string, a: Record<string, unknown> | undefined): unknown {
  const input = (a?.input ?? {}) as Record<string, unknown>;
  const here = () => contextOf(st, input.target as McpTarget);
  const publish = (c: DemoContext) => {
    c.revision += 1;
    c.checkedAt = Date.now();
    const next = snapshot(c);
    emit({ type: 'snapshot', snapshot: next });
    return ok(next);
  };
  const change = (c: DemoContext, serverId: unknown, to: Partial<Entry>) => {
    c.servers = c.servers.map((s) => (s.id === serverId ? { ...s, ...to } : s));
    return publish(c);
  };
  /** The event first, then the list, as the core does. */
  const move = (signIn: McpSignIn, phase: McpSignIn['phase'], reason?: McpSignInEndReason): McpSignIn => {
    const c = [...st.contexts.values()].find((x) => x.id === signIn.contextId);
    const next: McpSignIn = { ...signIn, phase, reason };
    if (!c) return next;
    c.signIns = [...c.signIns.filter((s) => s.id !== signIn.id), next];
    emit({ type: 'signIn', signIn: next });
    if (phase === 'connected') change(c, signIn.serverId, { status: 'connected', auth: 'signedIn', toolCount: 31 });
    else publish(c);
    return next;
  };
  const current = (id: unknown) => [...st.contexts.values()].flatMap((c) => c.signIns).find((s) => s.id === id && !over(s));
  const connect = (signIn: McpSignIn) => {
    const next = move(signIn, 'finishing');
    setTimeout(() => current(next.id) && move(next, 'connected'), OPENING_MS);
    return next;
  };

  switch (cmd) {
    case 'mcp_watch': {
      const c = here();
      return ok({ watchId: `demo-watch-${++st.seq}`, snapshot: snapshot(c) });
    }
    case 'mcp_server_page': {
      const c = here();
      const entry = c.servers.find((s) => s.id === input.serverId);
      const server = snapshot(c).servers.find((s) => s.id === input.serverId);
      if (!entry || !server) return refused('MCP_ERROR', 'This MCP server is no longer in the list.', { reason: 'serverNotFound' });
      return ok({ server, tools: toolsOf(entry), definedIn: definedInOf(entry, c.id.startsWith('proj-infra') ? 'infra' : 'orbit') });
    }
    case 'mcp_unwatch':
    case 'mcp_sign_in_open':
    case 'mcp_sign_in_copy_link':
      return ok(null);
    case 'mcp_refresh':
      return publish(here());
    case 'mcp_trust_folder':
      return publish(here());
    case 'mcp_set_enabled':
      return change(here(), input.serverId, input.enabled ? { status: 'connected', toolCount: 9 } : { status: 'off', toolCount: undefined });
    case 'mcp_decide_server':
      return change(here(), input.serverId, input.decision === 'approve' ? { status: 'connected', toolCount: 9 } : { status: 'refused' });
    case 'mcp_reconnect_server': {
      const c = here();
      setTimeout(() => change(c, input.serverId, { status: 'connected', errorMessage: undefined, toolCount: 9 }), 2_000);
      return change(c, input.serverId, { status: 'checking' });
    }
    case 'mcp_sign_out':
      return change(here(), input.serverId, { status: 'needsSignIn', auth: 'signedOut', toolCount: undefined });
    case 'mcp_remove_server': {
      const c = here();
      c.servers = c.servers.filter((s) => s.id !== input.serverId);
      return publish(c);
    }
    case 'mcp_sign_in': {
      const c = here();
      const started = attempt(st, c, String(input.serverId), 'starting');
      c.signIns = [...c.signIns.filter((s) => s.serverId !== started.serverId), started];
      emit({ type: 'signIn', signIn: started });
      setTimeout(() => {
        if (!current(started.id)) return;
        if (started.serverName === 'slack') return void move(started, 'ended', 'clientIdRequired');
        const waiting = move(started, 'waiting');
        setTimeout(() => {
          if (current(waiting.id)?.phase !== 'waiting') return;
          if (waiting.serverName === 'linear') connect(waiting);
          if (waiting.serverName === 'figma') move(waiting, 'ended', 'refused');
          if (waiting.serverName === 'canva') move(waiting, 'ended', 'timedOut');
        }, ANSWER_MS);
      }, OPENING_MS);
      return ok(started);
    }
    case 'mcp_sign_in_finish': {
      const signIn = current(input.signInId);
      if (!signIn) return refused('MCP_ERROR', 'This sign-in is over.', { reason: 'signInEnded' });
      if (!String(input.callbackUrl).includes('code='))
        return refused('INVALID_INPUT', 'This address holds no code.', { field: 'callbackUrl', problem: 'noCode' });
      return ok(connect(signIn));
    }
    case 'mcp_sign_in_cancel': {
      const signIn = current(input.signInId);
      if (signIn) move(signIn, 'ended', input.reason === 'accountChanged' ? 'accountChanged' : 'cancelled');
      return ok(null);
    }
    default:
      return routeMcpForm(cmd, input, here, () => void publish(here()));
  }
}
