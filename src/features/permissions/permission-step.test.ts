import { describe, expect, it } from 'vitest';
import type { PermissionAsk } from '../../../contract/permission-guardrails';
import { askCodeSurface } from './permission-code';
import { askStep } from './permission-step';

function step(over: Partial<PermissionAsk>) {
  const ask: PermissionAsk = { toolName: 'Bash', summary: '', inputJson: '', cwd: '/repo', pattern: '', patternLabel: '', ...over };
  return askStep(askCodeSurface(ask), ask.toolName);
}

describe('askStep (Figma T1: "Wants to run")', () => {
  it('leads a command with "Wants to run" and the whole command', () => {
    expect(step({ inputJson: '{"command":"git push origin main"}' })).toEqual({ verb: 'Wants to run', target: 'git push origin main' });
    expect(step({ toolName: 'PowerShell', summary: 'Get-ChildItem' })).toEqual({ verb: 'Wants to run', target: 'Get-ChildItem' });
  });

  it('names an edit by its file and a fetch by its URL', () => {
    expect(step({ toolName: 'Edit', inputJson: '{"file_path":"a.ts","old_string":"a","new_string":"b"}' })).toEqual({
      verb: 'Wants to edit',
      target: 'a.ts',
    });
    expect(step({ toolName: 'WebFetch', inputJson: '{"url":"https://x.dev/a"}' })).toEqual({ verb: 'Wants to fetch', target: 'https://x.dev/a' });
  });

  it('names any other tool, and never leaves the row blank', () => {
    expect(step({ toolName: 'mcp__db__query', summary: 'select 1' })).toEqual({ verb: 'Wants to use', target: 'mcp__db__query' });
    expect(step({ toolName: '' }).target).toBe('tool');
  });
});
