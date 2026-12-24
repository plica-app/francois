// FRAN-51 — a pending approval as a step of the transcript's thread (Figma T1 ·
// "Step / Wants to run" 373:37467): the verb says what kind of ask it is, the
// target what it is about. Pure, off the code surface the block already derives.

import { isShellTool } from '../../lib/tool-step';
import type { CodeSurface } from './permission-code';

export interface AskStep {
  verb: string;
  target: string;
}

export function askStep(surface: CodeSurface, toolName: string): AskStep {
  switch (surface.kind) {
    case 'command':
      return { verb: 'Wants to run', target: surface.tokens.map((t) => t.text).join(' ') };
    case 'diff':
      return { verb: 'Wants to edit', target: surface.header.context };
    case 'fetch':
      return { verb: 'Wants to fetch', target: `${surface.scheme}${surface.host}${surface.path}` };
    default:
      // A shell the surface has no tokens for (PowerShell) is still a command.
      if (isShellTool(toolName)) return { verb: 'Wants to run', target: surface.text };
      return { verb: 'Wants to use', target: toolName || surface.text };
  }
}
