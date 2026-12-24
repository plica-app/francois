import { describe, expect, it } from 'vitest';
import type { ConversationBlock } from '../../../contract/conversation-view';
import { retryPlan } from './turn-retry';

const block = (kind: ConversationBlock['kind'], text = ''): ConversationBlock =>
  ({ kind, blockId: `${kind}-${text}`, isStreaming: false, text }) as unknown as ConversationBlock;

describe('retryPlan', () => {
  it('offers the last prompt alone when the turn died before producing anything', () => {
    const blocks = [block('user', 'first'), block('assistant', 'ok'), block('user', 'second'), block('notice', 'boom')];
    expect(retryPlan(blocks)).toEqual({ prompt: 'second', progressed: false });
  });

  it('reports progress once the turn wrote or ran something', () => {
    expect(retryPlan([block('user', 'go'), block('tool')])).toEqual({ prompt: 'go', progressed: true });
    expect(retryPlan([block('user', 'go'), block('assistant', 'half')])).toEqual({ prompt: 'go', progressed: true });
  });

  it('steps over a command typed since the failure', () => {
    const blocks = [block('user', 'go'), block('user', '/model opus'), block('command')];
    expect(retryPlan(blocks)).toEqual({ prompt: 'go', progressed: false });
  });

  it('has no prompt when it is older than the loaded page', () => {
    expect(retryPlan([block('tool'), block('assistant', 'x')])).toEqual({ prompt: null, progressed: true });
    expect(retryPlan([])).toEqual({ prompt: null, progressed: false });
  });
});
