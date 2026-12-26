// Screens 83 and 82c (mcp-manager FR-44 to FR-55) — the checks, what is sent, and when a sign-in is offered.

import { describe, expect, it } from 'vitest';
import type { McpEditForm } from '../../../contract/mcp-manager';
import type { McpRegistryEntry } from '../../../contract/mcp-panel';
import {
  addAsksSignIn,
  addErrors,
  addressError,
  catalogParams,
  clientIdErrors,
  commandError,
  definitionOf,
  draftOf,
  editErrors,
  editSignIn,
  emptyDraft,
  fieldErrorOf,
  fieldsOf,
  managesClaudeMcp,
  nameError,
  newRow,
  patchOf,
  portError,
  prefillOf,
  quoteArgument,
  quotesAreClosed,
  redirectAddress,
  scopeOptions,
  sessionFormTarget,
  suggestName,
  suggestVariable,
  transportOf,
  type ServerDraft,
} from './server-form';

const draft = (over: Partial<ServerDraft> = {}): ServerDraft => ({ ...emptyDraft(), ...over });

describe('the suggested name', () => {
  it.each([
    ['https://mcp.linear.app/mcp', 'linear'],
    ['https://api.githubcopilot.com/mcp', 'githubcopilot'],
    ['https://mcp.eu.sentry.dev', 'sentry'],
    ['https://mcp.example.co.uk/x', 'example'],
    ['http://localhost:3000/mcp', 'localhost'],
    ['http://127.0.0.1:3000/mcp', ''],
    ['http://[::1]/mcp', ''],
    ['https://', ''],
    ['mcp.linear.app', ''],
  ])('%s → "%s"', (address, name) => expect(suggestName(address)).toBe(name));
});

describe('the checks', () => {
  it('a name is short, plain, and free in every scope whatever its case', () => {
    const servers = [{ id: 'plugin:linear:linear', name: 'linear' }, { id: 'jira', name: 'jira' }];
    expect(nameError('', servers)?.problem).toBe('required');
    expect(nameError('my server', servers)?.problem).toBe('invalid');
    expect(nameError('a'.repeat(65), servers)?.problem).toBe('invalid');
    expect(nameError('Linear', servers)?.problem).toBe('taken');
    expect(nameError('JIRA', servers)?.problem).toBe('taken');
    expect(nameError('linear-2', servers)).toBeNull();
  });

  it.each([
    ['', 'required'],
    ['mcp.linear.app', 'invalid'],
    ['ftp://x.dev', 'invalid'],
    ['http:x.dev', 'invalid'],
    ['https://', 'invalid'],
    ['https://user:pass@x.dev', 'invalid'],
    ['https://x.dev/a b', 'invalid'],
    ['https://x.dev/••••', 'masked'],
  ])('refuses the address "%s"', (address, problem) => expect(addressError(address)?.problem).toBe(problem));

  it.each([' https://mcp.linear.app/mcp ', 'http://localhost:3000', 'https://x.dev/${TEAM}/mcp'])('takes the address "%s"', (address) =>
    expect(addressError(address)).toBeNull(),
  );

  it.each([
    ['', 'required'],
    ['   ', 'required'],
    ['"" --x', 'required'],
    ['npx "a', 'invalid'],
    ["it's", 'invalid'],
    ['a "C:\\dir\\"', 'invalid'],
    ['srv --token ••••', 'masked'],
  ])('refuses the command "%s"', (command, problem) => expect(commandError(command)?.problem).toBe(problem));

  it.each(['npx -y srv', '"C:\\Program Files\\srv.exe" --dir D:\\x\\', 'sh -c "echo \\"hi\\""', "''srv"])('takes the command "%s"', (command) =>
    expect(commandError(command)).toBeNull(),
  );

  it('a port is from 1024 to 65535', () => {
    for (const port of ['', '80', '1023', '65536', '80a0', '8080.5']) expect(portError(port), port).not.toBeNull();
    for (const port of ['1024', '8080', '65535']) expect(portError(port), port).toBeNull();
  });

  it('only looks at the fields of the tab', () => {
    expect(Object.keys(addErrors('address', draft({ command: '"' }), []))).toEqual(['url', 'name']);
    expect(Object.keys(addErrors('command', draft({ name: 'x', callbackPort: '1' }), []))).toEqual(['command']);
  });

  it("puts the core's answer under its field, and leaves other errors alone", () => {
    const detail = { field: 'headers', problem: 'secretInProject', item: 'X-Key' };
    expect(fieldErrorOf({ code: 'INVALID_INPUT', message: 'm', detail })).toEqual({
      headers: { message: 'm', problem: 'secretInProject', item: 'X-Key' },
    });
    expect(fieldErrorOf({ code: 'MCP_ERROR', message: 'm', detail: { reason: 'writeFailed', file: 'f' } })).toBeNull();
    expect(fieldErrorOf({ code: 'INVALID_INPUT', message: 'm' })).toBeNull();
  });
});

describe('window 82c', () => {
  it('wants a client ID, unless one is saved, and a port', () => {
    expect(clientIdErrors(' ', '8080', false).clientId?.problem).toBe('required');
    expect(clientIdErrors('', '8080', true)).toEqual({});
    expect(clientIdErrors('id', '80', false).callbackPort?.problem).toBe('invalid');
  });

  it('gives the redirect address of the port', () => {
    expect(redirectAddress(' 9000 ')).toBe('http://localhost:9000/callback');
    expect(redirectAddress('90')).toBeNull();
  });
});

describe('the command line', () => {
  it('knows an open quote as the core does', () => {
    expect(quotesAreClosed('srv \'C:\\dir\\\' b')).toBe(true);
    expect(quotesAreClosed('a \\"b')).toBe(false);
  });

  it('keeps an argument in one piece', () => {
    expect(quoteArgument('C:\\code')).toBe('C:\\code');
    expect(quoteArgument('C:\\My code')).toBe('"C:\\My code"');
    expect(quoteArgument('C:\\My code\\')).toBe("'C:\\My code\\'");
    expect(quoteArgument('say "it\'s"')).toBe(`'say "it'"'"'s"'`);
  });
});

describe('the catalog', () => {
  const stdio: McpRegistryEntry = {
    name: 'files',
    description: '',
    transport: 'stdio',
    commandTemplate: 'npx srv {path}',
    params: [
      { key: 'path', label: 'Root', required: true },
      { key: 'FILES_TOKEN', label: 'Token', required: true, secret: true },
    ],
  };

  it('fills in the command, and leaves the secrets to be typed', () => {
    expect(catalogParams(stdio).map((p) => p.key)).toEqual(['path']);
    expect(prefillOf(stdio, { path: ' C:\\My code ', FILES_TOKEN: 'no' })).toEqual({
      kind: 'command',
      launch: 'npx srv "C:\\My code"',
      name: 'files',
      secrets: ['FILES_TOKEN'],
    });
    expect(prefillOf(stdio, {}).launch).toBe('npx srv');
  });

  it('fills in an address', () => {
    const http: McpRegistryEntry = { name: 'x', description: '', transport: 'http', urlTemplate: 'https://x.dev/{team}/mcp', params: [{ key: 'team', label: 'Team', required: true }] };
    expect(prefillOf(http, { team: 'a b' })).toMatchObject({ kind: 'address', launch: 'https://x.dev/a%20b/mcp' });
  });
});

describe('what is sent', () => {
  it('says which values are secret, and skips a row nobody filled in', () => {
    expect(
      fieldsOf([
        newRow({ name: ' X-Key ', value: 'v' }),
        newRow({ name: 'X-Team', value: 'core', notSecret: true }),
        newRow({ name: 'X-Var', kind: 'variable', variable: ' KEY ', value: 'typed before' }),
        newRow({ name: 'X-Old', stored: true }),
        newRow(),
      ]),
    ).toEqual([
      { name: 'X-Key', value: { kind: 'secret', value: 'v' } },
      { name: 'X-Team', value: { kind: 'plain', value: 'core' } },
      { name: 'X-Var', value: { kind: 'variable', variable: 'KEY' } },
      { name: 'X-Old', value: { kind: 'keep' } },
    ]);
  });

  it('sends the fields of one tab only', () => {
    const both = draft({ url: ' https://x.dev/mcp ', command: 'npx srv ', clientId: ' id ', callbackPort: '8080' });
    expect(definitionOf('address', both)).toEqual({
      transport: 'http',
      url: 'https://x.dev/mcp',
      headers: [],
      oauth: { clientId: 'id', callbackPort: 8080 },
    });
    expect(definitionOf('command', both)).toEqual({ transport: 'stdio', command: 'npx srv', env: [] });
    expect(definitionOf('address', draft({ url: 'https://x.dev/mcp' }))).not.toHaveProperty('oauth');
  });

  it('reads the older transport off the address', () => {
    expect(transportOf('https://mcp.atlassian.com/v1/sse')).toBe('sse');
    expect(transportOf('https://x.dev/sse/?a=1')).toBe('sse');
    expect(transportOf('https://x.dev/mcp?next=/sse')).toBe('http');
    expect(transportOf('https://x.dev/assess')).toBe('http');
  });
});

describe('editing', () => {
  const form: McpEditForm = {
    serverId: 'crm',
    scope: 'project',
    transport: 'http',
    url: 'https://x.dev/••••',
    masked: true,
    headers: [
      { name: 'X-Key', value: { kind: 'stored' } },
      { name: 'X-Var', value: { kind: 'variable', variable: 'KEY' } },
    ],
    env: [],
    hasClientId: true,
    callbackPort: 8080,
  };

  it('sends nothing that was left alone, a masked address included', () => {
    expect(patchOf(form, draftOf(form))).toEqual({});
    expect(editErrors(form, draftOf(form))).toEqual({});
  });

  it('sends the whole list when one header changes, without the stored values', () => {
    const d = draftOf(form);
    d.headers = [d.headers[0], newRow({ name: 'X-New', value: 'v' })];
    expect(patchOf(form, d)).toEqual({
      headers: [
        { name: 'X-Key', value: { kind: 'keep' } },
        { name: 'X-New', value: { kind: 'secret', value: 'v' } },
      ],
    });
  });

  it('wants a masked address in full, and a port that stays a port', () => {
    expect(editErrors(form, { ...draftOf(form), url: 'https://y.dev/••••' }).url?.problem).toBe('masked');
    expect(editErrors(form, { ...draftOf(form), callbackPort: '' }).callbackPort?.problem).toBe('invalid');
    expect(patchOf(form, { ...draftOf(form), callbackPort: '9000', clientId: 'id' })).toEqual({ oauth: { clientId: 'id', callbackPort: 9000 } });
  });

  it('edits a command and its variables', () => {
    const stdio: McpEditForm = { serverId: 's', scope: 'user', transport: 'stdio', command: 'a b', masked: false, headers: [], env: [{ name: 'T', value: { kind: 'stored' } }], hasClientId: false };
    expect(patchOf(stdio, draftOf(stdio))).toEqual({});
    expect(patchOf(stdio, { ...draftOf(stdio), command: 'a c', env: [] })).toEqual({ command: 'a c', env: [] });
  });

  it('offers the sign-in when it is certain to be lost', () => {
    const facts = { draft: draftOf(form), probe: undefined, canSignIn: true };
    const signedIn = { auth: 'signedIn', status: 'connected' } as const;
    expect(editSignIn({ url: 'https://y.dev' }, signedIn, facts)).toEqual({ lost: true, offer: true });
    expect(editSignIn({ headers: [] }, signedIn, facts)).toEqual({ lost: true, offer: true });
    expect(editSignIn({ oauth: { clientSecret: 's' } }, signedIn, facts).lost).toBe(true);
    expect(editSignIn({ oauth: { callbackPort: 9000 } }, signedIn, facts)).toEqual({ lost: false, offer: false });
    expect(editSignIn({ url: 'https://y.dev' }, { auth: 'unknown', status: 'connected' }, facts)).toEqual({ lost: false, offer: false });
    // The new address asks for one.
    expect(editSignIn({ url: 'https://y.dev' }, { auth: 'unknown', status: 'connected' }, { ...facts, probe: 'required' }).offer).toBe(true);
    // A server that does not run cannot sign in.
    expect(editSignIn({ url: 'https://y.dev' }, { auth: 'signedIn', status: 'off' }, facts)).toEqual({ lost: true, offer: false });
  });
});

describe('the sign-in ahead of adding', () => {
  it('follows the answer of the address, unless a header already signs in or nothing can start', () => {
    const d = draft({ url: 'https://x.dev' });
    expect(addAsksSignIn({ draft: d, probe: 'required', canSignIn: true })).toBe(true);
    expect(addAsksSignIn({ draft: d, probe: 'unknown', canSignIn: true })).toBe(false);
    expect(addAsksSignIn({ draft: d, probe: undefined, canSignIn: true })).toBe(false);
    expect(addAsksSignIn({ draft: d, probe: 'required', canSignIn: false })).toBe(false);
    const signed = draft({ headers: [newRow({ name: 'authorization', value: 'x' })] });
    expect(addAsksSignIn({ draft: signed, probe: 'required', canSignIn: true })).toBe(false);
  });
});

describe('words and targets', () => {
  it('says who gets it, for the project alone first', () => {
    expect(scopeOptions('orbit').map((o) => [o.scope, o.title])).toEqual([
      ['local', 'Only me, in orbit'],
      ['project', 'Everyone on orbit'],
      ['user', 'Only me, in every project'],
    ]);
    expect(scopeOptions(null)[0].title).toBe('Only me, in this folder');
    expect(emptyDraft().scope).toBe('local');
  });

  it('proposes a variable the core accepts', () => {
    expect(suggestVariable('command', 'gh', 'GITHUB_TOKEN')).toBe('GITHUB_TOKEN');
    expect(suggestVariable('address', 'my-crm', 'X-Api-Key')).toBe('MY_CRM_X_API_KEY');
    expect(suggestVariable('address', '2do', 'K')).toBe('_2DO_K');
  });

  it("a session adds to its project under its own account, or to itself", () => {
    const session = { id: 's', accountId: 'work' };
    expect(sessionFormTarget(session, { id: 'p' })).toEqual({ kind: 'project', projectId: 'p', accountId: 'work' });
    expect(sessionFormTarget(session, undefined)).toEqual({ kind: 'session', sessionId: 's' });
  });

  it('opens for Claude Code sessions only, until MC-11', () => {
    const runtimes = ['claude-code', 'francois', 'codex', 'grok', 'gemini'] as const;
    expect(runtimes.filter((agentRuntime) => managesClaudeMcp({ agentRuntime }))).toEqual(['claude-code']);
  });
});
