import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, expect, it, vi } from 'vitest';
import type { SessionMeta } from '../../../contract/common';
import { runtimeCapabilities } from '../../../contract/multi-provider-seam';
import { observeRequestEvent } from '../../lib/request-replies';
import { useStore } from '../../lib/store';
import QuestionCard from './QuestionCard';
import QuestionZone from './QuestionZone';
vi.mock('../../lib/store', async importOriginal => {
  const original = await importOriginal<typeof import('../../lib/store')>();
  return { ...original, useStore: Object.assign((selector: (s: ReturnType<typeof original.useStore.getState>) => unknown) => selector(original.useStore.getState()), original.useStore) };
});
const meta = { id: 'native-ui', agentRuntime: 'codex', status: 'running', runtimeGeneration: 'live', effectiveCapabilities: { ...runtimeCapabilities('codex'), permissions: { available: true } } } as SessionMeta;
beforeEach(() => useStore.setState({ sessions: [meta] }));
it('masks native freeform secrets and redacts raw legacy saved answers defensively', () => {
  const questions = [{ id: 'token', header: 'Token', question: 'Secret?', multiSelect: false, options: [], isSecret: true, isOther: false }];
  observeRequestEvent({ type: 'question.asked', sessionId: meta.id, blockId: 'q', questions }, meta);
  const block = { kind: 'question' as const, blockId: 'q', isStreaming: true, state: 'pending' as const, questions };
  const html = renderToStaticMarkup(createElement(QuestionZone, { sessionId: meta.id, blockId: block.blockId, questions: block.questions }));
  expect(html).toContain('type="password"');
  expect(html).toContain('aria-label="Token"');
  const resolved = renderToStaticMarkup(createElement(QuestionCard, { sessionId: meta.id, b: { ...block, state: 'answered', answers: { token: 'SENTINEL' } } }));
  expect(resolved).toContain('[redacted]');
  expect(resolved).not.toContain('SENTINEL');
});
// PLIC-31 V7-5, V7-1.
it('names hidden characters everywhere, and offers no answer before the card was on screen', () => {
  const X = 'a\u202Eb\uFFFC\u200B';
  const questions = [{ id: X, question: X, header: X, multiSelect: false, options: [{ label: `${X} (Recommended)`, description: X, preview: X }] }];
  observeRequestEvent({ type: 'question.asked', sessionId: meta.id, blockId: 'hidden', questions }, meta);
  const block = { kind: 'question' as const, blockId: 'hidden', isStreaming: true, state: 'pending' as const, questions };
  const html = renderToStaticMarkup(createElement(QuestionZone, { sessionId: meta.id, blockId: block.blockId, questions: block.questions }));
  const done = renderToStaticMarkup(createElement(QuestionCard, { sessionId: meta.id, b: { ...block, state: 'answered', answers: { [X]: X } } }));
  for (const h of [html, done]) {
    expect(h).toContain('⟨U+202E⟩');
    expect(h).not.toMatch(/[\u202E\u200B\uFFFC]/);
  }
  const button = (label: string) => (html.match(/<button[^>]*>.*?<\/button>/gs) ?? []).find((b) => b.includes(label)) ?? '';
  expect(button('Answer')).toContain('disabled');
});
it('does not invent Other for native enumerated questions', () => {
  const questions = [{ id: 'pick', header: 'Pick', question: 'Pick', multiSelect: false, options: [{ label: 'Yes', description: '' }], isOther: false }];
  observeRequestEvent({ type: 'question.asked', sessionId: meta.id, blockId: 'options', questions }, meta);
  const html = renderToStaticMarkup(createElement(QuestionCard, { sessionId: meta.id, b: { kind: 'question', blockId: 'options', isStreaming: true, state: 'pending', questions } }));
  expect(html).not.toContain('Something else');
});
