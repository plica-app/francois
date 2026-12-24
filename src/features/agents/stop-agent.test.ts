import { beforeEach, describe, expect, it, vi } from 'vitest';

const agentsKill = vi.hoisted(() => vi.fn());
const showToast = vi.hoisted(() => vi.fn());
vi.mock('../../lib/api', () => ({ agentsKill }));
vi.mock('../../lib/toast', () => ({ showToast }));

import { stopAgent } from './stop-agent';

describe('stopAgent (FRAN-180)', () => {
  beforeEach(() => {
    agentsKill.mockReset();
    showToast.mockReset();
  });

  it('stays quiet when the runtime confirmed the stop', async () => {
    agentsKill.mockResolvedValue({ ok: true, data: null });
    expect(await stopAgent('a')).toEqual({ ok: true, data: null });
    expect(agentsKill).toHaveBeenCalledWith('a');
    expect(showToast).not.toHaveBeenCalled();
  });

  it('says so when the subagent was not stopped', async () => {
    const refused = { ok: false, error: { code: 'SESSION_NOT_RUNNING', message: 'no live process' } };
    agentsKill.mockResolvedValue(refused);
    expect(await stopAgent('a')).toEqual(refused);
    expect(showToast).toHaveBeenCalledWith('Subagent not stopped: no live process', 'error');
  });

  it('turns a transport rejection into a failure the caller can re-arm on', async () => {
    agentsKill.mockRejectedValue(new Error('ipc down'));
    expect((await stopAgent('a')).ok).toBe(false);
    expect(showToast).toHaveBeenCalledTimes(1);
  });
});
