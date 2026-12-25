// One server of Settings › MCP servers (Figma 498:62852): switch, name over launch line, scope,
// transport, tools, status, action, `···`. What it says and offers is decided in mcp-settings.ts.

import type { ReactNode } from 'react';
import type { McpManagedServer } from '../../../contract/mcp-manager';
import { Button } from '../../ui/Button';
import { StateIcon } from '../../ui/StateIcon';
import { Switch } from '../../ui/Switch';
import { Tag } from '../../ui/Tag';
import { mcpScopeLabel, mcpSwitchView, type McpRowAction, type McpRowView } from './mcp-settings';
import type { McpPending } from '../../lib/mcpManagerStore';

const ACTIONS: Record<McpRowAction, { label: string; variant: 'attention' | 'secondary' | 'ghost' }> = {
  signIn: { label: 'Sign in', variant: 'attention' },
  setUp: { label: 'Set up', variant: 'attention' },
  approve: { label: 'Approve', variant: 'attention' },
  retry: { label: 'Retry', variant: 'secondary' },
  cancel: { label: 'Cancel', variant: 'ghost' },
  connector: { label: 'Manage on claude.ai', variant: 'secondary' },
};

export interface McpServerRowProps {
  server: McpManagedServer;
  view: McpRowView;
  pending: McpPending | undefined;
  projectName: string;
  onToggle: (enabled: boolean) => void;
  onAction: (action: McpRowAction) => void;
  onOpenSignIn: () => void;
  /** The `···`. */
  menu: ReactNode;
}

export default function McpServerRow({ server, view, pending, projectName, onToggle, onAction, onOpenSignIn, menu }: McpServerRowProps): JSX.Element {
  const toggle = mcpSwitchView(server, pending);
  const action = view.action && ACTIONS[view.action];
  const classes = ['mcps-row'];
  if (view.tone === 'danger') classes.push('mcps-row--failed');
  if (view.tone === 'faint') classes.push('mcps-row--off');
  const status = (
    <>
      <StateIcon kind={view.kind} size={13} />
      <span className="mcps-status__text">{view.text}</span>
    </>
  );
  return (
    <div className={classes.join(' ')} role="row" data-server={server.id} tabIndex={-1}>
      <span role="cell">
        {toggle && <Switch on={toggle.on} disabled={toggle.disabled} label={`${server.name}, on in ${projectName}`} onChange={onToggle} />}
      </span>
      <span className="mcps-server" role="cell">
        <span className="mcps-server__name" title={server.pluginName ? `From the ${server.pluginName} plugin` : undefined}>
          {server.name}
        </span>
        {server.launch && (
          <span className="mcps-server__launch" title={server.launch}>
            {server.launch}
          </span>
        )}
      </span>
      <span className="mcps-col-scope" role="cell">
        <Tag>{mcpScopeLabel(server.scope)}</Tag>
      </span>
      <span className="mcps-mono mcps-mono--muted mcps-col-detail" role="cell">
        {server.transport === 'unknown' ? '–' : server.transport}
      </span>
      <span className={server.toolCount === undefined ? 'mcps-mono mcps-mono--none mcps-col-detail' : 'mcps-mono mcps-col-detail'} role="cell">
        {server.toolCount ?? '–'}
      </span>
      <span className={`mcps-status mcps-status--${view.tone}`} role="cell">
        {view.opensSignIn ? (
          <button type="button" className="mcps-status__open" title={view.title ?? 'Open the sign-in window'} onClick={onOpenSignIn}>
            {status}
          </button>
        ) : (
          <span className="mcps-status__line" title={view.text}>
            {status}
          </span>
        )}
      </span>
      <span className="mcps-action" role="cell">
        {view.action && action && (
          <Button
            size="sm"
            variant={view.action === 'approve' && view.tone === 'faint' ? 'secondary' : action.variant}
            disabled={pending !== undefined && view.action !== 'cancel'}
            aria-label={`${action.label}: ${server.name}`}
            onClick={() => view.action && onAction(view.action)}
          >
            {action.label}
          </Button>
        )}
        {menu}
      </span>
    </div>
  );
}
