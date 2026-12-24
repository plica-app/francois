// Stopping one subagent (FRAN-180). The core answers only once the runtime has
// confirmed the stop, so a failure means the subagent may still be running: it
// is always said out loud, never swallowed.

import type { Result } from '../../../contract/common';
import { agentsKill } from '../../lib/api';
import { showToast } from '../../lib/toast';

export async function stopAgent(agentId: string): Promise<Result<null>> {
  const res = await agentsKill(agentId).catch(
    (err): Result<null> => ({ ok: false, error: { code: 'INTERNAL', message: String(err) } }),
  );
  if (!res.ok) showToast(`Subagent not stopped: ${res.error.message}`, 'error');
  return res;
}
