// Screen 81, one server (mcp-manager FR-29 to FR-33; Figma 499:62691, light 499:64502). It takes the
// table's place inside Settings › MCP servers, which goes on watching `target`. What it says and
// offers is decided in server-page.ts; it never holds a header or a variable (FR-17).

import { useEffect, useRef, useState, type ReactNode } from 'react';
import type { Result } from '../../../contract/common';
import type { McpManagedServer, McpSnapshot, McpTarget } from '../../../contract/mcp-manager';
import { editorOpenTarget } from '../../lib/api';
import {
  cancelMcpSignIn,
  decideMcpServer,
  reconnectMcpServer,
  setMcpServerEnabled,
  signOutOfMcpServer,
  snapshotOf,
  useMcpManagerStore,
} from '../../lib/mcpManagerStore';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { SettingsCard, SettingsNote } from '../../ui/Settings';
import { StateIcon } from '../../ui/StateIcon';
import { Switch } from '../../ui/Switch';
import { Tag } from '../../ui/Tag';
import McpNoticeCard from './McpNoticeCard';
import RemoveServerDialog from './RemoveServerDialog';
import { CONNECTORS_URL, mcpRowView, mcpScopeLabel, mcpSwitchView } from './mcp-settings';
import {
  approvalText,
  definedInText,
  managedByText,
  pageStatus,
  removeRowText,
  signInCard,
  toggleScopeText,
  toolList,
} from './server-page';
import { signInInProgress } from './sign-in';
import { useMcpActivity } from './useMcpManager';
import { useMcpServerPage, type McpServerDetails } from './useMcpServerPage';
import './server-page.css';

export interface McpServerPageProps {
  target: McpTarget;
  serverId: string;
  projectName: string;
  accountLabel: string;
  onBack: () => void;
  /** Opens screen 83 on this server. */
  onEdit: () => void;
  /** Starts a sign-in and opens window 82, or reopens it on the one in progress. */
  onSignIn: () => void;
  /** Opens window 82c. */
  onSetUpClientId: () => void;
}

export default function McpServerPage(props: McpServerPageProps): JSX.Element {
  const { target, serverId, projectName, onBack } = props;
  const snapshot = useMcpManagerStore((s) => snapshotOf(s, target));
  const listed = snapshot?.servers.find((s) => s.id === serverId);
  const [removing, setRemoving] = useState(false);
  // The list may lose the server before the removal has answered: the page keeps it until then.
  const last = useRef(listed);
  if (listed) last.current = listed;
  const server = listed ?? (removing ? last.current : undefined);
  const root = useRef<HTMLDivElement>(null);
  useFocusOnPage(root);

  return (
    <div ref={root} className="mcp-server">
      {server ? (
        <Server {...props} server={server} notice={snapshot?.notice} onRemove={() => setRemoving(true)} />
      ) : (
        <>
          <Header projectName={projectName} name={last.current?.name ?? serverId} onBack={onBack} />
          <SettingsCard title="This server is no longer in the list." description="It was removed, or Claude Code does not see it now.">
            <Button onClick={onBack}>All MCP servers</Button>
          </SettingsCard>
        </>
      )}
      {removing && server && (
        <RemoveServerDialog target={target} server={server} projectName={projectName} onClose={() => setRemoving(false)} onRemoved={onBack} />
      )}
    </div>
  );
}

/**
 * The page opens with the focus on its name. A button that a command disables or replaces loses the
 * focus: it gets it back, or the name does.
 */
function useFocusOnPage(root: React.RefObject<HTMLDivElement>) {
  const last = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const page = root.current;
    const heading = page?.querySelector<HTMLElement>('h1');
    heading?.focus();
    const note = (e: Event) => {
      last.current = e.target instanceof Element ? e.target.closest<HTMLElement>('button, input, h1') : null;
    };
    page?.addEventListener('focusin', note);
    page?.addEventListener('mousedown', note);
    return () => {
      page?.removeEventListener('focusin', note);
      page?.removeEventListener('mousedown', note);
    };
  }, [root]);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      const el = last.current;
      if (!el || (document.activeElement && document.activeElement !== document.body)) return;
      if (!el.isConnected) root.current?.querySelector<HTMLElement>('h1')?.focus();
      else if (!(el instanceof HTMLButtonElement && el.disabled)) el.focus();
    }, 0);
    return () => window.clearTimeout(timer);
  });
}

interface HeaderProps {
  projectName: string;
  name: string;
  onBack: () => void;
  tag?: ReactNode;
  status?: ReactNode;
  children?: ReactNode;
}

function Header({ projectName, name, onBack, tag, status, children }: HeaderProps) {
  return (
    <header className="settings-header mcp-server__header">
      <div className="settings-header__title">
        <nav className="settings-header__crumbs" aria-label="Breadcrumb">
          {`${projectName}  /  `}
          <button type="button" className="mcp-server__back" onClick={onBack}>
            MCP servers
          </button>
          {`  /  ${name}`}
        </nav>
        <div className="mcp-server__name">
          <h1 className="settings-header__heading" tabIndex={-1} title={name}>
            {name}
          </h1>
          {tag}
        </div>
        {status}
      </div>
      {children && <div className="mcp-server__actions">{children}</div>}
    </header>
  );
}

function Server({
  target,
  server,
  notice,
  projectName,
  accountLabel,
  onBack,
  onEdit,
  onSignIn,
  onSetUpClientId,
  onRemove,
}: McpServerPageProps & { server: McpManagedServer; notice: McpSnapshot['notice']; onRemove: () => void }) {
  const { actions, id, name } = server;
  const { signIn, request, pending } = useMcpActivity(target)(id);
  const details = useMcpServerPage(target, server);
  const [error, setError] = useState<string | null>(null);
  const waiting = signInInProgress(signIn, request);
  const view = mcpRowView(server, { waiting, pending, lastSignIn: undefined });
  const toggle = mcpSwitchView(server, pending);
  const card = signInCard(server, waiting);
  const approval = approvalText(server);
  const managedBy = managedByText(server);
  const busy = pending !== undefined;

  const report = (call: Promise<Result<McpSnapshot> | null>) => {
    setError(null);
    void call.then((res) => {
      if (res && !res.ok) setError(res.error.message);
    });
  };
  const openConnectors = () => {
    setError(null);
    void editorOpenTarget({ target: CONNECTORS_URL }).then(
      (res) => setError(res.ok ? null : res.error.message),
      () => setError('Could not reach the core'),
    );
  };

  return (
    <>
      <Header
        projectName={projectName}
        name={name}
        onBack={onBack}
        tag={<Tag>{mcpScopeLabel(server.scope)}</Tag>}
        status={
          <div className={`mcp-server__status mcp-server__status--${view.tone}`}>
            <StateIcon kind={view.kind} size={13} />
            <span>{pageStatus(server, view)}</span>
          </div>
        }
      >
        {actions.reconnect && (
          <Button disabled={busy || waiting} onClick={() => report(reconnectMcpServer(target, id))}>
            Reconnect
          </Button>
        )}
        {toggle && (
          <Switch
            on={toggle.on}
            disabled={toggle.disabled}
            label={`${name}, on in ${projectName}`}
            onChange={(enabled) => report(setMcpServerEnabled(target, id, enabled))}
          />
        )}
      </Header>

      {error && (
        <div className="mcp-server__error" role="alert">
          {error}
        </div>
      )}
      {notice && <McpNoticeCard key={notice.kind} notice={notice} target={target} />}

      {approval && (
        <section className={server.status === 'needsApproval' ? 'mcp-approval mcp-approval--asks' : 'mcp-approval'} aria-label="Approval">
          <p className="mcp-approval__text">{approval}</p>
          <div className="mcp-approval__actions">
            {server.status === 'needsApproval' && (
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => report(decideMcpServer(target, id, 'refuse'))}>
                Refuse
              </Button>
            )}
            <Button
              size="sm"
              variant={server.status === 'needsApproval' ? 'attention' : 'secondary'}
              disabled={busy}
              onClick={() => report(decideMcpServer(target, id, 'approve'))}
            >
              Approve
            </Button>
          </div>
        </section>
      )}

      {card && (
        <Card title="Sign-in">
          <Row label="Status" value={card.text}>
            {card.action === 'waiting' && (
              <>
                <Button size="sm" variant="ghost" onClick={() => void cancelMcpSignIn(target, id, 'user')}>
                  Cancel
                </Button>
                <Button size="sm" onClick={onSignIn}>
                  Show
                </Button>
              </>
            )}
            {card.action === 'signIn' && (
              <Button size="sm" variant="attention" disabled={busy} onClick={onSignIn}>
                Sign in
              </Button>
            )}
            {card.action === 'setUp' && (
              <Button size="sm" variant="attention" disabled={busy} onClick={onSetUpClientId}>
                Set up
              </Button>
            )}
            {card.action === 'signOut' && (
              <Button size="sm" disabled={busy} onClick={() => report(signOutOfMcpServer(target, id))}>
                Sign out
              </Button>
            )}
          </Row>
          {accountLabel && <Row label="Claude account" value={`${accountLabel}. Other accounts sign in separately.`} />}
          <Row label="Stored by" value="Claude Code, on this machine. Francois never sees the token." />
        </Card>
      )}

      <Card title="Configuration">
        {(server.launch !== null || actions.edit) && (
          <Row label={server.transport === 'stdio' ? 'Command' : 'URL'} value={server.launch ?? 'Not known'} mono={server.launch !== null}>
            {actions.edit && (
              <Button size="sm" aria-label={`Edit ${name}`} onClick={onEdit}>
                Edit
              </Button>
            )}
          </Row>
        )}
        <Row label="Defined in" value={definedInText(server, details.inherited)} title={details.page?.definedIn ?? undefined} />
        {actions.remove && (
          <Row label="Remove" value={removeRowText(server)}>
            <Button size="sm" variant="danger" disabled={busy} aria-label={`Remove ${name}…`} onClick={onRemove}>
              Remove…
            </Button>
          </Row>
        )}
        {managedBy && (
          <Row label="Changes" value={managedBy}>
            {server.scope === 'claudeai' && (
              <Button size="sm" onClick={openConnectors}>
                Manage on claude.ai
              </Button>
            )}
          </Row>
        )}
      </Card>

      <Tools key={id} server={server} details={details} />

      {toggle && <SettingsNote>{toggleScopeText(name, projectName, accountLabel)}</SettingsNote>}
    </>
  );
}

function Card({ title, count, children }: { title: string; count?: number; children: ReactNode }) {
  return (
    <section className="mcp-card" aria-label={title}>
      <div className="mcp-card__head">
        <h2 className="mcp-card__title">{title}</h2>
        {count !== undefined && <span className="mcp-card__count">{count}</span>}
      </div>
      {children}
    </section>
  );
}

function Row({ label, value, mono = false, title, children }: { label: string; value: string; mono?: boolean; title?: string; children?: ReactNode }) {
  return (
    <div className="mcp-card__row">
      <span className="mcp-card__label">{label}</span>
      <span className={mono ? 'mcp-card__value mcp-card__value--mono' : 'mcp-card__value'} title={title}>
        {value}
      </span>
      {children && <span className="mcp-card__actions">{children}</span>}
    </div>
  );
}

function Tools({ server, details }: { server: McpManagedServer; details: McpServerDetails }) {
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState('');
  const list = useRef<HTMLUListElement>(null);
  const connected = server.status === 'connected';
  // An answer read before it connected knows no tools yet.
  const tools = connected && details.page?.server.status === 'connected' ? details.page.tools : null;
  if (!tools) {
    const said = !connected ? 'Tools appear once it is connected.' : (details.error ?? 'Reading the tools…');
    return (
      <Card title="Tools" count={connected ? server.toolCount : undefined}>
        <p className="mcp-tools__empty">{said}</p>
      </Card>
    );
  }
  const { shown, more, filterable } = toolList(tools, open, filter);
  return (
    <Card title="Tools" count={tools.length}>
      {filterable && (
        <div className="mcp-tools__filter">
          <input
            className="settings-input"
            type="search"
            aria-label="Filter the tools"
            placeholder="Filter"
            autoComplete="off"
            spellCheck={false}
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </div>
      )}
      <ul
        ref={list}
        className={filterable ? 'mcp-tools mcp-tools--scroll' : 'mcp-tools'}
        aria-label={`Tools of ${server.name}`}
        tabIndex={filterable ? 0 : -1}
      >
        {shown.map((tool) => (
          <li key={tool.name} className="mcp-tools__row">
            <span className={tool.description ? 'mcp-tools__name' : 'mcp-tools__name mcp-tools__name--alone'}>{tool.name}</span>
            {tool.description && <span className="mcp-tools__description">{tool.description}</span>}
            {tool.readOnly && <Tag>read-only</Tag>}
          </li>
        ))}
      </ul>
      {shown.length === 0 && (
        <p className="mcp-tools__empty" role="status">
          {tools.length === 0 ? 'Claude Code lists no tools for it.' : 'No tool matches.'}
        </p>
      )}
      {more > 0 && (
        <button
          type="button"
          className="mcp-tools__more"
          onClick={() => {
            setOpen(true);
            list.current?.focus();
          }}
        >
          {more} more
          <Icon name="chevron-down" size={12} />
        </button>
      )}
    </Card>
  );
}
