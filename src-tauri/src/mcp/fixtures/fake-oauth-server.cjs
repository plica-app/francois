// An OAuth server and the MCP servers behind it, on 127.0.0.1, for sign_in_tests.rs.
// Run as `node fake-oauth-server.cjs <dir>`; it writes its port to `<dir>/oauth-port`.
//
// The first part of a path names the case, so one process serves several servers:
//   /<case>/mcp        the MCP server: 401 without a token, one read-only tool with one
//   /<case>/authorize  what the browser opens: goes back with a code at once, or with
//                      `error=access_denied` when the address also has `decision=deny`
//   /noreg/…           refuses to register an app       /badcode/…   rejects every code
//
// Every value that must stay secret starts with `canary-`.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const { createHash, randomUUID } = require('node:crypto');

const codes = new Map(); // code → its PKCE challenge
const tokens = new Set();

function rpc(message) {
  switch (message.method) {
    case 'initialize':
      return {
        protocolVersion: message.params?.protocolVersion ?? '2025-06-18',
        capabilities: { tools: {} },
        serverInfo: { name: 'fake', version: '1' },
      };
    case 'tools/list':
      return { tools: [{ name: 'search', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } }] };
    default:
      return {};
  }
}

const server = http.createServer((req, res) => {
  const origin = `http://127.0.0.1:${server.address().port}`;
  const url = new URL(req.url, origin);
  let body = '';
  req.on('data', (chunk) => (body += chunk));
  req.on('end', () => {
    const send = (status, value, headers = {}) => {
      res.writeHead(status, { 'content-type': 'application/json', ...headers });
      res.end(value === undefined ? '' : JSON.stringify(value));
    };
    const parts = url.pathname.split('/').filter(Boolean);
    if (parts[0] === '.well-known') {
      const base = `${origin}/${parts[2]}`;
      if (!parts[2]) return send(404, {});
      if (parts[1] === 'oauth-protected-resource') {
        return send(200, { resource: `${base}/mcp`, authorization_servers: [base] });
      }
      return send(200, {
        issuer: base,
        authorization_endpoint: `${base}/authorize`,
        token_endpoint: `${base}/token`,
        registration_endpoint: `${base}/register`,
        response_types_supported: ['code'],
        grant_types_supported: ['authorization_code', 'refresh_token'],
        code_challenge_methods_supported: ['S256'],
        token_endpoint_auth_methods_supported: ['none'],
      });
    }
    const [name, action] = parts;
    if (action === 'mcp') {
      const token = (req.headers.authorization ?? '').replace(/^Bearer /, '');
      if (!tokens.has(token)) {
        const metadata = `${origin}/.well-known/oauth-protected-resource/${name}/mcp`;
        return send(401, {}, { 'www-authenticate': `Bearer resource_metadata="${metadata}"` });
      }
      if (req.method !== 'POST') return send(405, {});
      const message = JSON.parse(body);
      if (message.id === undefined) return send(202);
      return send(200, { jsonrpc: '2.0', id: message.id, result: rpc(message) });
    }
    if (action === 'register') {
      if (name === 'noreg') return send(403, { error: 'access_denied' });
      return send(201, {
        ...JSON.parse(body || '{}'),
        client_id: `canary-client-${randomUUID()}`,
        token_endpoint_auth_method: 'none',
      });
    }
    if (action === 'authorize') {
      const back = new URL(url.searchParams.get('redirect_uri'));
      if (url.searchParams.get('decision') === 'deny') {
        back.searchParams.set('error', 'access_denied');
      } else {
        const code = `canary-code-${randomUUID()}`;
        codes.set(code, url.searchParams.get('code_challenge'));
        back.searchParams.set('code', code);
      }
      back.searchParams.set('state', url.searchParams.get('state'));
      return send(302, undefined, { location: back.href });
    }
    if (action === 'token') {
      const form = new URLSearchParams(body);
      const challenge = codes.get(form.get('code'));
      codes.delete(form.get('code'));
      const proof = createHash('sha256').update(form.get('code_verifier') ?? '').digest('base64url');
      if (name === 'badcode' || !challenge || challenge !== proof) return send(400, { error: 'invalid_grant' });
      const token = `canary-token-${randomUUID()}`;
      tokens.add(token);
      return send(200, { access_token: token, token_type: 'Bearer', expires_in: 3600 });
    }
    return send(404, {});
  });
});
server.listen(0, '127.0.0.1', () => {
  fs.writeFileSync(path.join(process.argv[2], 'oauth-port'), String(server.address().port));
});
