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

const pictographic = /\p{Extended_Pictographic}/u;

/**
 * `text` with every character that would hide or reorder what is around it spelled out as
 * `⟨U+202E⟩`: controls, zero-width characters, bidirectional overrides, tag characters. A lone
 * carriage return ends a line for PowerShell, so it ends one here too.
 */
export function revealHidden(text: string): string {
  return text
    .replace(/\r\n/g, '\n')
    .replace(
      // eslint-disable-next-line no-control-regex, no-misleading-character-class -- naming them is the point
      /[\u0000-\u0008\u000B-\u001F\u007F-\u009F\u00AD\u061C\u115F\u1160\u17B4\u17B5\u180B-\u180E\u200B-\u200F\u2028-\u202E\u2060-\u206F\u3164\uFEFF\uFFA0\uFFF9-\uFFFB\u{E0000}-\u{E007F}]/gu,
      (c, at: number, all: string) => {
        // The joiner inside an emoji is part of the emoji.
        if (c === '\u200D' && pictographic.test(String.fromCodePoint(all.codePointAt(at + 1) ?? 0))) return c;
        const mark = `⟨U+${c.codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}⟩`;
        return c === '\r' || c === '\u2028' || c === '\u2029' || c === '\u0085' ? `${mark}\n` : mark;
      },
    );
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
