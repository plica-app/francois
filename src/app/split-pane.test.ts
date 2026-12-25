import { describe, expect, it } from 'vitest';
import { PANE_TABS, paneNameTitle, paneStatusText } from './split-pane';

describe('paneNameTitle', () => {
  it('says what a narrow header dropped, then the key', () => {
    expect(paneNameTitle('billing-retry', 'orbit', 'needs approval', '74K', 1)).toBe('billing-retry · orbit · needs approval · 74K context · ⌘2');
  });

  it('skips what the session does not have', () => {
    expect(paneNameTitle('spike', undefined, '', '0', 0)).toBe('spike · 0 context · ⌘1');
  });
});

describe('paneStatusText', () => {
  it('shows the live clock while a turn is in flight', () => {
    expect(paneStatusText('running')).toEqual({ kind: 'clock', text: '', tone: 'running' });
    expect(paneStatusText('starting').kind).toBe('clock');
  });

  it('names a blocked pane in the attention tone', () => {
    expect(paneStatusText('awaiting_approval')).toEqual({ kind: 'word', text: 'needs approval', tone: 'attention' });
    expect(paneStatusText('awaiting_input')).toEqual({ kind: 'word', text: 'has a question', tone: 'attention' });
  });

  it('names the settled states', () => {
    expect(paneStatusText('done')).toEqual({ kind: 'word', text: 'finished', tone: 'success' });
    expect(paneStatusText('error')).toEqual({ kind: 'word', text: 'failed', tone: 'danger' });
    expect(paneStatusText('idle')).toEqual({ kind: 'word', text: 'idle', tone: 'faint' });
  });
});

describe('PANE_TABS', () => {
  it('lists the three built-in views in design order', () => {
    expect(PANE_TABS.map((t) => t.label)).toEqual(['Conversation', 'Changes', 'Terminal']);
    expect(PANE_TABS.map((t) => t.id)).toEqual(['session', 'diff', 'shell']);
  });
});
