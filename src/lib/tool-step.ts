// How one tool call reads as a step: its verb, its clock, its result. The transcript's tool rows
// (T1, features/conversation/Block.tsx) and the fleet's running cards (session-steps.ts) say it in
// the same words.

import type { ToolResultTone } from '../../contract/common';

// ---------- FRAN-45 (TC-4): the step thread's words ----------

/** Tools whose in-flight step is a command being run rather than a file being touched. */
const SHELL_TOOLS = new Set(['Bash', 'PowerShell']);

export function isShellTool(tool: string): boolean {
  return SHELL_TOOLS.has(tool);
}

/**
 * The verb a step row leads with. A settled step is named by its tool
 * (`Read`, `Edit`); a shell command still in flight says `Running`, which is
 * what the reader actually wants to know about it (Figma "Step / Running").
 */
export function stepVerb(tool: string, live: boolean): string {
  return live && isShellTool(tool) ? 'Running' : tool;
}

/**
 * The clock a running step shows at its right edge: `0:12`, `12:04`,
 * `1:02:03`. Minutes unpadded — the figure sits in a column of `176 lines` and
 * `+11 −6`, where a leading zero is noise.
 */
export function formatStepElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const s = total % 60;
  const m = Math.floor(total / 60) % 60;
  const h = Math.floor(total / 3600);
  const pad = (x: number) => String(x).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${Math.floor(total / 60)}:${pad(s)}`;
}

// ---------- FRAN-59: the target in a narrow pane ----------

/** Tools whose summary IS a path (tools.rs `summary_file_path`, and the other runtimes' same names). */
const FILE_TOOLS = new Set(['Read', 'Edit', 'MultiEdit', 'Write', 'NotebookEdit']);

/** Codex names several files as `src/a.ts +2 more`: the tail stays. */
const PATH_SUMMARY = /^(.*?)( \+\d+ more)?$/;

/** `services/billing/src/charge.ts` → `charge.ts`. A path with no name to keep is returned whole. */
export function fileName(path: string): string {
  return /[^/\\]+$/.exec(path)?.[0] ?? path;
}

/**
 * What a step names in a compact pane: the file, not the way to it. The caller keeps the full
 * summary in the tooltip. Anything but a file tool's target — a command, a pattern — is untouched.
 */
export function compactTarget(tool: string, summary: string): string {
  if (!FILE_TOOLS.has(tool)) return summary;
  const m = PATH_SUMMARY.exec(summary);
  return m === null ? summary : fileName(m[1]!) + (m[2] ?? '');
}

// ---------- how it ended ----------

/** Codex's non-zero exit meta (`exit 1`, `exit -9`); a clean command never says `exit 0`. */
const FAILED_EXIT_META = /^exit -?(?!0$)\d+$/;

/** Whether a meta that came with no tone says the call failed. Matched whole: a meta can be prose. */
export function isFailedMeta(meta: string): boolean {
  return meta === 'error' || meta === 'failed' || FAILED_EXIT_META.test(meta);
}

// ---------- tool rows (9a: the result is chips, not a trailing sentence) ----------

/** 'hook': the tag of a hook refusal, beside the target; 'reason': its text, on a line of its own. */
export type ToolChipTone = 'add' | 'del' | 'error' | 'warn' | 'plain' | 'hook' | 'reason';

export interface ToolChip {
  tone: ToolChipTone;
  text: string;
  /** Hover text. */
  title?: string;
}

/** The core's edit/multi-edit meta — `+88 −140`, U+2212 minus (tools.rs). */
const LINE_CHANGE_META = /^\+(\d+)\s+[−-](\d+)$/;

/**
 * Turn a tool block's `meta` into the row's right-hand chips.
 *
 * Only the line-change meta fans out, into a green added chip and a red removed
 * one — that is the shape 9a draws, and the only meta whose two halves mean
 * different things. Everything else stays ONE chip: `7 matches · 3 files` is a
 * single sentence about a single result, and splitting it on the separator
 * would make the row look like two unrelated outcomes.
 */
export function toolResultChips(meta: string | undefined, resultTone?: ToolResultTone): ToolChip[] {
  if (meta === undefined || meta === '') return [];
  // hook-diagnostics: the core says outright when a result failed, and when a
  // PreToolUse hook refused it (meta = the reason's first line). Those win
  // over every wording rule below — a refusal reason rarely says "error".
  if (resultTone === 'hookRefusal') {
    return [
      // FRAN-51: a refusal is the project's rule at work, not an agent failure.
      { tone: 'hook', text: 'blocked by hook', title: 'Refused by a PreToolUse hook' },
      // 'refused' is the core's word for a hook that gave no reason.
      { tone: 'reason', text: meta === 'refused' ? 'PreToolUse hook refused this call' : `PreToolUse hook refused: ${meta}` },
    ];
  }
  if (resultTone === 'error') return [{ tone: 'error', text: meta }];
  const change = LINE_CHANGE_META.exec(meta);
  if (change !== null) {
    return [
      { tone: 'add', text: `+${change[1]}` },
      // Normalized to the core's U+2212, so an ASCII minus never renders at a
      // different width from the added chip beside it.
      { tone: 'del', text: `−${change[2]}` },
    ];
  }
  // pi-transcript-events: a runtime tool call that never settled cleanly —
  // 'cancelled' (the user/session stopped it) or 'unknown' (the runtime never
  // reported a terminal state) — reads as neither a failure nor an ordinary
  // result: 'error' would overstate it, 'plain' would hide it next to a
  // genuine success. Matched WHOLE, unlike the error rule above: these are the
  // two words `runtimeToolStatusLabel` writes and nothing else, while a Claude
  // meta is free-form (tools.rs gives a Task row the first line of the
  // subagent's own result) and must not turn amber for mentioning one.
  let tone: ToolChipTone = 'plain';
  if (/\b(error|failed|failure)\b/i.test(meta)) tone = 'error';
  else if (meta === 'cancelled' || meta === 'unknown') tone = 'warn';
  return [{ tone, text: meta }];
}
