// What a parked approval asks for, split into a lead and the thing itself, because the thing is
// set as CODE ("Wants to run `git push --force`") and the lead is not. Shared by every surface
// that answers an approval inline — the roster's card (design 12b), the Overview's approval card
// and the orchestrator's Fleet card (FR-22) — so they all print the same ask.

import type { PermissionAsk } from '../../contract/common';
import { ONE_LINE_MAX, revealHidden } from './ask-content';
import { basename } from './path';

export interface AskLine {
  /** Prose, ends without punctuation: 'Wants to run'. */
  lead: string;
  /** The thing being asked for, set as code. '' ⇒ render the lead alone. */
  code: string;
}

/** Lead phrasing per tool. The unlisted long tail names the tool instead of
 *  inventing a verb for it — 'Wants to use Playwright' is honest, 'wants to
 *  run' would not be. */
const ASK_LEAD: Record<string, string> = {
  Bash: 'Wants to run',
  PowerShell: 'Wants to run',
  Monitor: 'Wants to run',
  Read: 'Wants to read',
  Edit: 'Wants to edit',
  MultiEdit: 'Wants to edit',
  Write: 'Wants to write',
  NotebookEdit: 'Wants to edit',
  WebFetch: 'Wants to fetch',
  WebSearch: 'Wants to search',
  Grep: 'Wants to search',
  Glob: 'Wants to search',
};

/** Tools whose summary is a path — shortened to the leaf, like the activity line. */
const PATH_TOOLS = new Set(['Read', 'Edit', 'MultiEdit', 'Write', 'NotebookEdit']);

/** Whether this line says it all is `askFitsOneLine`'s call; a surface that says no offers no Allow. */
const MAX_CODE = ONE_LINE_MAX;

export function askLine(ask: PermissionAsk): AskLine {
  const tool = ask.toolName.trim();
  const lead = ASK_LEAD[tool] ?? `Wants to use ${revealHidden(tool) || 'a tool'}`;
  // A line break is marked, not flattened: a second command must not read as the end of a comment.
  const flat = revealHidden(ask.summary.trim()).replace(/\s*\n\s*/g, ' ⏎ ').replace(/\s+/g, ' ');
  if (flat === '') return { lead, code: '' };
  const text = PATH_TOOLS.has(tool) ? (basename(flat) || flat) : flat;
  return { lead, code: text.length > MAX_CODE ? `${text.slice(0, MAX_CODE - 1)}…` : text };
}
