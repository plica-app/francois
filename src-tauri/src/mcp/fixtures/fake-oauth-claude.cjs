// A stand-in for `claude -p` that really signs in, for sign_in_tests.rs: a return port, PKCE, a token
// kept in the disposable config dir. `fake-claude.cjs` only plays canned answers.
// Run as `node fake-oauth-claude.cjs <dir> <the arguments of claude…>`.
//
// It copies what Claude Code 2.1.353 was seen to do (FRAN-119): `mcp_authenticate` erases the token
// first; no event says that a sign-in ended; after a pasted address the server stays `needs-auth`
// until `mcp_reconnect`; another process sees nothing until it reconnects; an address is quoted in
// errors, so that a test can catch one that leaks.
//
// `<dir>/fake.json` (all keys optional):
//   flowMs    how long a sign-in waits for its answer
//   exchangeMs how long the exchange of the code takes
//   pendingMs how long every server stays `pending` after the start
//   authUrl   the link to give, in place of the real one
//   oldCodes  true: `No active OAuth flow` without an error code, as 2.1.63 does
//   silent    [subtype]: no answer to these          exitOn   [subtype]: die on these
// The log is the one of `fake-claude.cjs`: { pid }, { stdin }, and { port } for each return port.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const { createHash, randomBytes, randomUUID } = require('node:crypto');

const [dir, ...argv] = process.argv.slice(2);
const config = process.env.CLAUDE_CONFIG_DIR;
if (!config) throw new Error('no config dir');

function json(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    return {};
  }
}
const scenario = () => json(path.join(dir, 'fake.json'));
const record = (entry) => fs.appendFileSync(path.join(dir, 'fake.log'), `${JSON.stringify(entry)}\n`);

if (argv.includes('--version')) {
  console.log('2.1.353 (Claude Code)');
  process.exit(0);
}
record({ pid: process.pid });

const store = path.join(config, '.credentials.json');
const setToken = (name, token) => {
  const all = json(store);
  if (token) all[name] = token;
  else delete all[name];
  fs.writeFileSync(store, JSON.stringify(all));
};

const servers = new Map();
for (const [name, entry] of Object.entries(json(path.join(config, '.claude.json')).mcpServers ?? {})) {
  servers.set(name, { name, entry, status: 'pending', tools: [], flow: null, lastFailed: false });
}

async function connect(server) {
  const token = json(store)[server.name];
  const answer = await fetch(server.entry.url, {
    method: 'POST',
    headers: { 'content-type': 'application/json', ...(token && { authorization: `Bearer ${token}` }) },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/list' }),
  });
  server.tools = answer.ok ? (await answer.json()).result.tools : [];
  server.status = answer.ok ? 'connected' : 'needs-auth';
}
setTimeout(() => servers.forEach((s) => void connect(s)), scenario().pendingMs ?? 0);

function endFlow(server, failed) {
  clearTimeout(server.flow?.timer);
  server.flow?.listener.close();
  server.flow?.listener.closeAllConnections();
  server.flow = null;
  server.lastFailed = failed;
}

async function exchange(server, flow, code) {
  endFlow(server, false); // the real one says nothing of a failure until the exchange is over
  await new Promise((done) => setTimeout(done, scenario().exchangeMs ?? 0));
  const answer = await fetch(`${flow.base}/token`, {
    method: 'POST',
    body: new URLSearchParams({ grant_type: 'authorization_code', code, code_verifier: flow.verifier }),
  });
  if (answer.ok) setToken(server.name, (await answer.json()).access_token);
  server.lastFailed = !answer.ok;
  return answer.ok;
}

async function authenticate(server) {
  setToken(server.name, null);
  server.status = 'needs-auth';
  if (server.flow) endFlow(server, false);
  const base = server.entry.url.replace(/\/mcp$/, '');
  const registered = await fetch(`${base}/register`, { method: 'POST', body: '{}' });
  if (!registered.ok) return null;
  const { client_id } = await registered.json();
  const flow = { base, state: `canary-state-${randomUUID()}`, verifier: randomBytes(32).toString('base64url') };
  flow.listener = http.createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost');
    const code = url.searchParams.get('code');
    if (url.searchParams.get('state') !== flow.state) return res.writeHead(400).end();
    res.end('You can close this page.');
    if (!code) return endFlow(server, true);
    if (await exchange(server, flow, code)) await connect(server);
  });
  await new Promise((listening) => flow.listener.listen(0, 'localhost', listening));
  const { port } = flow.listener.address();
  record({ port });
  server.flow = flow;
  flow.timer = setTimeout(() => endFlow(server, true), scenario().flowMs ?? 300000);
  const link = new URL(`${base}/authorize`);
  link.search = new URLSearchParams({
    response_type: 'code',
    client_id,
    redirect_uri: `http://localhost:${port}/callback`,
    state: flow.state,
    code_challenge: createHash('sha256').update(flow.verifier).digest('base64url'),
    code_challenge_method: 'S256',
  });
  return { authUrl: scenario().authUrl ?? link.href, state: flow.state, callbackPort: port };
}

const success = (response) => ({ subtype: 'success', response });
const failure = (error, error_code) => ({ subtype: 'error', error, error_code });

async function handle(request) {
  const server = servers.get(request.serverName);
  if (request.serverName !== undefined && !server) return failure(`Server not found: ${request.serverName}`);
  switch (request.subtype) {
    case 'mcp_status':
      return success({
        mcpServers: [...servers.values()].map((s) => ({
          name: s.name,
          status: s.status,
          scope: 'user',
          source: 'user',
          transport: 'http',
          config: s.entry,
          tools: s.tools,
        })),
      });
    case 'mcp_reconnect':
      await connect(server);
      return server.status === 'connected' ? success() : failure('Needs a sign-in', 'mcp_server_needs_auth');
    case 'mcp_clear_auth':
      setToken(server.name, null);
      server.status = 'needs-auth';
      return success({});
    case 'mcp_authenticate': {
      const flow = await authenticate(server);
      if (!flow) return failure('Registration refused', 'mcp_client_registration_unavailable');
      return success({ requiresUserAction: true, callbackExpected: true, redirectScheme: 'localhost', ...flow });
    }
    case 'mcp_oauth_callback_url': {
      if (!server.flow) {
        const code = server.lastFailed && !scenario().oldCodes ? 'mcp_sign_in_failed' : undefined;
        return failure(`No active OAuth flow for server: ${server.name}`, code);
      }
      const url = new URL(request.callbackUrl);
      if (!url.searchParams.get('code')) {
        return failure(`Invalid callback URL: missing authorization code. Got ${request.callbackUrl}`);
      }
      if (url.searchParams.get('state') !== server.flow.state) {
        return failure(
          `Callback URL not accepted: it belongs to a different sign-in attempt. Got ${request.callbackUrl}`,
        );
      }
      await exchange(server, server.flow, url.searchParams.get('code'));
      return success();
    }
    default:
      return failure(`Unsupported control request subtype: ${request.subtype}`, 'unsupported_request');
  }
}

let buffer = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => {
  buffer += chunk;
  const lines = buffer.split('\n');
  buffer = lines.pop();
  for (const line of lines.filter(Boolean)) {
    const { request_id, request, ...rest } = JSON.parse(line);
    record({ stdin: { ...rest, request } });
    if (scenario().exitOn?.includes(request.subtype)) process.exit(3);
    if (scenario().silent?.includes(request.subtype)) continue;
    void handle(request).then((body) =>
      process.stdout.write(`${JSON.stringify({ type: 'control_response', response: { request_id, ...body } })}\n`),
    );
  }
});
process.stdin.on('end', () => process.exit(0));
