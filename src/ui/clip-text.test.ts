// PLIC-31 V9-1 — which letters go in a box that cuts what they draw outside of their line.

import { describe, expect, it } from 'vitest';
import { textParts } from './ClipText';

const joined = (text: string) => textParts(text).map((p) => p.text).join('');

describe('textParts', () => {
  it('leaves plain text in one piece', () => {
    expect(textParts('git status\n\tx')).toEqual([{ text: 'git status\n\tx', boxed: false }]);
    expect(textParts('')).toEqual([]);
  });

  it('boxes every letter that carries a mark, with it, and every one that is not plain', () => {
    expect(textParts('a-\u0332b')).toEqual([{ text: 'a', boxed: false }, { text: '-\u0332', boxed: true }, { text: 'b', boxed: false }]);
    expect(textParts('x\uFDFD')[1]).toEqual({ text: '\uFDFD', boxed: true });
  });

  it('keeps the boxes short, so that the text still wraps, and loses nothing', () => {
    const text = `#${'-\u0332\u033F'.repeat(40)}\n漢字かな交じり文の長い一行\r⟨U+202E⟩ \u0305`;
    expect(joined(text)).toBe(text);
    for (const p of textParts(text)) {
      if (!p.boxed) continue;
      expect([...p.text.normalize('NFC')].length).toBeLessThanOrEqual(18);
      expect(p.text).not.toContain('\n');
    }
  });
});
