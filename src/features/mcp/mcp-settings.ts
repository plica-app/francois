// Settings › MCP servers (mcp-manager screen 80; Figma 498:62550, light 499:64279) — the pure half:
// the account the page shows, the filters, one row's status and action, the summary, the notices and
// what is announced. McpServersPage.tsx and McpServerRow.tsx draw it.

import type { AccountId, SessionMeta } from '../../../contract/common';
import type { McpManagedServer, McpManagerScope, McpNotice, McpTarget } from '../../../contract/mcp-manager';
import type { Account } from '../../../contract/multi-account';
import { projectDefaultAccount } from '../../lib/account-provider';
import type { McpPending } from '../../lib/mcpManagerStore';
import { accountSupportsClaudeTools } from '../../lib/runtimeCapability';
import type { StateKind } from '../../ui/state-kind';

// ---------- the account (FR-18) ----------

/** The account picked on the page, for one project: it is a page choice and edits nothing. */
export interface McpAccountChoice {
  projectId: string;
  accountId: AccountId;
}

export const claudeAccounts = (accounts: readonly Account[]): Account[] => accounts.filter(accountSupportsClaudeTools);

/**
 * What the page shows: the choice made for this project, else the project's default account if it is
 * a Claude one, else the default one. A removed account falls through to the next.
 */
export function mcpPageAccount(
  accounts: readonly Account[],
  project: { id: string; defaults: { accountId?: AccountId } } | null,
  choice: McpAccountChoice | null,
): Account | null {
  const claude = claudeAccounts(accounts);
  const chosen = choice && choice.projectId === project?.id ? claude.find((a) => a.id === choice.accountId) : undefined;
  const byDefault = projectDefaultAccount(accounts, project?.defaults.accountId);
  return chosen ?? claude.find((a) => a.id === byDefault?.id) ?? projectDefaultAccount(claude, undefined);
}

export function mcpPageTarget(project: { id: string } | null, account: Account | null): McpTarget | null {
  return project && account ? { kind: 'project', projectId: project.id, accountId: account.id } : null;
}

// ---------- one row (FR-25) ----------

export type McpRowAction = 'signIn' | 'cancel' | 'setUp' | 'approve' | 'retry' | 'connector';

export interface McpRowView {
  kind: StateKind;
  text: string;
  tone: 'default' | 'attention' | 'danger' | 'faint';
  action: McpRowAction | null;
  /** The status opens window 82, or how the last sign-in ended. */
  opensSignIn: boolean;
  title?: string;
}

export interface McpRowFacts {
  /** A sign-in is in progress for this server. */
  waiting: boolean;
  pending: McpPending | undefined;
  /** Why the last sign-in ended, if there is something to say (FR-43). */
  lastSignIn: string | undefined;
}

function settledView(server: McpManagedServer): Pick<McpRowView, 'kind' | 'text' | 'tone' | 'action'> {
  const { actions } = server;
  switch (server.status) {
    case 'checking':
      return { kind: 'running', text: 'Checking…', tone: 'default', action: null };
    case 'connected':
      return { kind: 'done', text: server.auth === 'signedIn' ? 'Connected · signed in' : 'Connected', tone: 'default', action: null };
    case 'needsSignIn':
      return {
        kind: 'approval',
        text: server.auth === 'expired' ? 'Sign-in expired' : 'Needs sign-in',
        tone: 'attention',
        action: actions.signIn ? 'signIn' : null,
      };
    case 'needsClientId':
      return { kind: 'approval', text: 'Needs a client ID', tone: 'attention', action: actions.edit ? 'setUp' : null };
    case 'needsApproval':
      return { kind: 'approval', text: 'Needs approval', tone: 'attention', action: actions.decide ? 'approve' : null };
    case 'refused':
      return { kind: 'idle', text: 'Not approved', tone: 'faint', action: actions.decide ? 'approve' : null };
    case 'failed':
      return { kind: 'failed', text: server.errorMessage ?? 'Failed', tone: 'danger', action: actions.reconnect ? 'retry' : null };
    case 'off':
      return { kind: 'idle', text: 'Off in this project', tone: 'faint', action: null };
    case 'notChecked':
      return { kind: 'idle', text: 'Not checked', tone: 'faint', action: null };
  }
}

export function mcpRowView(server: McpManagedServer, { waiting, pending, lastSignIn }: McpRowFacts): McpRowView {
  if (waiting) return { kind: 'running', text: 'Waiting for your browser…', tone: 'default', action: 'cancel', opensSignIn: true };
  if (pending?.kind === 'reconnect') return { kind: 'running', text: 'Checking…', tone: 'default', action: null, opensSignIn: false };
  const view = settledView(server);
  if (server.scope === 'claudeai') return { ...view, action: 'connector', opensSignIn: false };
  const title = server.status === 'needsSignIn' ? lastSignIn : undefined;
  return { ...view, opensSignIn: title !== undefined, title };
}

/** Null: this server has no switch. While it is being checked it keeps its place, disabled. */
export function mcpSwitchView(server: McpManagedServer, pending: McpPending | undefined): { on: boolean; disabled: boolean } | null {
  const checking = server.status === 'checking' && server.scope !== 'claudeai' && server.scope !== 'other';
  if (!server.actions.toggle && !checking) return null;
  const on = pending?.kind === 'toggle' ? pending.enabled : server.status !== 'off';
  return { on, disabled: checking || pending !== undefined };
}

const SCOPE_LABEL: Record<McpManagerScope, string> = {
  project: 'Project',
  user: 'User',
  local: 'Local',
  plugin: 'Plugin',
  claudeai: 'claude.ai',
  other: 'Other',
};
export const mcpScopeLabel = (scope: McpManagerScope): string => SCOPE_LABEL[scope];

/** Fixed here on purpose: never an address a server gave. */
export const CONNECTORS_URL = 'https://claude.ai/settings/connectors';

// ---------- filters and summary (FR-24) ----------

export type McpFilter = 'all' | 'needsYou' | 'project' | 'user' | 'local' | 'plugin' | 'claudeai';

const FILTERS: { id: McpFilter; label: string; always: boolean }[] = [
  { id: 'all', label: 'All', always: true },
  { id: 'needsYou', label: 'Needs you', always: true },
  { id: 'project', label: 'Project', always: true },
  { id: 'user', label: 'User', always: true },
  { id: 'local', label: 'Local', always: false },
  { id: 'plugin', label: 'Plugin', always: false },
  { id: 'claudeai', label: 'claude.ai', always: false },
];

/** `waiting`: the servers whose sign-in is in progress; the browser is asking, not the row. */
export function needsYou(server: McpManagedServer, waiting: ReadonlySet<string>): boolean {
  return ['needsSignIn', 'needsClientId', 'needsApproval'].includes(server.status) && !waiting.has(server.id);
}

export function filterMcpServers(servers: readonly McpManagedServer[], filter: McpFilter, waiting: ReadonlySet<string>): McpManagedServer[] {
  if (filter === 'all') return [...servers];
  return servers.filter((s) => (filter === 'needsYou' ? needsYou(s, waiting) : s.scope === filter));
}

export function mcpFilterTabs(servers: readonly McpManagedServer[], waiting: ReadonlySet<string>): { id: McpFilter; label: string; count: number }[] {
  return FILTERS.map(({ always, ...f }) => ({ ...f, always, count: filterMcpServers(servers, f.id, waiting).length }))
    .filter((f) => f.always || f.count > 0)
    .map(({ id, label, count }) => ({ id, label, count }));
}

/** When the list was last read from the core. */
export function mcpCheckedLabel(checkedAt: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - checkedAt) / 60_000);
  if (minutes < 1) return 'checked just now';
  if (minutes < 60) return `checked ${minutes}m ago`;
  return `checked ${Math.floor(minutes / 60)}h ago`;
}

/** "3 connected · 2 need sign-in · 1 failing · checked just now": only what is present, and not what is off. */
export function mcpSummary(
  list: { servers: readonly McpManagedServer[]; settling: boolean; checkedAt: number },
  waiting: ReadonlySet<string>,
  now: number,
): { kind: StateKind; text: string } {
  const count = (...statuses: McpManagedServer['status'][]) =>
    list.servers.filter((s) => statuses.includes(s.status) && !waiting.has(s.id)).length;
  const needs = (n: number, what: string) => (n ? `${n} ${n === 1 ? 'needs' : 'need'} ${what}` : null);
  const said = (n: number, what: string) => (n ? `${n} ${what}` : null);
  const failing = count('failed');
  const asking = count('needsSignIn', 'needsClientId', 'needsApproval');
  const parts = [
    said(count('connected'), 'connected'),
    needs(count('needsSignIn'), 'sign-in'),
    needs(count('needsClientId'), 'a client ID'),
    needs(count('needsApproval'), 'approval'),
    said(failing, 'failing'),
    said(count('notChecked'), 'not checked'),
    list.settling ? 'checking…' : mcpCheckedLabel(list.checkedAt, now),
  ];
  const kind = failing ? 'failed' : list.settling ? 'running' : asking ? 'approval' : count('connected') ? 'done' : 'idle';
  return { kind, text: parts.filter(Boolean).join(' · ') };
}

// ---------- notices (FR-26) ----------

export interface McpNoticeView {
  text: string;
  /** What the list below then is. */
  detail?: string;
  action: 'update' | 'retry' | 'trust' | null;
}

export function mcpNoticeView(notice: McpNotice): McpNoticeView {
  const detail = 'Showing your config files, without plugins.';
  switch (notice.kind) {
    case 'cliTooOld':
      return {
        text: `Claude Code ${notice.found} is too old to manage MCP servers. Update to ${notice.minimum} or later.`,
        detail,
        action: 'update',
      };
    case 'cliUnsupported':
      return { text: 'This Claude Code version does not let Francois manage MCP servers.', detail, action: null };
    case 'cliMissing':
      return { text: 'Claude Code is not installed.', detail, action: null };
    case 'noAnswer':
      return { text: 'Claude Code did not answer.', detail, action: 'retry' };
    case 'folderNotTrusted':
      return { text: 'This folder is not trusted yet, so Francois only reads its files.', detail, action: 'trust' };
    case 'projectFileUnreadable':
      return { text: `Francois cannot read ${notice.file}, so it starts no server.`, detail, action: null };
    case 'runtimeLimited':
      return { text: notice.message, action: null };
  }
}

// ---------- what a screen reader hears (FR-25) ----------

export interface McpSpokenRow {
  id: string;
  name: string;
  view: Pick<McpRowView, 'text' | 'tone' | 'title'>;
  /** Nothing to say until it has settled. */
  settled: boolean;
  /** The user asked to check it again: say the result even if it is the same. */
  asked: boolean;
}

/** The last thing known of each server; one map per context, so that changing account stays quiet. */
export type McpSpoken = Readonly<Record<string, string>>;

const spoken = ({ text, tone }: McpSpokenRow['view']) => (tone === 'danger' ? text : text.charAt(0).toLowerCase() + text.slice(1));

/** The first state of a server is not news: opening the page reads nothing out. */
export function mcpAnnouncements(before: McpSpoken, rows: readonly McpSpokenRow[]): { after: McpSpoken; say: string[] } {
  const after: Record<string, string> = {};
  const say: string[] = [];
  for (const row of rows) {
    const known = before[row.id];
    if (row.asked) after[row.id] = '';
    else if (!row.settled) {
      if (known !== undefined) after[row.id] = known;
    } else {
      after[row.id] = row.view.text;
      if (known !== undefined && known !== row.view.text) say.push(row.view.title ?? `${row.name}: ${spoken(row.view)}`);
    }
  }
  return { after, say };
}

// ---------- the project's session, for Settings › Skills ----------

/**
 * The session a project page reads from when it needs one: the focused one when it belongs to the
 * project, else the project's most recently active session.
 */
export function mcpReferenceSessionId(
  sessions: Pick<SessionMeta, 'id' | 'projectId' | 'lastActivityAt'>[],
  projectId: string | null,
  focusedId: string | null,
): string | null {
  if (!projectId) return null;
  const inProject = sessions.filter((s) => s.projectId === projectId);
  if (focusedId && inProject.some((s) => s.id === focusedId)) return focusedId;
  let best: (typeof inProject)[number] | null = null;
  for (const s of inProject) if (!best || s.lastActivityAt > best.lastActivityAt) best = s;
  return best?.id ?? null;
}
