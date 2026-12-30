// The Changes tab: one tab stop in the list, what each state says, and no HTML from a repository.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CohorteChangedFile, CohorteChanges } from '../../../contract/cohorte-tickets';
import CohorteChangesTab from './CohorteChangesTab';

// A server render reads zustand's initial state: the store is replaced by the one each test sets.
const store = vi.hoisted(() => ({ state: {} as Record<string, unknown> }));
vi.mock('../../lib/cohorteChangesStore', () => ({
  useCohorteChangesStore: (select: (s: unknown) => unknown) => select(store.state),
  chooseFile: () => {},
  refreshChanges: () => {},
  retryDiff: () => {},
  wantDiff: () => {},
}));

const file = (path: string, over: Partial<CohorteChangedFile> = {}): CohorteChangedFile => ({
  path,
  status: 'modified',
  additions: 3,
  deletions: 1,
  binary: false,
  ...over,
});
const changes: CohorteChanges = {
  groups: [
    { name: 'core', additions: 6, deletions: 2, files: [file('src/session/mod.rs'), file('src/diff/mod.rs', { status: 'deleted' })] },
    { name: 'web', additions: 0, deletions: 0, files: [file('logo.png', { binary: true })] },
  ],
  files: 5,
  more: 2,
};

const render = () => renderToStaticMarkup(createElement(CohorteChangesTab));
const put = (patch: Record<string, unknown>) => {
  store.state = { changes, answered: true, failed: false, chosen: null, diffs: {}, diffFailed: {}, ...patch };
};

beforeEach(() => put({}));

describe('the list', () => {
  it('has one tab stop, on the chosen file, and the diff is the next', () => {
    const out = render();
    expect(out.match(/role="option"/g)).toHaveLength(3);
    expect(out.match(/role="option"[^>]*tabindex="0"/g)).toHaveLength(1);
    expect(out.match(/tabindex="0"/g)).toHaveLength(2);
  });

  it('writes the parts, their figures, deleted and binary, and the files left out', () => {
    const out = render();
    for (const word of ['core', '+6', '−2', 'session/mod.rs', 'diff/mod.rs', 'deleted', 'binary', '2 more files are not listed.', '1 of 3']) {
      expect(out).toContain(word);
    }
    expect(out).toContain('title="src/session/mod.rs"');
  });

  it("names each part's group with its added and removed lines", () => {
    const out = render();
    expect(out).toContain('role="group" aria-label="core, 6 lines added, 2 removed"');
    expect(out).toContain('role="group" aria-label="web, 0 lines added, 0 removed"');
  });

  it.each(['constructor', 'toString', '__proto__'])('draws a file named %s, not yet read', (name) => {
    put({ changes: { groups: [{ name: 'core', additions: 3, deletions: 1, files: [file(name)] }], files: 1, more: 0 } });
    const out = render();
    expect(out).toContain(`title="${name}"`);
    expect(out).not.toContain('Could not read this file');
  });
});

describe('the states', () => {
  it('draws a line as text, never as HTML', () => {
    put({ diffs: { 'src/session/mod.rs': { path: 'src/session/mod.rs', lines: [{ kind: 'add', newNo: 1, text: '<img src=x onerror=alert(1)>' }] } } });
    const out = render();
    expect(out).toContain('&lt;img src=x onerror=alert(1)&gt;');
    expect(out).not.toContain('<img');
  });

  it('says what is not shown', () => {
    put({ diffs: { 'src/session/mod.rs': { path: 'src/session/mod.rs', lines: [], note: 'Too large to show.' } } });
    expect(render()).toContain('Too large to show.');
  });

  it('says a diff could not be read, and keeps the list', () => {
    put({ diffFailed: { 'src/session/mod.rs': true } });
    const out = render();
    expect(out).toContain('Could not read this file');
    expect(out).toContain('Try again');
    expect(out).toContain('role="option"');
  });

  it('says the worktree is gone, with neither list nor diff', () => {
    put({ changes: { groups: [], files: 0, more: 0, error: 'its worktree is gone' } });
    const out = render();
    expect(out).toContain('The changes cannot be read');
    expect(out).toContain('its worktree is gone');
    expect(out).not.toContain('role="listbox"');
  });

  it('says nothing could be read when the refresh fails after an answer without files', () => {
    put({ failed: true, changes: { groups: [], files: 0, more: 0 } });
    const out = render();
    expect(out).toContain('Could not read the changes');
    expect(out).toContain('Try again');
    expect(out).not.toContain('Could not refresh the changes');
    expect(out).not.toContain('role="listbox"');
  });

  it('says the refresh failed above the list, or that nothing could be read', () => {
    put({ failed: true });
    expect(render()).toContain('Could not refresh the changes');
    put({ failed: true, changes: null });
    const out = render();
    expect(out).toContain('Could not read the changes');
    expect(out).toContain('Try again');
  });
});
