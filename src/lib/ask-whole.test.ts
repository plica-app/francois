// PLIC-31 — how a text that comes from a request is made safe to print.

import { describe, expect, it } from 'vitest';
import type { PermissionAsk } from '../../contract/common';
import { firstLine, revealHidden, shortName } from './ask-content';
import { askLine } from './ask-line';
import { askReasonLine } from './permission-actions';

const ask = (toolName: string, input: unknown, summary = ''): PermissionAsk => ({
  toolName, summary, inputJson: JSON.stringify(input), cwd: '/repo', pattern: '', patternLabel: '',
});
const cmd = (toolName: string, command: string, more = {}) => ask(toolName, { command, ...more }, command);

describe('the line that names an ask', () => {
  it('marks a line break instead of flattening it to a space', () => {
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

// PLIC-31 V9-1 — marks piled on a letter draw over the lines around it.
describe('piled marks', () => {
  it('are named from the third in a row on', () => {
    expect(revealHidden('a\u0301\u0302\u0305b')).toBe('a\u0301\u0302⟨U+0305⟩b');
    expect(revealHidden(`-${'\u0332'.repeat(12)}`)).toBe(`-\u0332\u0332${'⟨U+0332⟩'.repeat(10)}`);
    expect(revealHidden('a\u20DD\u0489\u0301')).toBe('a\u20DD\u0489⟨U+0301⟩');
  });

  it('are named when they are on no letter: at the start, after a space or a line break', () => {
    expect(revealHidden('\u0305a \u0305\n\u0305')).toBe('⟨U+0305⟩a ⟨U+0305⟩\n⟨U+0305⟩');
  });

  it('are left alone where a language uses them', () => {
    const text = 'Việt Nam, e\u0302\u0301, हिन्दी, ภาษาไทยที่นี่, الْعَرَبِيَّةُ, שָׁלוֹם';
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

describe('what stands by the buttons', () => {
  it('is the first line that says something', () => {
    expect(firstLine('\n  \n# run the tests\n  node evil.js\necho ok')).toBe('node evil.js');
    expect(firstLine('# only a comment')).toBe('# only a comment');
    expect(firstLine('')).toBe('');
    expect(firstLine('x'.repeat(500))).toHaveLength(160);
  });

  it('is a session name that cannot push the rest away (V10-4)', () => {
    expect(shortName('mission\u202E PLIC-31')).toBe('mission⟨U+202E⟩ PLIC-31');
    expect([...shortName('👍'.repeat(500))]).toHaveLength(64);
  });
});
