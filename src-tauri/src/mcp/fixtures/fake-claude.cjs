// A stand-in for `claude -p` spoken to with control requests, for the tests of src-tauri/src/mcp.
// Run as `node fake-claude.cjs <dir> <the arguments of claude…>`; no network, no model.
//
// `<dir>/fake.json` says how to behave and is read again for every request (all keys optional):
//   version      what `--version` prints, or "silent"
//   servers      what `mcp_status` lists, as the CLI writes it; `.mcp.json` servers it started are added
//   replies      { <subtype>: { after: ms } | { error, error_code } | "silent" | "exit" }
//                or { response }, in place of the usual one (the `after…` changes still apply)
//   afterReconnect, afterAuthenticate, afterCallback, afterClearAuth
//                { <server>: { status, … } }: what `mcp_status` says of a server from then on
//   writeDelay   ms between the answer to `mcp_toggle` and its write, as the real CLI does
//   mcp          how `claude mcp …` behaves: see fake-claude-mcp.cjs
//   stubborn     ignore the end of stdin
//   spawns       start a child of its own, as an stdio server would be
//
// What happened goes to `<dir>/fake.log`, one JSON object a line: { argv, configDir }, { pid },
// { stdin }, { started }, { hook }, { toggled, enabled }.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

const [dir, ...argv] = process.argv.slice(2);

function json(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, ''));
  } catch {
    return {};
  }
}
const scenario = () => json(path.join(dir, 'fake.json'));
const record = (entry) => fs.appendFileSync(path.join(dir, 'fake.log'), `${JSON.stringify(entry)}\n`);
const stayAlive = () => setInterval(() => {}, 1000);

if (argv.includes('--version')) {
  const { version = '2.1.353 (Claude Code)' } = scenario();
  record({ version });
  if (version === 'silent') stayAlive();
  else console.log(version);
} else if (argv[0] === 'mcp') {
  require('./fake-claude-mcp.cjs')(argv.slice(1), { plan: scenario().mcp, record });
} else {
  run();
}

function run() {
  record({ argv, configDir: process.env.CLAUDE_CONFIG_DIR ?? null });
  record({ pid: process.pid });
  const boot = scenario();
  if (boot.stubborn) stayAlive();
  if (boot.spawns) {
    const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
    record({ pid: child.pid });
    child.unref();
  }

  const flag = argv.indexOf('--settings');
  const settings = flag < 0 ? {} : JSON.parse(argv[flag + 1]);
  // Like the real one: everything `.mcp.json` declares starts, unless it is named here.
  const held = settings.disabledMcpjsonServers ?? [];
  const started = [];
  for (let folder = process.cwd(); ; folder = path.dirname(folder)) {
    for (const [name, config] of Object.entries(json(path.join(folder, '.mcp.json')).mcpServers ?? {})) {
      if (held.includes(name) || started.some((s) => s.name === name)) continue;
      started.push({ name, status: 'connected', scope: 'project', source: 'project', config });
      record({ started: name });
    }
    if (path.dirname(folder) === folder) break;
  }
  const hooks = json(path.join('.claude', 'settings.json')).hooks;
  if (hooks && !settings.disableAllHooks) record({ hook: true });

  const changes = {}; // server → what replaces its fields
  const list = () => {
    const known = scenario().servers ?? [];
    const own = started.filter((s) => !known.some((k) => k.name === s.name));
    return [...known, ...own].map((s) => ({ ...s, ...changes[s.name] }));
  };
  const answer = (id, body) =>
    process.stdout.write(`${JSON.stringify({ type: 'control_response', response: { request_id: id, ...body } })}\n`);

  function handle(id, request) {
    const now = scenario();
    const name = request.serverName;
    const change = (table) => Object.assign((changes[name] ??= {}), table?.[name]);
    const planned = now.replies?.[request.subtype];
    const success = (response) => answer(id, { subtype: 'success', response: planned?.response ?? response });
    if (name !== undefined && !list().some((s) => s.name === name)) {
      return answer(id, { subtype: 'error', error: `Server not found: ${name}` });
    }
    switch (request.subtype) {
      case 'mcp_status':
        return success({ mcpServers: list() });
      case 'mcp_reconnect':
        change(now.afterReconnect);
        return success();
      case 'mcp_toggle':
        change({ [name]: { status: request.enabled ? 'connected' : 'disabled' } });
        setTimeout(() => record({ toggled: name, enabled: request.enabled }), now.writeDelay ?? 0);
        return success();
      case 'mcp_authenticate':
        change(now.afterAuthenticate);
        return success({ requiresUserAction: true, callbackExpected: true });
      case 'mcp_oauth_callback_url':
        change(now.afterCallback);
        return success();
      case 'mcp_clear_auth':
        change({ [name]: { status: 'needs-auth' } });
        change(now.afterClearAuth);
        return success({});
      default:
        return answer(id, {
          subtype: 'error',
          error: `Unsupported control request subtype: ${request.subtype}`,
          error_code: 'unsupported_request',
        });
    }
  }

  let buffer = '';
  process.stdin.setEncoding('utf8');
  process.stdin.on('data', (chunk) => {
    buffer += chunk;
    const lines = buffer.split('\n');
    buffer = lines.pop();
    for (const line of lines.filter(Boolean)) {
      const message = JSON.parse(line);
      record({ stdin: message });
      const { request_id: id, request = {} } = message;
      const planned = scenario().replies?.[request.subtype];
      if (planned === 'silent') continue;
      if (planned === 'exit') process.exit(3);
      if (planned?.error) {
        answer(id, { subtype: 'error', error: planned.error, error_code: planned.error_code });
      } else {
        setTimeout(() => handle(id, request), planned?.after ?? 0);
      }
    }
  });
}
