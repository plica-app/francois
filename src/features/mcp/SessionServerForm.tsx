// The session's way to screen 83 (mcp-manager FR-55): the `+` of the MCP tab and ⌘K › Attach MCP server.
// Settings owns its windows in McpServersPage; here the form, window 82 and 82c follow one another in
// this component, for the session's project and account.

import { useState } from 'react';
import type { SessionMeta } from '../../../contract/common';
import { startMcpSignIn } from '../../lib/mcpManagerStore';
import { useStore } from '../../lib/store';
import ClientIdDialog from './ClientIdDialog';
import McpServerForm from './McpServerForm';
import { sessionFormTarget } from './server-form';
import SignInDialog from './SignInDialog';

type Step = { kind: 'form' } | { kind: 'signIn' | 'clientId'; serverId: string; serverName: string };

export default function SessionServerForm({ session, onClose }: { session: SessionMeta; onClose: () => void }): JSX.Element {
  const project = useStore((s) => s.projects.find((p) => p.id === session.projectId));
  const [step, setStep] = useState<Step>({ kind: 'form' });
  const target = sessionFormTarget(session, project);

  const signIn = (serverId: string, serverName: string) => {
    void startMcpSignIn(target, serverId);
    setStep({ kind: 'signIn', serverId, serverName });
  };

  if (step.kind === 'form') {
    return <McpServerForm target={target} projectName={project?.name ?? null} mode={{ kind: 'add' }} onClose={onClose} onSignIn={signIn} />;
  }
  const { serverId, serverName } = step;
  if (step.kind === 'clientId') {
    return <ClientIdDialog target={target} serverId={serverId} serverName={serverName} onClose={onClose} onSignIn={signIn} />;
  }
  return (
    <SignInDialog
      target={target}
      serverId={serverId}
      serverName={serverName}
      wsl={(project ? project.defaults.runtime : session.runtime) === 'wsl'}
      restartTarget={target}
      onRestart={() => undefined}
      onNeedsClientId={() => setStep({ kind: 'clientId', serverId, serverName })}
      onClose={onClose}
    />
  );
}
