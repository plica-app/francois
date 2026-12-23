#!/usr/bin/env node
// Capture the demo fleet from a headless Chrome, driven over the DevTools
// protocol. Zero dependencies: Node's own `WebSocket` and `fetch` (Node >= 22).
//
//   node scripts/capture/capture-web.mjs scripts/capture/tour.mjs
//
// The scenario module default-exports `async (page) => { … }`; `page` is the
// small driver below (click, key, type, shot, record, …). See README.md.
//
// Why a browser and not the native window: the webview is the whole product
// surface, the demo backend replaces the core, and a headless capture needs no
// Rust build, no focus, and gives the same pixels on every machine.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
].filter(Boolean);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Named keys → the fields `Input.dispatchKeyEvent` wants. */
const KEYS = {
  Escape: { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 },
  Enter: { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 },
  ArrowUp: { key: 'ArrowUp', code: 'ArrowUp', windowsVirtualKeyCode: 38 },
  Tab: { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 },
};
const MODIFIERS = { alt: 1, ctrl: 2, meta: 4, shift: 8 };

function keyDescriptor(name) {
  if (KEYS[name]) return KEYS[name];
  const upper = name.toUpperCase();
  return { key: name, code: `Key${upper}`, windowsVirtualKeyCode: upper.charCodeAt(0), text: name };
}

async function connect(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((ok, ko) => {
    ws.addEventListener('open', ok, { once: true });
    ws.addEventListener('error', ko, { once: true });
  });
  let nextId = 0;
  const pending = new Map();
  ws.addEventListener('message', (event) => {
    const msg = JSON.parse(event.data);
    const waiter = pending.get(msg.id);
    if (!waiter) return;
    pending.delete(msg.id);
    if (msg.error) waiter.ko(new Error(`${waiter.method}: ${msg.error.message}`));
    else waiter.ok(msg.result);
  });
  const send = (method, params = {}) =>
    new Promise((ok, ko) => {
      const id = ++nextId;
      pending.set(id, { ok, ko, method });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return { send, close: () => ws.close() };
}

function makePage(cdp, outDir) {
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await cdp.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };

  /**
   * Centre of a visible element. Three target forms:
   *   '.css-selector'            first visible match
   *   'text=Label'               the innermost element whose text is exactly Label
   *   '.scope >> Label'          the same, searched in and under every '.scope'
   */
  const locate = async (target) => {
    const [scope, label] = target.startsWith('text=')
      ? [null, target.slice(5)]
      : target.includes(' >> ')
        ? target.split(' >> ')
        : [target, null];
    const roots = scope && label !== null ? `document.querySelectorAll(${JSON.stringify(scope)})` : '[document.body]';
    const finder =
      label === null
        ? `[...document.querySelectorAll(${JSON.stringify(scope)})].find((el) => el.getClientRects().length)`
        : `[...${roots}].flatMap((root) => [root, ...root.querySelectorAll('*')])
             .filter((el) => el.textContent.trim() === ${JSON.stringify(label)} && el.getClientRects().length)
             .at(-1)`;
    const box = await evaluate(`(() => {
      const el = ${finder};
      if (!el) return null;
      el.scrollIntoView({ block: 'nearest' });
      const r = el.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    })()`);
    if (!box) throw new Error(`capture: nothing matches ${target}`);
    return box;
  };

  const png = async () => Buffer.from((await cdp.send('Page.captureScreenshot', { format: 'png' })).data, 'base64');

  const page = {
    evaluate,
    wait: sleep,
    async waitFor(target, timeout = 15000) {
      const deadline = Date.now() + timeout;
      for (;;) {
        try {
          return await locate(target);
        } catch (err) {
          if (Date.now() > deadline) throw err;
          await sleep(100);
        }
      }
    },
    async move(target) {
      const { x, y } = await locate(target);
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    },
    async click(target) {
      const { x, y } = await page.waitFor(target);
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      for (const type of ['mousePressed', 'mouseReleased']) {
        await cdp.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
      }
    },
    /** `key('k', 'ctrl')`, `key('Escape')`. */
    async key(name, ...mods) {
      const modifiers = mods.reduce((sum, m) => sum | MODIFIERS[m], 0);
      const { text, ...desc } = keyDescriptor(name);
      const withText = modifiers ? {} : { text };
      await cdp.send('Input.dispatchKeyEvent', { type: text && !modifiers ? 'keyDown' : 'rawKeyDown', modifiers, ...desc, ...withText });
      await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', modifiers, ...desc });
    },
    /** Types into whatever has focus, one character at a time. */
    async type(text, delay = 70) {
      for (const ch of text) {
        await cdp.send('Input.insertText', { text: ch });
        await sleep(delay);
      }
    },
    /** One still, written to `<out>/<name>.png`. */
    async shot(name) {
      const file = join(outDir, `${name}.png`);
      writeFileSync(file, await png());
      console.log(`shot  ${file}`);
    },
    /**
     * A frame sequence at a steady `fps`, into `<out>/<name>/f0001.png …`.
     * `cues` maps a frame index to an async action run just before that frame,
     * so the tour is scripted against the clock the encoder will replay.
     */
    async record(name, { frames, fps = 12, cues = {} }) {
      const dir = join(outDir, name);
      rmSync(dir, { recursive: true, force: true });
      mkdirSync(dir, { recursive: true });
      const start = Date.now();
      for (let i = 0; i < frames; i += 1) {
        if (cues[i]) await cues[i]();
        writeFileSync(join(dir, `f${String(i + 1).padStart(4, '0')}.png`), await png());
        const due = start + ((i + 1) * 1000) / fps;
        await sleep(Math.max(0, due - Date.now()));
      }
      console.log(`record ${dir} (${frames} frames @ ${fps} fps)`);
    },
  };
  return page;
}

async function main() {
  const args = process.argv.slice(2);
  const flag = (name, fallback) => {
    const i = args.indexOf(`--${name}`);
    return i === -1 ? fallback : args.splice(i, 2)[1];
  };
  const url = flag('url', 'http://localhost:1520/');
  const outDir = resolve(flag('out', '.capture'));
  const width = Number(flag('width', 1440));
  const height = Number(flag('height', 900));
  const scale = Number(flag('scale', 1));
  const port = Number(flag('port', 9333));
  const scenarioPath = args[0];
  if (!scenarioPath) {
    console.error('usage: capture-web.mjs <scenario.mjs> [--url u] [--out dir] [--width n] [--height n] [--scale n]');
    process.exit(2);
  }
  const chromePath = CHROME_CANDIDATES.find((p) => existsSync(p));
  if (!chromePath) throw new Error('capture: no Chrome/Edge found — set CHROME_PATH');

  mkdirSync(outDir, { recursive: true });
  // The profile lives OUTSIDE the repo: Vite watches the tree and dies with
  // EBUSY on Chrome's locked cookie database.
  const profile = mkdtempSync(join(tmpdir(), 'francois-capture-'));
  const chrome = spawn(
    chromePath,
    [
      '--headless=new',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${profile}`,
      `--window-size=${width},${height}`,
      '--hide-scrollbars',
      '--no-first-run',
      '--no-default-browser-check',
      '--force-color-profile=srgb',
      'about:blank',
    ],
    { stdio: 'ignore' },
  );

  let cdp;
  try {
    let target;
    for (let i = 0; i < 100 && !target; i += 1) {
      await sleep(100);
      try {
        const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
        target = targets.find((t) => t.type === 'page');
      } catch {
        /* Chrome is still starting */
      }
    }
    if (!target) throw new Error('capture: Chrome did not open a debugging port');

    cdp = await connect(target.webSocketDebuggerUrl);
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: scale, mobile: false });
    await cdp.send('Page.navigate', { url });

    const page = makePage(cdp, outDir);
    const scenario = (await import(pathToFileURL(resolve(scenarioPath)).href)).default;
    await scenario(page);
  } finally {
    cdp?.close();
    chrome.kill();
    await sleep(500);
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
    } catch {
      /* Chrome can hold the profile a moment longer on Windows; the OS temp dir is cleaned anyway */
    }
  }
}

main().catch((err) => {
  console.error(err.message ?? err);
  process.exit(1);
});
