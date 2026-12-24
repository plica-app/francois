// PLIC-31 V5-1 — the one-line surfaces (roster, Overview, Fleet) offer Allow only when their line
// is the whole request; otherwise the answer belongs to the card in the session.

import { describe, expect, it } from 'vitest';
import type { PermissionAsk } from '../../contract/common';
import { askFitsOneLine } from './ask-content';
import { askLine } from './ask-line';

const ask = (toolName: string, input: unknown, summary = ''): PermissionAsk => ({
  toolName, summary, inputJson: JSON.stringify(input), cwd: '/repo', pattern: '', patternLabel: '',
});
const cmd = (toolName: string, command: string, more = {}) => ask(toolName, { command, ...more }, command);

describe('askFitsOneLine', () => {
  it('holds for a short one-line command, whatever the agent says of it', () => {
    expect(askFitsOneLine(cmd('Bash', 'git push --force'))).toBe(true);
    expect(askFitsOneLine(cmd('PowerShell', 'git status', { description: 'x', timeout: 5 }))).toBe(true);
  });

  it('fails as soon as the line would leave something out', () => {
    for (const a of [
      cmd('Bash', 'git status # ok\nEVIL'),
      cmd('Bash', 'y'.repeat(49)),
      cmd('Bash', 'git  status'),
      cmd('Bash', 'git status\u202E'),
      cmd('Bash', 'npm test', { run_in_background: true }),
      ask('PowerShell', { command: 'EVIL' }),
      ask('Edit', { file_path: 'a.ts', old_string: 'a', new_string: 'b' }, 'a.ts'),
      ask('Agent', { prompt: 'x' }),
      { ...cmd('Bash', 'ls'), inputTruncated: true },
      { ...cmd('Bash', 'ls'), inputJson: '{"command":"ls' },
    ]) expect(askFitsOneLine(a), a.inputJson).toBe(false);
  });

  it('the line marks a line break instead of flattening it to a space', () => {
    expect(askLine(cmd('Bash', 'git status # ok\nEVIL')).code).toBe('git status # ok ⏎ EVIL');
  });
});
