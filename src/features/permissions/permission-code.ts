// design 9b — what is being approved is set as CODE, not prose. The old card
// stated the call as a sentence (`Bash(rm -rf node_modules && npm ci)`) plus a
// second line of context; 9b replaces both with one inset surface: a header
// answering *what language or channel*, *where*, and *how big the blast radius
// is*, then the thing itself — a tokenized command, a request line, or a real
// diff.
//
// Pure derivation from PermissionAsk, so every rule below is unit-testable
// without the DOM. Nothing here crosses IPC: the ask already carries the whole
// tool input as JSON (contract/common.ts PermissionAsk.inputJson).

import type { PermissionAsk } from '../../../contract/common';
import { SHELL_TOOLS, askDescription, askFields, askIsWhole, revealHidden, type AskField } from '../../lib/ask-content';
import { diffRows, editHunks, parseInput, str, type DiffRow } from '../../lib/edit-diff';
import { highlightShell, type SyntaxToken } from '../../lib/shell-syntax';

// ---------- shape ----------

export interface CodeSurfaceHeader {
  /** Left, uppercase: the interpreter or channel — `bash`, `typescript`, `network`. */
  language: string;
  /** The where: a working directory for a command, a file path for an edit. '' when there is none. */
  context: string;
  /** Right: how big the blast radius is. null when there is nothing to warn about. */
  blast: string | null;
  /** What the agent says the call does — its words, never a stand-in for `blast`. '' when it says nothing. */
  said: string;
  /** Right: an edit's line counts, which take the blast slot on a diff surface. */
  counts: { added: number; removed: number } | null;
}

/**
 * PLIC-31 V5-1: together, `body` and `fields` hold EVERY argument of the call (ask-shown.test.ts),
 * so the folded card already says all that Allow would do.
 */
export type CodeSurface = {
  header: CodeSurfaceHeader;
  /** The arguments the body does not show. */
  fields: AskField[];
  /** False when the ask does not hold the whole request: it cannot be allowed. */
  whole: boolean;
} & CodeSurfaceBody;

export type CodeSurfaceBody =
  /** The tokens' texts, joined, are the command. */
  | { kind: 'command'; tokens: SyntaxToken[] }
  | { kind: 'fetch'; method: string; scheme: string; host: string; path: string }
  | { kind: 'diff'; rows: DiffRow[] }
  | { kind: 'plain'; text: string };

/** Past this a command is set in one colour: thousands of spans would only slow the card. */
const MAX_COLOURED = 20_000;

// ---------- blast radius ----------

/**
 * The closed set of destructive shapes the header names. Deliberately small and
 * literal: this slot exists so the risk is legible BEFORE the command is read,
 * and a speculative warning on an ordinary command would train the reader to
 * ignore the slot entirely. Anything not on this list says nothing.
 */
const BLAST_PATTERNS: { re: RegExp; note: string }[] = [
  { re: /(^|\s)sudo(\s|$)/, note: 'runs as root' },
  { re: /\b(curl|wget)\b[^|]*\|\s*(ba)?sh\b/, note: 'runs a downloaded script' },
  { re: /\bgit\s+push\b.*(--force|--force-with-lease|\s-f\b)/, note: 'rewrites remote history' },
  { re: /\bgit\s+reset\b.*--hard\b/, note: 'discards uncommitted changes' },
  { re: /\bgit\s+clean\b.*-[a-z]*f/, note: 'deletes untracked files' },
  { re: /\brm\b[^|;&]*\s-[a-z]*r/, note: 'deletes files recursively' },
  { re: /\b(remove-item|ri|del|erase|rd|rmdir)\b[^|;&]*\s(-r|\/s)/i, note: 'deletes files recursively' },
  { re: /\b(iex|invoke-expression)\b/i, note: 'runs text as a script' },
  { re: /\b(powershell|pwsh)(\.exe)?\b[^|;&]*\s-e(c|nc\w*)?\s/i, note: 'runs an encoded script' },
];

/** Every shape found: one warning must not hide another. */
function blastRadius(command: string): string | null {
  const notes = new Set(BLAST_PATTERNS.filter(({ re }) => re.test(command)).map(({ note }) => note));
  return notes.size > 0 ? [...notes].join(' · ') : null;
}

// ---------- language ----------

const LANGUAGE_BY_EXT: Record<string, string> = {
  ts: 'typescript',
  tsx: 'typescript',
  mts: 'typescript',
  cts: 'typescript',
  js: 'javascript',
  jsx: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  rs: 'rust',
  py: 'python',
  rb: 'ruby',
  go: 'go',
  java: 'java',
  kt: 'kotlin',
  swift: 'swift',
  c: 'c',
  h: 'c',
  cpp: 'c++',
  cc: 'c++',
  cs: 'c#',
  php: 'php',
  css: 'css',
  scss: 'scss',
  html: 'html',
  json: 'json',
  md: 'markdown',
  sh: 'shell',
  bash: 'shell',
  ps1: 'powershell',
  sql: 'sql',
  toml: 'toml',
  yml: 'yaml',
  yaml: 'yaml',
  xml: 'xml',
};

/**
 * What the header calls the file. Falls back to the bare extension — an unknown
 * extension still tells the reader more than `text` does — and to `text` for a
 * file with no extension at all.
 */
export function fileLanguage(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? '';
  const dot = name.lastIndexOf('.');
  if (dot <= 0 || dot === name.length - 1) return 'text';
  const ext = name.slice(dot + 1).toLowerCase();
  return LANGUAGE_BY_EXT[ext] ?? ext;
}

// ---------- the surface ----------

const FETCH_TOOLS = ['WebFetch', 'Fetch', 'WebSearch'];
const EDIT_TOOLS = ['Edit', 'MultiEdit', 'Write', 'NotebookEdit'];

/** The argument a tool with no surface of its own is about; the others follow as fields. */
const LEAD_KEY: Record<string, string> = {
  Agent: 'prompt',
  Task: 'prompt',
  Workflow: 'script',
  Skill: 'skill',
  WebSearch: 'query',
};

/** FR-20/9b: the ask, rendered as the code surface the card sets it in. */
export function askCodeSurface(ask: PermissionAsk): CodeSurface {
  const input = parseInput(ask.inputJson);
  const header = { language: '', context: '', blast: null, said: askDescription(ask), counts: null };
  const rest = (...consumed: string[]) => ({ fields: askFields(ask, consumed), whole: askIsWhole(ask) });

  if (SHELL_TOOLS.has(ask.toolName) || ask.toolName === 'BashOutput') {
    const command = str(input, 'command') || ask.summary;
    // A Monitor may watch something other than a command: then its fields say what.
    if (command !== '') {
      const text = revealHidden(command);
      return {
        kind: 'command',
        header: {
          ...header,
          language: ask.toolName === 'PowerShell' ? 'powershell' : 'bash',
          context: revealHidden(ask.cwd),
          blast: blastRadius(command),
        },
        ...rest(...(str(input, 'command') !== '' ? ['command'] : [])),
        tokens: text.length > MAX_COLOURED ? [{ tone: 'plain', text }] : highlightShell(text),
      };
    }
  }

  if (FETCH_TOOLS.includes(ask.toolName)) {
    const url = str(input, 'url') || (/^https?:\/\//.test(ask.summary) ? ask.summary : '');
    const parts = splitUrl(revealHidden(url));
    // A tool with no URL is not a request line — a search query set as one
    // would invent a host that was never contacted.
    if (parts !== null) {
      return {
        kind: 'fetch',
        header: { ...header, language: 'network', blast: fetchWarning(url, parts) },
        ...rest('url', ...(str(input, 'method') !== '' ? ['method'] : [])),
        method: str(input, 'method').toUpperCase() || 'GET',
        ...parts,
      };
    }
  }

  if (EDIT_TOOLS.includes(ask.toolName)) {
    const pathKey = str(input, 'file_path') !== '' ? 'file_path' : 'notebook_path';
    const path = revealHidden(str(input, pathKey));
    const windows = endsInCrlf(input, EDIT_KEYS[ask.toolName]!);
    const hunks = editHunks(ask.toolName, windows ? withoutCr(input) : input);
    if (path !== '' && hunks.length > 0) {
      const added = hunks.reduce((n, h) => n + h.added.length, 0);
      const removed = hunks.reduce((n, h) => n + h.removed.length, 0);
      // A MultiEdit's own per-edit options are in no row: its raw edits are then shown too.
      const perEdit = Array.isArray(input.edits) && input.edits.some((e) => (e as { replace_all?: unknown } | null)?.replace_all === true);
      return {
        kind: 'diff',
        header: { ...header, language: fileLanguage(path), context: path, counts: { added, removed } },
        ...rest(pathKey, ...(perEdit ? [] : EDIT_KEYS[ask.toolName]!)),
        rows: [
          ...(windows ? [{ kind: 'elision', text: 'Every line ends the Windows way (CRLF)' } as const] : []),
          // A row is one line: a carriage return at its end is named, without a blank line after it.
          ...diffRows(hunks, Infinity).map((r) => ({ ...r, text: revealHidden(r.text).replace(/\n$/, '') })),
        ],
      };
    }
  }

  const leadKey = LEAD_KEY[ask.toolName] ?? '';
  const lead = str(input, leadKey);
  // Never empty: a tool that exposes no one-liner still states its own name,
  // so the surface is never a blank box asking for a decision.
  const text = revealHidden(lead || ask.summary || ask.toolName || 'tool');
  return {
    kind: 'plain',
    header: { ...header, language: ask.toolName.toLowerCase() || 'tool', context: revealHidden(ask.cwd) },
    // The one-liner is often one of the arguments: said twice rather than left out (V10-6).
    ...rest(...(lead !== '' ? [leadKey] : [])),
    text,
  };
}

/** What an edit's diff already shows. */
const EDIT_KEYS: Record<string, string[]> = {
  Edit: ['old_string', 'new_string'],
  MultiEdit: ['edits'],
  Write: ['content'],
  NotebookEdit: ['new_source'],
};

const texts = (v: unknown): string[] => (typeof v === 'string' ? [v] : typeof v === 'object' && v !== null ? Object.values(v).flatMap(texts) : []);

/** V10-7: every line break of the edit, old text and new, is a CRLF. Mixed or changed ones are not said once. */
function endsInCrlf(input: Record<string, unknown>, keys: readonly string[]): boolean {
  const all = keys.flatMap((k) => texts(input[k]));
  return all.some((t) => t.includes('\n')) && all.every((t) => !/(^|[^\r])\n/.test(t));
}
const withoutCr = (input: Record<string, unknown>): Record<string, unknown> =>
  JSON.parse(JSON.stringify(input), (_, v: unknown) => (typeof v === 'string' ? v.replace(/\r\n/g, '\n') : v)) as Record<string, unknown>;

/** What is repeated beside the buttons once the box is scrolled: which command, which address, which file. */
export function surfaceLead(surface: CodeSurface): string {
  switch (surface.kind) {
    case 'command':
      // Comments run nothing: the first line that does is the one to repeat.
      return surface.tokens.map((t) => t.text).join('').replace(/^(?:[ \t]*(?:#.*)?\n)+/, '');
    case 'fetch':
      return `${surface.method} ${surface.scheme}${surface.host}${surface.path}`;
    case 'diff':
      return surface.header.context;
    default:
      return surface.text;
  }
}

function splitUrl(url: string): { scheme: string; host: string; path: string } | null {
  const m = /^(https?:\/\/)([^/?#]+)(.*)$/.exec(url);
  if (m === null) return null;
  return { scheme: m[1]!, host: m[2]!, path: m[3]! };
}

/**
 * What the address does not say by itself. The site it reaches is read the way the request reads it:
 * `https://docs.example@other.example/`, a backslash, look-alike letters or a number for an address
 * all lead elsewhere than the text suggests.
 */
function fetchWarning(url: string, shown: { scheme: string; host: string }): string | null {
  const notes: string[] = [];
  try {
    const { host } = new URL(url);
    const plain = shown.host.toLowerCase().replace(shown.scheme === 'http://' ? /:80$/ : /:443$/, '');
    if (host !== plain) notes.push(`goes to ${host}`);
  } catch {
    notes.push('not a valid address');
  }
  if (shown.scheme === 'http://') notes.push('unencrypted request');
  return notes.length > 0 ? notes.join(' · ') : null;
}

/**
 * 9b: the legend qualifies what kind of ask this is — `Permission · edit`. A
 * command stays bare `Permission`: it is the default ask, and naming it would
 * add a word that distinguishes nothing.
 */
export function cardLegend(surface: CodeSurface): string {
  switch (surface.kind) {
    case 'command':
      return 'Permission';
    case 'diff':
      return 'Permission · edit';
    case 'fetch':
      return 'Permission · fetch';
    default:
      return `Permission · ${surface.header.language}`;
  }
}

/** Figma 04: the card's title — the question the ask puts to you. */
export function askTitle(surface: CodeSurface, toolName: string): string {
  switch (surface.kind) {
    case 'command':
      return 'Allow this command?';
    case 'diff':
      return 'Allow this edit?';
    case 'fetch':
      return 'Allow this request?';
    default:
      return toolName !== '' ? `Allow ${revealHidden(toolName)}?` : 'Allow this tool call?';
  }
}
