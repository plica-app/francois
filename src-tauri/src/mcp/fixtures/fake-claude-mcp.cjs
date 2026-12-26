// `claude mcp remove | add-json` for fake-claude.cjs: it edits the files of CLAUDE_CONFIG_DIR and of the
// folder it runs in, and drops the keys it does not know, as the real one does.
//
// `mcp` in fake.json: { remove: "fail", "add-json": "fail", oldJson: true } — oldJson: `-` is not
// understood, as on 2.1.63.
//
// Recorded: { mcp: [arguments] } and { clientSecret: true } — whether one was given, never which.
'use strict';
const fs = require('node:fs');
const path = require('node:path');

module.exports = function mcp(args, { plan = {}, record }) {
  const [verb, ...rest] = args;
  if (rest.includes('--help') && !rest.includes('--')) {
    console.log(plan.oldJson ? 'Add a server with a JSON string' : 'Add a server with a JSON string, or - to read it from stdin');
    return;
  }
  record({ mcp: args });
  if (plan[verb] === 'fail') process.exit(1);

  let scope = 'local';
  const operands = [];
  for (let i = 0; i < rest.length; i++) {
    if (rest[i] === '-s') scope = rest[++i];
    else if (rest[i] === '--') operands.push(...rest.splice(i + 1));
    else if (rest[i] !== '--client-secret') operands.push(rest[i]);
  }
  const [name, json] = operands;

  const file =
    scope === 'project' ? path.resolve('.mcp.json') : path.join(process.env.CLAUDE_CONFIG_DIR, '.claude.json');
  const doc = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
  let node = doc;
  if (scope === 'local') {
    // The tests run it in a folder whose project is the only one that is trusted.
    const key = Object.keys(doc.projects ?? {}).find((k) => doc.projects[k].hasTrustDialogAccepted);
    node = doc.projects[key];
  }
  node.mcpServers ??= {};

  if (verb === 'remove') {
    if (!node.mcpServers[name]) process.exit(1);
    delete node.mcpServers[name];
  } else {
    if (node.mcpServers[name] || (json === '-' && plan.oldJson)) process.exit(1);
    const { type, url, headers, oauth } = JSON.parse(json === '-' ? fs.readFileSync(0, 'utf8') : json);
    node.mcpServers[name] = { type, url, headers, oauth: { clientId: oauth.clientId } };
    if (rest.includes('--client-secret')) record({ clientSecret: Boolean(process.env.MCP_CLIENT_SECRET) });
  }
  fs.writeFileSync(file, JSON.stringify(doc));
};
