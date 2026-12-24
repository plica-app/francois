// The I/O half of ask-screen.test.mjs: bundles page.tsx and drives a headless Chrome over a pipe
// (no port, no WebSocket, no dependency). Everything it writes is under one temporary folder.

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));

const KNOWN = [
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
];

function browserPath() {
  const found = [process.env.FRANCOIS_CHROME, ...KNOWN].find((p) => p && fs.existsSync(p));
  if (!found) throw new Error('No Chrome found: set FRANCOIS_CHROME to its path');
  return found;
}

/** Bundles the page; returns its address and the folder to delete afterwards. */
export async function buildPage() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'francois-ask-screen-'));
  // Vite's own bundler: it is no direct dependency of ours.
  const { build } = createRequire(createRequire(import.meta.url).resolve('vite'))('esbuild');
  const asset = Object.fromEntries(['.woff2', '.woff', '.svg', '.png', '.mp3', '.wav'].map((ext) => [ext, 'dataurl']));
  await build({
    entryPoints: [path.join(here, 'page.tsx')],
    outdir: dir,
    bundle: true,
    format: 'iife',
    jsx: 'automatic',
    loader: asset,
    logLevel: 'error',
    define: {
      __FRANCOIS_DEMO__: 'false',
      'process.env.NODE_ENV': '"production"',
      'import.meta.env': '{"DEV":false,"PROD":true,"MODE":"production"}',
      'import.meta.glob': 'window.__glob',
      'import.meta.url': '"file:///page"',
    },
    banner: { js: 'window.__glob = () => ({});' },
  });
  fs.writeFileSync(
    path.join(dir, 'page.html'),
    '<!doctype html><html data-theme="dark"><head><meta charset="utf8"><link rel="stylesheet" href="page.css"></head><body><div id="root"></div><script src="page.js"></script></body></html>',
  );
  return { dir, url: pathToFileURL(path.join(dir, 'page.html')).href };
}

/** One browser, one page of its own. */
export async function openPage({ dir, url }, { width = 1000, height = 900, reducedMotion = false } = {}) {
  const profile = fs.mkdtempSync(path.join(dir, 'profile-'));
  const args = [
    '--headless=new', '--remote-debugging-pipe', `--user-data-dir=${profile}`, '--no-first-run', '--disable-gpu',
    '--disable-background-networking', '--disable-component-update', '--disable-sync', '--proxy-server=127.0.0.1:9',
    `--window-size=${width},${height}`, 'about:blank',
  ];
  const child = spawn(browserPath(), args, { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
  const exited = new Promise((resolve) => child.once('exit', resolve));
  const waiting = new Map();
  const errors = [];
  let last = 0;
  let rest = '';
  child.stdio[4].setEncoding('utf8').on('data', (chunk) => {
    const parts = (rest + chunk).split('\0');
    rest = parts.pop();
    for (const part of parts) {
      const message = JSON.parse(part);
      if (message.id) waiting.get(message.id)?.(message);
      else if (message.method === 'Runtime.exceptionThrown') errors.push(message.params.exceptionDetails.exception?.description);
    }
  });
  child.stdio[3].on('error', () => {});
  let sessionId;
  const send = async (method, params = {}) => {
    const id = ++last;
    const answer = await new Promise((resolve) => {
      waiting.set(id, resolve);
      child.stdio[3].write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
    });
    waiting.delete(id);
    if (answer.error) throw new Error(`${method}: ${answer.error.message}`);
    return answer.result;
  };

  const { targetInfos } = await send('Target.getTargets');
  const { targetId } = targetInfos.find((t) => t.type === 'page') ?? (await send('Target.createTarget', { url: 'about:blank' }));
  sessionId = (await send('Target.attachToTarget', { targetId, flatten: true })).sessionId;
  await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: reducedMotion ? 'reduce' : 'no-preference' }] });
  await send('Page.navigate', { url });

  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const run = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  for (let i = 0; i < 100 && !(await run('window.ready === true')); i += 1) await sleep(100);

  const mouse = (type, x, y, more = {}) => send('Input.dispatchMouseEvent', { type, x, y, ...more });
  return {
    errors,
    sleep,
    /** Calls `window.t[name](...args)` in the page. */
    call: (name, ...args) => run(`t[${JSON.stringify(name)}](...${JSON.stringify(args)})`),
    click: async ({ x, y }) => {
      await mouse('mouseMoved', x, y);
      await mouse('mousePressed', x, y, { button: 'left', clickCount: 1 });
      await mouse('mouseReleased', x, y, { button: 'left', clickCount: 1 });
      await sleep(80);
    },
    wheel: async (at, deltaY) => {
      await mouse('mouseWheel', at.x, at.y, { deltaX: 0, deltaY });
      await sleep(250);
    },
    key: async (key, code, windowsVirtualKeyCode) => {
      await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode, text: key.length === 1 ? key : undefined });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode });
      await sleep(80);
    },
    screenshot: async (file) => fs.writeFileSync(file, Buffer.from((await send('Page.captureScreenshot')).data, 'base64')),
    close: async () => {
      child.kill();
      await exited;
    },
  };
}

export function removePage({ dir }) {
  // The browser's helpers let go of the profile a moment after it.
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
