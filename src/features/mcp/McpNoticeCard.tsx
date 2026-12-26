// The one line above the table when the list is not the live one, and its action (mcp-manager FR-26).

import { useEffect, useRef, useState } from 'react';
import type { McpNotice, McpTarget } from '../../../contract/mcp-manager';
import { accountInstallCli, onAccountEvent } from '../../lib/api';
import { refreshMcp, trustMcpFolder } from '../../lib/mcpManagerStore';
import { useMounted } from '../../lib/hooks/useMounted';
import { Button } from '../../ui/Button';
import { SettingsCard } from '../../ui/Settings';
import { mcpNoticeView } from './mcp-settings';

const ACTION_LABEL = { update: 'Update', retry: 'Try again', trust: 'Trust this folder' } as const;

export default function McpNoticeCard({ notice, target }: { notice: McpNotice; target: McpTarget }): JSX.Element {
  const view = mcpNoticeView(notice);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const mounted = useMounted();
  const stopListening = useRef<(() => void) | null>(null);
  useEffect(() => () => stopListening.current?.(), []);

  const settle = (message: string | null) => {
    if (!mounted.current) return;
    setBusy(false);
    setError(message);
  };

  /** The command of Accounts: it answers when npm starts, and the outcome is an account event. */
  const update = async () => {
    try {
      const stop = await onAccountEvent((e) => {
        if (e.type !== 'cli.install.done' || e.tool !== 'claude') return;
        stop();
        stopListening.current = null;
        if (e.error) settle(e.error.message);
        else void refreshMcp(target).then((res) => settle(res.ok ? null : res.error.message));
      });
      if (!mounted.current) return stop();
      stopListening.current = stop;
      const res = await accountInstallCli({ tool: 'claude' });
      if (res.ok) return;
      stop();
      stopListening.current = null;
      settle(res.error.message);
    } catch {
      settle('Could not reach the core');
    }
  };

  const act = () => {
    setBusy(true);
    setError(null);
    if (view.action === 'update') return void update();
    const call = view.action === 'trust' ? trustMcpFolder(target) : refreshMcp(target);
    void call.then((res) => settle(res.ok ? null : res.error.message));
  };

  return (
    <div role="status">
      <SettingsCard title={view.text} description={error ? <span className="mcps-error">{error}</span> : view.detail}>
        {view.action && (
          <Button busy={busy} onClick={act}>
            {ACTION_LABEL[view.action]}
          </Button>
        )}
      </SettingsCard>
    </div>
  );
}
