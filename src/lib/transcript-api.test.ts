import { expect, it, vi } from 'vitest';
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));
import { getTranscript } from './api';

it('dates the call in a header and leaves the payload as the contract has it', async () => {
  invokeMock.mockResolvedValue({ ok: true, data: { blocks: [], hasMore: false } });
  const before = Date.now();
  await getTranscript('s1', { limit: 20 });
  const [cmd, payload, options] = invokeMock.mock.calls[0];
  expect(cmd).toBe('conversation_get_transcript');
  expect(payload).toEqual({ sessionId: 's1', limit: 20 });
  const sentAt = Number(options.headers['x-francois-sent-at']);
  expect(sentAt).toBeGreaterThanOrEqual(before);
  expect(sentAt).toBeLessThanOrEqual(Date.now());
});
