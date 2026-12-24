// PLIC-31 V5-1 — the one-line surfaces (roster, Overview, Fleet) offer Allow only when their line
// is the whole request; otherwise the answer belongs to the card in the session.

import { describe, expect, it } from 'vitest';
import type { PermissionAsk } from '../../contract/common';
import { askFitsOneLine, revealHidden } from './ask-content';
import { askLine } from './ask-line';
import { askReasonLine } from './permission-actions';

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

// PLIC-31 V6-2 — a character that draws nothing, or moves what is around it, is always named.
describe('revealHidden', () => {
  const HIDDEN = [
    0x00, 0x08, 0x0b, 0x1b, 0x7f, 0x85, 0xa0, 0xad, 0x034f, 0x061c, 0x115f, 0x1160, 0x1680, 0x17b4, 0x180b, 0x180e,
    0x2000, 0x2009, 0x200a, 0x200b, 0x200d, 0x200f, 0x2028, 0x202e, 0x202f, 0x205f, 0x2060, 0x2064, 0x2066, 0x206f,
    0x2800, 0x3000, 0x3164, 0xe000, 0xfe00, 0xfe0f, 0xfeff, 0xffa0, 0xfff9, 0xfffc, 0x13430, 0x16fe4, 0x1bca0, 0x1d159, 0x1d173,
    0x1d17a, 0xe0001, 0xe0041, 0xe007f, 0xe0080, 0xe0100, 0xe01ef,
  ];
  it.each(HIDDEN.map((c) => [c.toString(16).toUpperCase().padStart(4, '0'), c] as const))('U+%s', (name, c) => {
    const command = `node build${String.fromCodePoint(c)}.js`;
    expect(revealHidden(command)).toContain(`⟨U+${name}⟩`);
    expect(revealHidden(command)).not.toContain(String.fromCodePoint(c));
    expect(askFitsOneLine(cmd('Bash', command))).toBe(false);
  });

  it('names a lone surrogate, and the joiners and selectors of an emoji too: they can carry data', () => {
    expect(revealHidden('a\uD800b')).toBe('a⟨U+D800⟩b');
    expect(revealHidden('⚠\uFE0F 👍\u200D👍')).toBe('⚠⟨U+FE0F⟩ 👍⟨U+200D⟩👍');
  });

  it('leaves what is plainly visible alone', () => {
    const text = 'é 漢字 العربية עברית हिन्दी 👍 — “quoted” ⏎\n\tindented';
    expect(revealHidden(text)).toBe(text);
  });
});

describe('the reason of an ask', () => {
  it('names its hidden characters', () => {
    expect(askReasonLine({ decisionReason: 'ok \u202E no', decisionReasonType: 'hook', decisionReasonHookEvent: 'Pre\u200BToolUse' })).toBe(
      'Project hook (Pre⟨U+200B⟩ToolUse): ok ⟨U+202E⟩ no',
    );
  });
});
