#!/usr/bin/env node
'use strict';
// new-feature.cjs — spin up an ISOLATED git worktree for one feature so features can be built fully in parallel.
// Rendered from a template by /cohorte-setup: this file holds the project's values (the double-underscore tokens below,
// from PIPELINE.md) and its stanzas; the work itself is cohorte's, in scripts/lib/isolation.cjs of the core installed
// on this machine, so `cohorte update` brings its fixes without rendering this file again.
// (This comment deliberately avoids spelling the token pattern: /cohorte-check flags any leftover
// double-underscore-caps token in the RENDERED script as unrendered.)
//
// Usage:  node scripts/new-feature.cjs <feature_id>      (macOS, Linux and Windows; no shell needed)
//
// Creates a sibling worktree ../francois-<id> on branch feat/<id> (off main) with its
// own isolation slot:
//   • its own demo webview port   1520 + slot
// `npm run dev:app` always takes port 1420: one worktree at a time can run the native app. Slot 0 = main checkout.
// New worktrees get slot >= 1.

const fs = require('fs');
const os = require('os');
const path = require('path');

const project = {
  from: __dirname,
  slug: "francois",
  branchPrefix: "feat/",
  defaultBranch: "main",
  ports: { web: 1520 },
  install: "npm install && npm run build",
  migrate: "",
  dev: "VITE_FRANCOIS_DEMO=1 npm run dev -- --port <the web port above> --strictPort",

  // Both stanzas get `w`: { id, slot, branch, db, root (this checkout), dir (the worktree), ports: { api, web } } and
  //   w.setEnv(file, KEY, value)   one definitive KEY=value line in a dotenv file of the worktree
  //   w.copy(file)                 this checkout's file, into the worktree → false when there is none
  //   await w.run(cmd, { cwd, env, optional })   a command, without a shell, in w.root unless cwd says otherwise

  // --- per-worktree env (init customizes these stanzas per surface) ---
  async env(w) {
    // no env file of its own
  },

  // --- create the isolated database w.db (if DB isolation enabled) ---
  async createDb(w) {
    // no database
  },
};

const cores = [process.env.CLAUDE_CONFIG_DIR, path.join(os.homedir(), '.claude')].filter(Boolean).map((d) => path.join(d, 'cohorte'));
const lib = cores.map((c) => path.join(c, 'pipeline', 'scripts', 'lib', 'isolation.cjs')).find((f) => fs.existsSync(f));
if (lib) require(lib).start('new-feature', project);
else {
  console.error(`error: this script needs cohorte's core, and there is none on this machine, or one too old for it (looked in ${[...new Set(cores)].join(', ')}) — run: npm i -g @plica/cohorte@latest && cohorte install   (installed in another Claude folder? set CLAUDE_CONFIG_DIR to it)`);
  process.exitCode = 3;
}
