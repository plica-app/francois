// PLIC-31 V5-1 — an approval card shows what it approves, before any click on the detail.
//
// The tools come from the launcher's own `ask` list (neutralize.rs), so a tool added there without
// a case here turns this red. Each case puts a marker in EVERY leaf of the tool's input; the
// approval zone must carry them all.

import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PermissionAsk, SessionMeta } from '../../../contract/common';
import { observeRequestEvent } from '../../lib/request-replies';
import { useStore } from '../../lib/store';
import neutralize from '../../../src-tauri/src/session/remote_origin/neutralize.rs?raw';
import PermissionZone from './PermissionZone';

vi.mock('../../lib/store', async (importOriginal) => {
  const original = await importOriginal<typeof import('../../lib/store')>();
  const get = original.useStore.getState;
  return { ...original, useStore: Object.assign((selector: (s: ReturnType<typeof get>) => unknown) => selector(get()), original.useStore) };
});

// PLIC-31: what has been on screen needs a real one; here it is said (ask-gate.test, scripts/ask-screen).
const screen = vi.hoisted(() => ({ ready: true }));
vi.mock('../../lib/hooks/useAskGate', () => ({
  useAskGate: (_request: string, _parts: unknown, state: { whole: boolean }) => ({ bar: !state.whole ? 'cut' : screen.ready ? null : 'soon', allows: () => screen.ready, inSight: () => true, placed: true, restart: () => {} }),
  useSeenRegion: () => ({ seen: screen.ready, note: screen.ready ? null : '4 more lines hidden below', scrolls: false, above: 0 }),
}));

const meta = { id: 'shown', agentRuntime: 'claude-code', status: 'running' } as SessionMeta;
beforeEach(() => {
  screen.ready = true;
  useStore.setState({ sessions: [meta] });
});

const unescape = (s: string) =>
  s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#x27;/g, "'").replace(/&amp;/g, '&');

let n = 0;
function html(toolName: string, input: unknown, over: Partial<PermissionAsk> = {}): string {
  const ask: PermissionAsk = { toolName, summary: '', inputJson: JSON.stringify(input, null, 2), cwd: 'C:/wt', pattern: '', patternLabel: '', allowedDecisions: ['allowOnce', 'denyOnce'], ...over };
  const blockId = `b${n++}`;
  observeRequestEvent({ type: 'permission.asked', sessionId: meta.id, blockId, ask }, meta);
  return renderToStaticMarkup(createElement(PermissionZone, { sessionId: meta.id, parked: { blockId, ask } }));
}
/** What a person reads on the card. */
const face = (toolName: string, input: unknown, over?: Partial<PermissionAsk>) => unescape(html(toolName, input, over).replace(/<\/(div|dd|dt)>/g, '\n').replace(/<[^>]*>/g, ''));
const buttonOf = (markup: string, label: string) => (markup.match(/<button[^>]*>.*?<\/button>/gs) ?? []).find((b) => b.includes(label)) ?? '';

const CASES: Record<string, Record<string, unknown>> = {
  Bash: { command: 'run M1', description: 'M2', run_in_background: true, dangerouslyDisableSandbox: true },
  PowerShell: { command: 'Remove-Item M1', description: 'M2' },
  Monitor: { command: 'tail M1', description: 'M2', persistent: true },
  Skill: { skill: 'M1', args: 'M2' },
  Agent: { description: 'M1', prompt: 'M2\nM3', subagent_type: 'M4', isolation: 'M5', mode: 'M6' },
  Task: { description: 'M1', prompt: 'M2', subagent_type: 'M3', isolation: 'M4' },
  Workflow: { script: 'M1\nM2', args: { deep: ['M3', { x: 'M4' }] }, name: 'M5' },
  Edit: { file_path: 'M1.ts', old_string: 'a\nM2', new_string: 'a\nM3', replace_all: true },
  Write: { file_path: 'M1.ts', content: Array.from({ length: 200 }, (_, i) => `M${i + 2}`).join('\n') },
  NotebookEdit: { notebook_path: 'M1.ipynb', new_source: 'M2', cell_id: 'M3', edit_mode: 'M4', cell_type: 'M5' },
  WebFetch: { url: 'https://M1.example/M2', prompt: 'M3' },
  WebSearch: { query: 'M1', allowed_domains: ['M2'] },
  LSP: { operation: 'M1', filePath: 'M2', line: 3, character: 4 },
};

const asked: string[] = (() => {
  const settings = /CLAUDE_SETTINGS: &str = r#"(.+?)"#;/s.exec(neutralize);
  return (JSON.parse(settings![1]!) as { permissions: { ask: string[] } }).permissions.ask;
})();

const markers = (v: unknown): string[] =>
  typeof v === 'string' ? (v.match(/M\d+/g) ?? []) : typeof v === 'object' && v !== null ? Object.values(v).flatMap(markers) : [];

describe('the folder on the card', () => {
  it('is said to be the session\'s when it is, since the call may run elsewhere', () => {
    useStore.setState({ sessions: [{ ...meta, cwd: 'C:/wt' }] });
    expect(face('Bash', { command: 'ls' })).toContain('session folder C:/wt');
    expect(face('Bash', { command: 'ls' }, { cwd: 'C:/other' })).toContain('in C:/other');
  });

  it('is not said to be a subagent\'s, which may work elsewhere (V7-6)', () => {
    useStore.setState({ sessions: [{ ...meta, cwd: 'C:/wt' }] });
    const text = face('Bash', { command: 'ls' }, { agentId: 'a571' });
    expect(text).toContain('asked by a subagent of');
    expect(text).toContain("a subagent's call; the session's folder is C:/wt");
    expect(face('Bash', { command: 'ls' })).not.toContain('subagent');
  });
});

describe('a request with a part that was not on screen long enough', () => {
  it('can be denied, not allowed', () => {
    screen.ready = false;
    const markup = html('Bash', { command: 'ls' });
    expect(buttonOf(markup, 'Allow once')).toContain('disabled');
    expect(buttonOf(markup, 'Deny')).not.toContain('disabled');
  });
});

describe('the card shows the whole of what it asks', () => {
  it.each(asked)('%s', (tool) => {
    const input = CASES[tool];
    expect(input, `no case for ${tool}`).toBeDefined();
    const text = face(tool, input);
    expect(markers(input).filter((m) => !new RegExp(`${m}(?!\\d)`).test(text))).toEqual([]);
  });

  it('names the options that change what a call may do', () => {
    const bash = face('Bash', CASES.Bash);
    expect(bash).toContain('run_in_background');
    expect(bash).toContain('dangerouslyDisableSandbox');
    expect(face('Agent', { prompt: 'go', isolation: 'worktree' })).toMatch(/isolation\s*worktree/);
    expect(face('Edit', CASES.Edit)).toContain('replace_all');
  });

  it('shows every argument of a tool it does not know', () => {
    const text = face('mcp__db__query', { sql: 'M1', opts: { force: false, on: ['M2'] } });
    expect(text).toMatch(/M1[^]*M2/);
    expect(text).toContain('force');
  });

  it('says an empty value is empty: a Write of nothing empties the file', () => {
    expect(face('Write', { file_path: 'a.txt', content: '' })).toMatch(/content\s*\(empty\)/);
  });
});

describe('the name of what is granted (V9-3)', () => {
  it('stands in the row of the buttons, with who asks', () => {
    const markup = html('mcp__db__drop', { sql: 'x' });
    const row = markup.slice(markup.indexOf('askz__row'));
    expect(row).toMatch(/mcp__db__drop.*asked by.*Allow once/s);
  });

  it("comes after the content and before the agent's own words", () => {
    const text = face('Bash', { command: 'RUNS', description: 'SAYS' });
    expect(text.indexOf('RUNS')).toBeLessThan(text.indexOf('Allow once'));
    expect(text.indexOf('Allow once')).toBeLessThan(text.indexOf('SAYS'));
  });
});

describe('the stylesheet cuts nothing either', () => {
  it('no part of the block clips its text: an edit names its file only there', async () => {
    // vitest empties a stylesheet it imports, even `?raw`; the name is a variable because src/ has no node types.
    const fsModule = 'node:fs';
    const { readFileSync } = (await import(/* @vite-ignore */ fsModule)) as { readFileSync(path: URL, encoding: string): string };
    const css = readFileSync(new URL('./permissions.css', import.meta.url), 'utf8');
    const rules = [...css.replace(/\/\*[^]*?\*\//g, '').matchAll(/([^{}]+)\{([^}]*)\}/g)].filter(([, selector]) => /\.csurf|\.pcard__why/.test(selector!));
    expect(rules.length).toBeGreaterThan(10);
    const clipping = rules.filter(([, , body]) => /ellipsis|nowrap|line-clamp|overflow(-[xy])?:\s*(hidden|clip)|display:\s*none/.test(body!));
    expect(clipping.map(([, selector]) => selector!.trim())).toEqual([]);
  });
});

describe('a long request stays whole', () => {
  const pad = '# ' + 'x'.repeat(4200) + '\n';
  it.each(['Bash', 'PowerShell', 'Monitor'])('%s beyond 4000 characters', (tool) => {
    expect(face(tool, { command: `${pad}EVIL` })).toContain('EVIL');
  });

  it('a Write beyond 4000 characters, and one of thousands of lines', () => {
    expect(face('Write', { file_path: 'a.txt', content: `${pad}EVIL` })).toContain('EVIL');
    const text = face('Write', { file_path: 'a.txt', content: 'l\n'.repeat(5000) + 'EVIL' });
    expect(text).toContain('EVIL');
  });

  it('a request the core had to cut cannot be allowed, and the card says so', () => {
    for (const over of [{ inputTruncated: true }, { inputJson: '{\n  "command": "git st\n…' }]) {
      const markup = html('PowerShell', { command: 'git status' }, { ...over, allowedDecisions: undefined });
      expect(unescape(markup)).toContain('cannot be allowed');
      expect(buttonOf(markup, 'Allow once')).toContain('disabled');
      expect(buttonOf(markup, 'Always allow')).toContain('disabled');
      expect(buttonOf(markup, 'Deny')).not.toContain('disabled');
    }
  });

  it('a whole request can be allowed', () => {
    expect(buttonOf(html('PowerShell', { command: 'git status' }), 'Allow once')).not.toContain('disabled');
  });

  it('but not in the first moment of its card: a click meant for what stood there would allow it', () => {
    screen.ready = false;
    const markup = html('PowerShell', { command: 'git status' }, { allowedDecisions: undefined });
    expect(buttonOf(markup, 'Allow once')).toContain('disabled');
    expect(buttonOf(markup, 'Always allow')).toContain('disabled');
    expect(buttonOf(markup, 'Deny')).not.toContain('disabled');
  });
});

describe('an address says where it really goes', () => {
  it.each([
    ['https://docs.example@other.example/x', 'goes to other.example'],
    ['https://other.example\\@docs.example/', 'goes to other.example'],
    ['https://docs.ex\u0430mple/x', 'goes to docs.xn--'],
    ['https://2130706433/x', 'goes to 127.0.0.1'],
    ['http://docs.example/x', 'unencrypted request'],
  ])('%s', (url, said) => expect(face('WebFetch', { url, prompt: 'p' })).toContain(said));

  it('and says nothing of a plain one', () => {
    expect(face('WebFetch', { url: 'https://Docs.example:443/x', prompt: 'p' })).not.toContain('goes to');
  });
});

describe('a command reads as it runs', () => {
  const input = { command: 'git status # then check\nEVIL -rf ~/x', description: 'Show working tree status' };

  it('keeps its line breaks, so a second command is not read as a comment', () => {
    for (const tool of ['Bash', 'PowerShell', 'Monitor']) expect(face(tool, input)).toContain('# then check\nEVIL -rf ~/x');
  });

  it('attributes the description to the agent and keeps the danger warning beside it', () => {
    const text = face('Bash', { command: 'rm -rf ~/x', description: 'List files' });
    expect(text).toContain('deletes files recursively');
    expect(text).toMatch(/The agent says:?\s*“List files”/);
    expect(face('PowerShell', { command: 'Remove-Item -Recurse -Force ~/x' })).toContain('deletes files recursively');
  });

  it('makes the characters that would hide or reorder text visible', () => {
    const text = face('Bash', { command: 'git status \u202Etac\u200B x\rEVIL' });
    expect(text).toContain('⟨U+202E⟩');
    expect(text).toContain('⟨U+200B⟩');
    expect(text).toMatch(/x⟨U\+000D⟩\nEVIL/);
  });
});
