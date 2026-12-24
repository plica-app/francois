// PLIC-31 V5-1 — what a parked approval would really do, read off its whole input: the part a card
// leads with, every other argument beside it, and whether anything is missing. Shared by the
// transcript's card (features/permissions) and the one-line surfaces that answer an ask inline
// (roster, Overview, Fleet), so no surface offers Allow on something it did not show.

import type { PermissionAsk } from '../../contract/common';

type Input = Record<string, unknown>;

/** One argument of the call, as shown. */
export interface AskField {
  key: string;
  value: string;
}

/** Tools whose `command` runs in a shell. */
export const SHELL_TOOLS: ReadonlySet<string> = new Set(['Bash', 'PowerShell', 'Monitor']);

/** Tools whose `description` is the agent's own words about the call, not something it does. */
const DESCRIBED_TOOLS: ReadonlySet<string> = new Set([...SHELL_TOOLS, 'Agent', 'Task']);

/** Options that say nothing when they are off, on Claude Code's own tools only. */
const OFF_BY_DEFAULT: Record<string, readonly string[]> = {
  Bash: ['run_in_background', 'dangerouslyDisableSandbox'],
  PowerShell: ['run_in_background', 'dangerouslyDisableSandbox'],
  Monitor: ['persistent'],
  Agent: ['run_in_background'],
  Task: ['run_in_background'],
  Edit: ['replace_all'],
};

/**
 * PLIC-31 V6-2: every character that draws nothing, looks like a plain space, or moves what is
 * around it — by Unicode property, so a new one is covered without being listed. `C` is controls,
 * formats (bidirectional overrides, tags), surrogates, private and unassigned; `Z` is separators;
 * then the variation selectors and fillers (default-ignorable). The rest draw a blank although no
 * property says so: Braille blank, a null note head, the Khitan filler. U+FFFC stands for an object
 * that is not there: the app's fonts have no glyph for it, so what it looks like is up to the
 * system's (a tiny "OBJ" frame on Windows). Nothing is excused, the
 * joiner and the selector inside an emoji included: a row of them can carry data out unseen.
 */
const HIDDEN = /(?![ \n\t])(?:[\p{C}\p{Z}\p{Default_Ignorable_Code_Point}\u2800\uFFFC]|\u{1D159}|\u{16FE4})/gu;

/**
 * `text` with each hidden character spelled out as `⟨U+202E⟩`. A lone carriage return ends a line
 * for PowerShell, so it ends one here too.
 */
export function revealHidden(text: string): string {
  return text.replace(/\r\n/g, '\n').replace(HIDDEN, (c) => {
    const mark = `⟨U+${c.codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}⟩`;
    return c === '\r' || c === '\u2028' || c === '\u2029' || c === '\u0085' ? `${mark}\n` : mark;
  });
}

/** For a name set inside a sentence or a list: a line break or a tab in it is named as well. */
export function revealInline(text: string): string {
  return revealHidden(text).replace(/[\n\t]/g, (c) => (c === '\n' ? '⟨U+000A⟩' : '⟨U+0009⟩'));
}

function parsed(inputJson: string): { value: unknown; ok: boolean } {
  if (inputJson.trim() === '') return { value: {}, ok: true };
  try {
    return { value: JSON.parse(inputJson) as unknown, ok: true };
  } catch {
    return { value: {}, ok: false };
  }
}

const isInput = (v: unknown): v is Input => typeof v === 'object' && v !== null && !Array.isArray(v);

/** True when the ask holds the whole request. Anything else must not be allowed. */
export function askIsWhole(ask: PermissionAsk): boolean {
  if (ask.inputTruncated === true || !parsed(ask.inputJson).ok) return false;
  // Nothing at all to show: no input, no summary.
  return ask.inputJson.trim() !== '' || ask.summary.trim() !== '';
}

/** What the agent itself says the call does; '' when it says nothing. */
export function askDescription(ask: PermissionAsk): string {
  const { value } = parsed(ask.inputJson);
  if (!DESCRIBED_TOOLS.has(ask.toolName) || !isInput(value) || typeof value.description !== 'string') return '';
  return revealHidden(value.description.trim());
}

function shown(value: unknown): string {
  if (value === '') return '(empty)';
  return revealHidden(typeof value === 'string' ? value : (JSON.stringify(value, null, 2) ?? String(value)));
}

/**
 * Every argument of the call except those in `consumed` (the card already shows them) and the
 * agent's own description. An option of a known tool that is off is left out; nothing else is.
 */
export function askFields(ask: PermissionAsk, consumed: readonly string[]): AskField[] {
  const { value, ok } = parsed(ask.inputJson);
  if (!ok) return [{ key: 'input', value: revealHidden(ask.inputJson) }];
  if (!isInput(value)) return [{ key: 'input', value: shown(value) }];
  const off = OFF_BY_DEFAULT[ask.toolName] ?? [];
  return Object.entries(value)
    .filter(([key, v]) => {
      if (consumed.includes(key)) return false;
      if (key === 'description' && DESCRIBED_TOOLS.has(ask.toolName) && typeof v === 'string') return false;
      return !(off.includes(key) && v === false);
    })
    .map(([key, v]) => ({ key: revealHidden(key), value: shown(v) }));
}

/** The longest line the one-line surfaces print whole (lib/ask-line). */
export const ONE_LINE_MAX = 48;

/**
 * True when one printed line — the command itself, `max` characters at most — is the whole of the
 * request. Only then may a surface that shows that line offer Allow. An edit, a subagent, a web
 * request always need the card: their line names them without saying what they do.
 */
export function askFitsOneLine(ask: PermissionAsk, max: number = ONE_LINE_MAX): boolean {
  if (!askIsWhole(ask) || !SHELL_TOOLS.has(ask.toolName)) return false;
  const { value } = parsed(ask.inputJson);
  if (!isInput(value) || typeof value.command !== 'string') return false;
  const command = value.command;
  const oneLine = command !== '' && command.replace(/\s+/g, ' ').trim() === command;
  if (!oneLine || command !== ask.summary || command.length > max || revealHidden(command) !== command) return false;
  return askFields(ask, ['command', 'timeout', 'timeout_ms']).length === 0;
}
