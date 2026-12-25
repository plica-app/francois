// Settings › MCP servers, screen 80 (mcp-manager FR-18, FR-23 to FR-26; Figma 498:62550, light 499:64279):
// every server Claude Code sees for a project and a Claude account, with no session open, and the
// sign-in from the table. It watches its target while it is on screen.
//
// This page owns which window is open: the row menu, the server page, the form and 82c only ask.

import { useEffect, useMemo, useRef, useState } from 'react';
import type { AccountId, Result } from '../../../contract/common';
import type { McpManagedServer, McpSnapshot, McpTarget } from '../../../contract/mcp-manager';
import type { Account } from '../../../contract/multi-account';
import type { ProjectMeta } from '../../../contract/projects';
import { editorOpenTarget } from '../../lib/api';
import { useElapsedClock } from '../../lib/hooks/useElapsedClock';
import {
  cancelMcpSignIn,
  decideMcpServer,
  reconnectMcpServer,
  serverKey,
  setMcpServerEnabled,
  startMcpSignIn,
  targetKey,
} from '../../lib/mcpManagerStore';
import { Button } from '../../ui/Button';
import { LoaderCaret } from '../../ui/Loaders';
import { SettingsCard, SettingsHeader, SettingsNote } from '../../ui/Settings';
import { StateIcon } from '../../ui/StateIcon';
import { Tab, TabGroup } from '../../ui/Tab';
import ClientIdDialog from './ClientIdDialog';
import McpAccountPicker from './McpAccountPicker';
import McpNoticeCard from './McpNoticeCard';
import McpRowMenu from './McpRowMenu';
import McpServerForm, { type McpServerFormMode } from './McpServerForm';
import McpServerPage from './McpServerPage';
import McpServerRow from './McpServerRow';
import SignInDialog from './SignInDialog';
import {
  CONNECTORS_URL,
  filterMcpServers,
  mcpAnnouncements,
  mcpFilterTabs,
  mcpRowView,
  mcpSummary,
  type McpFilter,
  type McpRowAction,
  type McpSpoken,
  type McpSpokenRow,
} from './mcp-settings';
import { lastSignInTitle, signInInProgress } from './sign-in';
import { useMcpActivity, useMcpManager } from './useMcpManager';
import './mcp-settings.css';

export interface McpServersPageProps {
  project: ProjectMeta | null;
  /** The Claude accounts, for the picker. */
  accounts: Account[];
  account: Account | null;
  /** `project` under `account`; null without one of them. */
  target: McpTarget | null;
  onPickAccount: (id: AccountId) => void;
}

type McpWindow =
  | { kind: 'signIn'; target: McpTarget; serverId: string; serverName: string }
  | { kind: 'clientId'; serverId: string; serverName: string }
  | { kind: 'form'; mode: McpServerFormMode };

/** The sign-ins begun on this page, by `serverKey`: changing account stops them (FR-40), even after a visit elsewhere. */
const started = new Set<string>();

const NOTHING_CARRIED = { target: null, servers: [] as string[] };

export default function McpServersPage({ project, accounts, account, target, onPickAccount }: McpServersPageProps): JSX.Element {
  const { snapshot, error, reload } = useMcpManager(target);
  const activity = useMcpActivity(target);
  const [chosenFilter, setFilter] = useState<McpFilter>('all');
  const [open, setOpen] = useState<McpWindow | null>(null);
  const [details, setDetails] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  /** The sign-ins a change of account stopped, still explained by 82d on the rows of the account shown now. */
  const [carried, setCarried] = useState<{ target: McpTarget | null; servers: string[] }>(NOTHING_CARRIED);
  const carriedActivity = useMcpActivity(carried.target);
  const page = useRef<HTMLDivElement>(null);
  const now = useElapsedClock(true, 30_000);
  const key = target ? targetKey(target) : null;
  const projectName = project?.name ?? 'this project';

  useEffect(() => {
    setFilter('all');
    setDetails(null);
    setActionError(null);
  }, [key]);
  useEffect(() => {
    setCarried(NOTHING_CARRIED);
    setOpen(null);
  }, [project?.id]);

  // ---------- rows ----------

  const servers = snapshot?.servers ?? [];
  const waiting = new Set<string>();
  const rows = servers.map((server) => {
    const { signIn, request, pending } = activity(server.id);
    const inProgress = signInInProgress(signIn, request);
    if (inProgress) waiting.add(server.id);
    const facts = { name: server.name, canSetClientId: server.actions.edit };
    const before = carried.servers.includes(server.id) ? carriedActivity(server.id).signIn : undefined;
    const stopped = before?.reason === 'accountChanged' ? lastSignInTitle({ ...facts, signIn: before, request: undefined }) : undefined;
    const own = lastSignInTitle({ ...facts, signIn, request });
    const view = mcpRowView(server, { waiting: inProgress, pending, lastSignIn: own ?? stopped });
    return { server, view, pending, signInTarget: !inProgress && !own && stopped ? carried.target : target };
  });
  const tabs = mcpFilterTabs(servers, waiting);
  // The last server of an optional filter may be gone, and its tab with it.
  const filter = tabs.some((t) => t.id === chosenFilter) ? chosenFilter : 'all';
  const shown = new Set(filterMcpServers(servers, filter, waiting).map((s) => s.id));
  const summary = snapshot && mcpSummary(snapshot, waiting, now);

  // ---------- focus ----------

  // The button that was pressed is often gone once it has worked, at once or with a later list: the
  // focus then stays on its row, or goes to the filter when the row has left too.
  const lastRow = useRef<string | null>(null);
  useEffect(() => {
    const note = (e: Event) => {
      const el = e.target instanceof Element ? e.target : null;
      if (!el?.closest('[role="dialog"]')) lastRow.current = el?.closest<HTMLElement>('[data-server]')?.dataset.server ?? null;
    };
    document.addEventListener('focusin', note);
    document.addEventListener('mousedown', note);
    return () => {
      document.removeEventListener('focusin', note);
      document.removeEventListener('mousedown', note);
    };
  }, []);
  useEffect(() => {
    const serverId = lastRow.current;
    if (serverId === null || open || details !== null) return;
    const timer = window.setTimeout(() => {
      if (!page.current || (document.activeElement && document.activeElement !== document.body)) return;
      const row = [...page.current.querySelectorAll<HTMLElement>('[data-server]')].find((el) => el.dataset.server === serverId);
      const enabled = 'button:not([disabled])';
      const next =
        row?.querySelector<HTMLElement>(`.mcps-action ${enabled}`) ??
        row?.querySelector<HTMLElement>(enabled) ??
        row ??
        page.current.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
      next?.focus();
    }, 0);
    return () => window.clearTimeout(timer);
  });

  // ---------- actions ----------

  const report = (call: Promise<Result<McpSnapshot> | null>) => {
    setActionError(null);
    void call.then((res) => {
      if (res && !res.ok) setActionError(res.error.message);
    });
  };

  const signIn = (serverId: string, serverName: string) => {
    if (!target) return;
    signInStarted(target, serverId);
    void startMcpSignIn(target, serverId);
    setOpen({ kind: 'signIn', target, serverId, serverName });
  };
  const signInStarted = (on: McpTarget, serverId: string) => {
    started.add(serverKey(on, serverId));
    setCarried((c) => ({ ...c, servers: c.servers.filter((id) => id !== serverId) }));
  };

  const act = (server: McpManagedServer, action: McpRowAction) => {
    if (!target) return;
    const { id, name } = server;
    switch (action) {
      case 'signIn':
        return signIn(id, name);
      case 'cancel':
        return void cancelMcpSignIn(target, id, 'user');
      case 'setUp':
        return setOpen({ kind: 'clientId', serverId: id, serverName: name });
      case 'approve':
        return report(decideMcpServer(target, id, 'approve'));
      case 'retry':
        return report(reconnectMcpServer(target, id));
      case 'connector':
        return void editorOpenTarget({ target: CONNECTORS_URL }).then(
          (res) => setActionError(res.ok ? null : res.error.message),
          () => setActionError('Could not reach the core'),
        );
    }
  };

  const pickAccount = (id: AccountId) => {
    if (target) {
      const stopping = [...waiting].filter((serverId) => started.has(serverKey(target, serverId)));
      for (const serverId of stopping) void cancelMcpSignIn(target, serverId, 'accountChanged');
      setCarried({ target, servers: stopping });
    }
    onPickAccount(id);
  };

  const closeWindow = () => setOpen(null);

  // ---------- render ----------

  const spokenRows = rows.map(
    ({ server, view, pending }): McpSpokenRow => ({
      id: server.id,
      name: server.name,
      view,
      settled: server.status !== 'checking' && pending?.kind !== 'reconnect',
      asked: pending?.kind === 'reconnect',
    }),
  );
  // A dialog hides the page from screen readers, so what changes behind it is said when it closes.
  const announcer = <Announcer key={key} rows={spokenRows} hold={open !== null} />;

  if (target && details !== null) {
    const server = servers.find((s) => s.id === details);
    return (
      <div ref={page} className="mcps-page">
        <McpServerPage
          target={target}
          serverId={details}
          projectName={projectName}
          accountLabel={account?.label ?? ''}
          onBack={() => {
            lastRow.current = details;
            setDetails(null);
          }}
          onEdit={() => setOpen({ kind: 'form', mode: { kind: 'edit', serverId: details } })}
          onSignIn={() => signIn(details, server?.name ?? details)}
          onSetUpClientId={() => setOpen({ kind: 'clientId', serverId: details, serverName: server?.name ?? details })}
        />
        {announcer}
        {windows()}
      </div>
    );
  }

  return (
    <div ref={page} className="mcps-page">
      <SettingsHeader
        crumbs={[project?.name ?? 'Project', 'MCP servers']}
        title="MCP servers"
        lede={`Servers the sessions in ${projectName} start with, from this project, your own config and your plugins. Sign-ins are kept per Claude account.`}
        action={
          target &&
          account && (
            <div className="mcps-header__actions">
              <McpAccountPicker accounts={accounts} current={account} onPick={pickAccount} />
              <Button variant="primary" onClick={() => setOpen({ kind: 'form', mode: { kind: 'add' } })}>
                Add server
              </Button>
            </div>
          )
        }
      />

      {!project ? (
        <SettingsNote>Pick a project in the sidebar to see its MCP servers.</SettingsNote>
      ) : !target ? (
        <SettingsNote>Francois manages the MCP servers of Claude accounts. Add one in Accounts.</SettingsNote>
      ) : error ? (
        <SettingsCard title="Francois could not read the MCP servers of this project." description={error.message}>
          <Button onClick={reload}>Try again</Button>
        </SettingsCard>
      ) : !snapshot || !summary ? (
        <div className="mcps-loading" role="status">
          <LoaderCaret label="Asking Claude Code for its servers" />
        </div>
      ) : (
        <>
          <div className="mcps-filters">
            <TabGroup label="Show">
              {tabs.map((t) => (
                <Tab key={t.id} selected={filter === t.id} onSelect={() => setFilter(t.id)} count={t.count}>
                  {t.label}
                </Tab>
              ))}
            </TabGroup>
            <span className="mcps-filters__spacer" />
            <span className="mcps-summary">
              <StateIcon kind={summary.kind} size={13} />
              {summary.text}
            </span>
          </div>

          {snapshot.notice && <McpNoticeCard key={snapshot.notice.kind} notice={snapshot.notice} target={target} />}

          {servers.length === 0 ? (
            snapshot.notice?.kind !== 'runtimeLimited' && (
              <SettingsCard title="No MCP servers yet.">
                <Button onClick={() => setOpen({ kind: 'form', mode: { kind: 'add' } })}>Add server</Button>
              </SettingsCard>
            )
          ) : (
            <div className="mcps-table" role="table" aria-label="MCP servers">
              <div className="mcps-row mcps-row--head" role="row">
                <span role="columnheader" aria-label="On" />
                <span role="columnheader">Server</span>
                <span className="mcps-col-scope" role="columnheader">Scope</span>
                <span className="mcps-col-detail" role="columnheader">Transport</span>
                <span className="mcps-col-detail" role="columnheader">Tools</span>
                <span role="columnheader">Status</span>
                <span role="columnheader" aria-label="Action" />
              </div>
              {rows.map(({ server, view, pending, signInTarget }) =>
                shown.has(server.id) ? (
                  <McpServerRow
                    key={server.id}
                    server={server}
                    view={view}
                    pending={pending}
                    projectName={projectName}
                    onToggle={(enabled) => report(setMcpServerEnabled(target, server.id, enabled))}
                    onAction={(action) => act(server, action)}
                    onOpenSignIn={() =>
                      signInTarget && setOpen({ kind: 'signIn', target: signInTarget, serverId: server.id, serverName: server.name })
                    }
                    menu={
                      <McpRowMenu
                        target={target}
                        server={server}
                        projectName={projectName}
                        onOpenDetails={() => setDetails(server.id)}
                        onEdit={() => setOpen({ kind: 'form', mode: { kind: 'edit', serverId: server.id } })}
                        onError={setActionError}
                      />
                    }
                  />
                ) : null,
              )}
              {shown.size === 0 && (
                <div className="mcps-empty">{filter === 'needsYou' ? 'Nothing needs you.' : 'None in this scope.'}</div>
              )}
            </div>
          )}
          {actionError && (
            <div className="mcps-error" role="alert">
              {actionError}
            </div>
          )}
        </>
      )}

      <SettingsNote>
        Signing in, turning a server off or editing it applies from each session’s next message. Nothing needs a restart.
      </SettingsNote>
      {announcer}
      {windows()}
    </div>
  );

  function windows(): JSX.Element | null {
    if (!open || !target) return null;
    if (open.kind === 'form') {
      return <McpServerForm target={target} projectName={project?.name ?? null} mode={open.mode} onClose={closeWindow} onSignIn={signIn} />;
    }
    const { serverId, serverName } = open;
    if (open.kind === 'clientId') {
      return <ClientIdDialog target={target} serverId={serverId} serverName={serverName} onClose={closeWindow} onSignIn={signIn} />;
    }
    const actions = servers.find((s) => s.id === serverId)?.actions;
    return (
      <SignInDialog
        target={open.target}
        serverId={serverId}
        serverName={serverName}
        wsl={project?.defaults.runtime === 'wsl'}
        restartTarget={actions?.signIn ? target : null}
        onRestart={(next) => {
          signInStarted(next, serverId);
          setOpen({ kind: 'signIn', target: next, serverId, serverName });
        }}
        onNeedsClientId={actions?.edit ? () => setOpen({ kind: 'clientId', serverId, serverName }) : undefined}
        onClose={closeWindow}
      />
    );
  }
}

/** FR-25: one polite live region, *linear: connected*. A new one per account, so that a change of account stays quiet. */
function Announcer({ rows, hold }: { rows: McpSpokenRow[]; hold: boolean }) {
  const known = useRef<McpSpoken>({});
  const [said, setSaid] = useState({ text: '', n: 0 });
  const signature = useMemo(() => JSON.stringify(rows.map((r) => [r.id, r.view.text, r.settled, r.asked])), [rows]);
  useEffect(() => {
    if (hold) return;
    const { after, say } = mcpAnnouncements(known.current, rows);
    known.current = after;
    // `n` makes a new text node of a sentence that is the same as the last one.
    if (say.length > 0) setSaid((s) => ({ text: say.join('. '), n: s.n + 1 }));
    // `signature` stands for `rows`, which are new on each render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signature, hold]);
  return (
    <div className="mcps-live" role="status" aria-live="polite">
      <span key={said.n}>{said.text}</span>
    </div>
  );
}
