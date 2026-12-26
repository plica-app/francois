// mcp-manager FR-27, FR-29 to FR-33 — the row menu (80a), a server's page (81) and its removal (81a), as
// data: what each offers and says. Pure; McpRowMenu, McpServerPage and RemoveServerDialog draw it.
//
// An action is offered only when its `actions` flag is true: the core decides from the scope and the
// state (FR-16). Nothing here knows of a header or a variable, since the snapshot holds none (FR-17).

import type { McpManagedServer, McpTool } from '../../../contract/mcp-manager';
import type { McpRowView } from './mcp-settings';

// ---------- 80a, the row menu (FR-27) ----------

export type McpMenuAction = 'details' | 'reconnect' | 'edit' | 'signOut' | 'refuse' | 'remove';

export interface McpMenuItem {
  action: McpMenuAction;
  label: string;
  danger?: boolean;
}

export function rowMenuItems({ actions, status }: McpManagedServer): McpMenuItem[] {
  const items: (McpMenuItem | false)[] = [
    { action: 'details', label: 'Open details' },
    actions.reconnect && { action: 'reconnect', label: 'Reconnect' },
    actions.edit && { action: 'edit', label: 'Edit…' },
    actions.signOut && { action: 'signOut', label: 'Sign out' },
    // A refused server has the same right, but nothing left to refuse.
    actions.decide && status === 'needsApproval' && { action: 'refuse', label: 'Refuse' },
    actions.remove && { action: 'remove', label: 'Remove…', danger: true },
  ];
  return items.filter((i): i is McpMenuItem => i !== false);
}

// ---------- 81, the page (FR-29) ----------

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** The line under the name. The sign-in has a card of its own, so it is not repeated here. */
export function pageStatus(server: McpManagedServer, view: Pick<McpRowView, 'text' | 'kind'>): string {
  if (server.status !== 'connected' || view.kind !== 'done') return view.text;
  return server.toolCount === undefined ? 'Connected' : `Connected · ${plural(server.toolCount, 'tool')}`;
}

export interface SignInCardView {
  text: string;
  action: 'signIn' | 'signOut' | 'setUp' | 'waiting' | null;
}

/** Null: no such card, for a local command and for a connector, which signs in on claude.ai. */
export function signInCard(server: McpManagedServer, waiting: boolean): SignInCardView | null {
  const { actions, auth, scope, status, transport } = server;
  if (transport === 'stdio' || scope === 'claudeai' || auth === 'none') return null;
  if (waiting) return { text: 'Waiting for your browser…', action: 'waiting' };
  if (status === 'needsClientId') return { text: 'Not signed in. This server needs a client ID first.', action: actions.edit ? 'setUp' : null };
  const signIn = actions.signIn ? 'signIn' : null;
  const signOut = actions.signOut ? 'signOut' : null;
  if (auth === 'signedIn') return { text: 'Signed in. Renews by itself.', action: signOut };
  if (auth === 'expired') return { text: 'The sign-in expired.', action: signIn };
  if (auth === 'signedOut') return { text: 'Not signed in.', action: signIn };
  if (status === 'connected') return { text: 'Connected. Francois did not see a sign-in.', action: signOut };
  return { text: 'Francois cannot tell until it is connected.', action: null };
}

/** The folder's own `.mcp.json` needs no path; one from a parent folder is named (§7). */
export function inheritedFile(definedIn: string | null, root: string | undefined): string | null {
  if (!definedIn) return null;
  const same = (path: string) => path.replace(/[\\/]+/g, '/').toLowerCase();
  return root !== undefined && same(definedIn) === same(`${root}/.mcp.json`) ? null : definedIn;
}

export function definedInText(server: McpManagedServer, inherited: string | null): string {
  switch (server.scope) {
    case 'project':
      return `${inherited ?? '.mcp.json'}, shared with everyone on the repo`;
    case 'local':
      return 'your Claude config, for this project';
    case 'user':
      return 'your Claude config, for every project';
    case 'plugin':
      return server.pluginName ? `the ${server.pluginName} plugin` : 'a plugin';
    case 'claudeai':
      return 'your claude.ai account';
    case 'other':
      return 'a source Francois only reads';
  }
}

/** Why there is neither Edit nor Remove (FR-16); null when there is no reason to give. */
export function managedByText(server: McpManagedServer): string | null {
  if (server.scope === 'plugin') return server.pluginName ? `Managed by the ${server.pluginName} plugin.` : 'Managed by its plugin.';
  if (server.scope === 'claudeai') return 'Managed on claude.ai.';
  return server.scope === 'other' ? 'Francois cannot change it.' : null;
}

const remote = (server: McpManagedServer) => server.transport === 'http' || server.transport === 'sse';

/** The *Remove* row of the page. */
export function removeRowText(server: McpManagedServer): string {
  const from = server.scope === 'project' ? '.mcp.json' : 'your Claude config';
  return `Deletes the entry from ${from}${remote(server) ? ' and signs out' : ''}.`;
}

/** FR-28: what the switch covers. The mock does not say it; the choice is wider than the page suggests. */
export function toggleScopeText(name: string, projectName: string, accountLabel: string): string {
  const account = accountLabel ? `, for the Claude account ${accountLabel}` : '';
  return `Turning ${name} on or off holds for all of ${projectName}, worktrees included${account}. It applies from each session’s next message.`;
}

/** FR-31, word for word what Claude Code does with an undecided server. */
export function approvalText(server: McpManagedServer): string | null {
  if (!server.actions.decide) return null;
  return server.status === 'needsApproval'
    ? 'Declared by this repo. Francois does not start it here until you approve it. Your sessions start it unless you refuse it.'
    : 'Declared by this repo, and refused. Neither Francois nor your sessions start it.';
}

// ---------- 81, the tools (FR-30) ----------

export const TOOLS_SHOWN = 4;
/** Past this many, the open list gets a filter and its own scroll. */
export const TOOLS_WITHOUT_FILTER = 20;

export interface ToolListView {
  shown: McpTool[];
  /** How many "N more" stands for; 0 once the list is open. */
  more: number;
  filterable: boolean;
}

export function toolList(tools: readonly McpTool[], open: boolean, filter: string): ToolListView {
  if (!open && tools.length > TOOLS_SHOWN) {
    return { shown: tools.slice(0, TOOLS_SHOWN), more: tools.length - TOOLS_SHOWN, filterable: false };
  }
  const filterable = tools.length > TOOLS_WITHOUT_FILTER;
  const wanted = filterable ? filter.trim().toLowerCase() : '';
  const shown = tools.filter((t) => t.name.toLowerCase().includes(wanted) || t.description?.toLowerCase().includes(wanted));
  return { shown, more: 0, filterable };
}

// ---------- 81a, removing (FR-33) ----------

export function removeText(server: McpManagedServer, projectName: string, inherited: string | null): string {
  const leaves = () => {
    if (server.scope === 'project') return `It leaves ${inherited ?? '.mcp.json'}, so everyone on ${projectName} loses it once you commit.`;
    if (server.scope === 'local') return `It leaves your Claude config for ${projectName}.`;
    return 'It leaves your Claude config, so every project loses it.';
  };
  return remote(server) ? `${leaves()} You are also signed out.` : leaves();
}

/** §7: a removal can fail once the sign-out is done, and then says so. */
export function removeFailure(message: string, name: string, before: McpManagedServer['status'], after: McpManagedServer['status']): string {
  const signedOut = before === 'connected' && after === 'needsSignIn';
  return signedOut ? `${message} ${name} is still there, but you are signed out of it.` : message;
}
