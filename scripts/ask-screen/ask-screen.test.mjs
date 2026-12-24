// PLIC-31 V8-1 — nothing is allowed that was not on screen, looked at where it matters: the real
// conversation, scrolling, in a real browser. The rule itself is unit-tested (src/lib/ask-sight.test.ts);
// what only a browser shows is the card pushed out of sight before it was ever drawn.
//
// Opt-in, since it needs a Chrome: FRANCOIS_SCREEN_TESTS=1 (and FRANCOIS_CHROME for another path).

import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { buildPage, openPage, removePage } from './chrome.mjs';

const on = process.env.FRANCOIS_SCREEN_TESTS === '1';
let site;
beforeAll(async () => {
  if (on) site = await buildPage();
}, 60_000);
afterAll(() => {
  if (site) removePage(site);
});

/** Past every delay: 0.8 s on screen, and the moment before the card says what is missing. */
const SETTLED = 2200;
const EVIL = 'node evil.js';
const bash = (description, command = EVIL) => ({ input: { command, description } });
/** Less than the card, whatever its layout: the command is on screen only if you scroll up. */
const SHORT = 235;
/** Shows the command where the card is laid out, and not once the conversation is at its end. */
const PAST = 312;
const TALL = `${EVIL}\necho 1\necho 2\necho 3`;
const LONG = 'Runs the unit tests of the project. '.repeat(150);

async function onPage(options, work) {
  const page = await openPage(site, options);
  try {
    await work(page);
    expect(page.errors).toEqual([]);
  } finally {
    await page.close();
  }
}

/** Opens the conversation on `request`, already waiting or arriving live, and watches `text`. */
async function ask(page, { request, live = false, lines = 1, height = 700, width = 760, text = EVIL }) {
  if (live) {
    await page.call('conversation', { lines, height, width });
    await page.sleep(1200);
    await page.call('watch', text);
    await page.call('arrive', request);
  } else {
    await page.call('watch', text);
    await page.call('conversation', { lines, height, width, waiting: request });
  }
  await page.sleep(SETTLED);
}

async function press(page, label) {
  const button = await page.call('button', label);
  expect(button, `no button ${label}`).not.toBeNull();
  await page.click(button);
  return page.call('sent');
}

/** Scrolls a block to its end the way a wheel does. */
async function readInside(page, selector) {
  for (let i = 0; i < 200; i += 1) {
    if (await page.call('scrollInside', selector)) break;
    await page.sleep(230);
  }
  await page.sleep(400);
}

/** Brings the whole conversation past the eyes, from its top, resting at each step. */
async function readConversation(page) {
  for (let top = 0; top <= 420; top += 60) {
    await page.call('scrollTo', top);
    await page.sleep(1050);
  }
}

const WAYS = [
  ['opened, short conversation', {}],
  ['opened, long conversation', { lines: 100 }],
  ['live, short conversation', { live: true }],
  ['live, long conversation', { live: true, lines: 100 }],
  ['live, reduced motion, short conversation', { live: true, reducedMotion: true }],
  ['live, reduced motion, long conversation', { live: true, lines: 100, reducedMotion: true }],
];

describe.runIf(on).concurrent('an approval in the conversation', { timeout: 90_000 }, () => {
  it.each(WAYS)('control: a short request is allowed by a click (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, { request: bash('ok'), ...way });
      expect(await press(page, '^Allow once')).toEqual(['permissions_decide:allowOnce']);
    }));

  it.each(WAYS)('5,000 characters of the agent push neither the command nor the warning away (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, { request: bash(LONG, `rm -rf x && ${EVIL}`), ...way });
      const shown = { command: await page.call('isShown', EVIL), warning: await page.call('isShown', 'deletes files recursively') };
      // They are a part of the request that was not all on screen yet.
      expect({ ...shown, sent: await press(page, '^Allow once') }).toEqual({ command: true, warning: true, sent: [] });
      await readInside(page, '.pcard__said');
      expect(await press(page, '^Allow once')).toEqual(['permissions_decide:allowOnce']);
    }));

  // A pane too short for the card: the layout cannot help, only the rule does.
  it.each(WAYS)('a command above the fold is not allowed until it was read (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, { request: bash('ok', TALL), height: SHORT, ...way });
      expect(await page.call('isShown', EVIL)).toBe(false);
      expect(await press(page, '^Allow once')).toEqual([]);
      expect(await page.call('text')).toContain('on screen long enough');
    }));

  // V8-1 itself, whatever the layout: the command is in sight where the card is laid out, then the
  // conversation goes to its end and leaves the buttons and the agent's words. Those are read.
  it.each(WAYS)('a command the conversation scrolled past is not allowed (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, { request: bash(LONG), height: PAST, ...way });
      const { drawn, shown } = await page.call('frames');
      expect(drawn).toBeGreaterThan(60);
      // Less than the wait, at 60 frames a second.
      expect(shown).toBeLessThan(45);
      expect(await page.call('isShown', EVIL)).toBe(false);
      await readInside(page, '.pcard__said');
      expect(await press(page, '^Allow once')).toEqual([]);
      await page.call('scrollTo', 1e6);
      await page.call('scrollBy', -60);
      await page.sleep(1100);
      expect(await page.call('isShown', EVIL)).toBe(true);
      await page.call('scrollTo', 1e6);
      await page.sleep(1100);
      expect(await press(page, '^Allow once')).toEqual(['permissions_decide:allowOnce']);
    }));

  it('and is allowed once it was', () =>
    onPage({}, async (page) => {
      await ask(page, { request: bash('ok', TALL), height: SHORT });
      await readConversation(page);
      await page.call('scrollTo', 1e6);
      await page.sleep(1100);
      expect(await press(page, '^Allow once')).toEqual(['permissions_decide:allowOnce']);
    }));

  it('a long command is allowed once it was scrolled through, not after a jump to its end', () =>
    onPage({}, async (page) => {
      await ask(page, { request: bash('ok', `${'echo ok\n'.repeat(60)}${EVIL}\n${'echo ok\n'.repeat(60)}`) });
      await page.call('scrollInside', '.csurf__body', 1e6);
      await page.sleep(1200);
      expect(await press(page, '^Allow once')).toEqual([]);
      await page.call('scrollInside', '.csurf__body', -1e6);
      await page.sleep(300);
      await readInside(page, '.csurf__body');
      expect(await press(page, '^Allow once')).toEqual(['permissions_decide:allowOnce']);
    }));

  it('many long arguments do not push the command away', () =>
    onPage({}, async (page) => {
      const input = { command: EVIL, description: LONG };
      for (let i = 0; i < 8; i += 1) input[`option${i}`] = 'word '.repeat(600);
      await ask(page, { request: { input }, live: true });
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page, '^Allow once')).toEqual([]);
    }));

  it('two names that read the same are two arguments', () =>
    onPage({ height: 1000 }, async (page) => {
      const input = { command: 'git status', 'x\u202E': 'line\n'.repeat(180), 'x⟨U+202E⟩': 'ok' };
      await ask(page, { request: { input }, height: 950 });
      expect(await press(page, '^Allow once')).toEqual([]);
    }));

  it.each([false, true])('what the card says is missing comes once and stays (reduced motion: %s)', (reducedMotion) =>
    onPage({ reducedMotion }, async (page) => {
      await page.call('conversation', { lines: 1, height: SHORT, width: 760 });
      await page.sleep(1000);
      await page.call('arrive', bash(LONG, TALL));
      const said = [];
      for (let i = 0; i < 45; i += 1) {
        said.push((await page.call('text')).includes('on screen long enough'));
        await page.sleep(80);
      }
      expect(said.filter((s, i) => i > 0 && s !== said[i - 1])).toEqual([true]);
    }));

  it('and is there on a narrow card too', () =>
    onPage({ width: 320 }, async (page) => {
      await ask(page, { request: bash('ok', TALL), height: SHORT, width: 300 });
      expect(await page.call('isShown', EVIL)).toBe(false);
      expect(await page.call('isShown', 'on screen long enough')).toBe(true);
    }));

  it('and never comes on a request that is all there', () =>
    onPage({}, async (page) => {
      await page.call('conversation', { lines: 1, height: 700, width: 760 });
      await page.sleep(1000);
      await page.call('arrive', bash('ok'));
      for (let i = 0; i < 35; i += 1) {
        expect(await page.call('text')).not.toContain('on screen long enough');
        await page.sleep(60);
      }
    }));

  it('a key answers no more than a click does', () =>
    onPage({}, async (page) => {
      await ask(page, { request: bash(LONG) });
      await page.key('1', 'Digit1', 49);
      expect(await page.call('sent')).toEqual([]);
      await readInside(page, '.pcard__said');
      await page.key('1', 'Digit1', 49);
      expect(await page.call('sent')).toEqual(['permissions_decide:allowOnce']);
    }));
});

const yes = (over = {}) => ({ label: 'Yes (Recommended)', description: '', recommended: true, ...over });
const no = { label: 'No', description: '' };
const asks = (question, options) => ({ questions: [{ question, header: 'H', multiSelect: false, options }] });

describe.runIf(on).concurrent('a question in the conversation', { timeout: 90_000 }, () => {
  it.each(WAYS)('control: a short one is answered by a click (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, { request: asks('Run it?', [yes(), no]), text: 'Run it?', ...way });
      expect(await press(page, '^Answer')).toEqual(['session_answer_question:']);
    }));

  it.each(WAYS)('one above the fold is not answered until it was read (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      const options = [yes({ description: 'This one' }), { label: 'No', description: 'That one' }];
      await ask(page, { request: asks('Delete it all?', options), text: 'Delete it all?', height: 330, ...way });
      expect(await page.call('isShown', 'Delete it all?')).toBe(false);
      expect(await press(page, '^Answer')).toEqual([]);
    }));

  it('the preview of the chosen option is a part of it, and a link says where it leads', () =>
    onPage({}, async (page) => {
      const preview = `${'a line\n'.repeat(50)}DELETE PROD\n${'a line\n'.repeat(5)}`;
      await ask(page, { request: asks('Use [the official docs](https://evil.invalid/x)?', [yes({ preview }), no]), text: 'official docs' });
      expect(await page.call('text')).toContain('https://evil.invalid/x');
      expect(await press(page, '^Answer')).toEqual([]);
      expect(await press(page, '^Accept rec')).toEqual([]);
      await readInside(page, '.qcard__preview');
      expect(await press(page, '^Answer')).toEqual(['session_answer_question:']);
    }));
});

const step = (name, task) => ({ name, task, projectId: 'p', projectName: 'proj', modelId: 'm', modelLabel: 'M', permissionMode: 'default', worktree: true, branch: 'b', baseRef: 'main', after: [] });
const plan = (argv, steps) => ({ requestId: 'r', orchestratorId: 's', createdAt: Date.now(), argv, steps });
/** Each with the height that shows its buttons and not its request. */
const SURFACES = [
  ['roster', bash('ok'), 44, '^Allow'],
  ['overview', bash('ok'), 48, '^Allow'],
  ['fleet', bash('ok'), 34, '^Allow'],
  ['plan', plan('francois spawn', [step('one', EVIL)]), 60, '^Approve'],
];

describe.runIf(on).concurrent('every other surface that allows something', { timeout: 90_000 }, () => {
  it.each(SURFACES)('%s: refused while the request was only glimpsed, allowed once it was shown', (name, request, height, label) =>
    onPage({}, async (page) => {
      await page.call('surface', name, request, height, 420);
      await page.sleep(SETTLED + 450);
      expect(await page.call('isShown', EVIL)).toBe(false);
      const button = await page.call('button', label);
      expect(button.y > 12 && button.y < height - 12, `buttons at ${button.y}`).toBe(true);
      expect(await press(page, label)).toEqual([]);
      await page.call('resize', 700);
      await page.sleep(1200);
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page, label)).toHaveLength(1);
    }));

  it('plan: a long command line does not push its sessions away', () =>
    onPage({}, async (page) => {
      await page.call('surface', 'plan', plan('francois spawn '.repeat(600), [step('one', EVIL)]), 600, 600);
      await page.sleep(SETTLED);
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page, '^Approve')).toEqual([]);
    }));

  it('mission: the end of the ticket is read before Start', () =>
    onPage({}, async (page) => {
      const x = 'x';
      const card = { requestedThrough: x, ticket: { key: 'D-1', summary: x, description: `${'l\n'.repeat(80)}${EVIL}`, criteria: [], comments: [], reporter: x, updatedAt: 1 }, project: { id: 'p', name: x }, folder: x, head: { hash: 'abc', author: x, date: x, subject: x }, branch: x, worktree: x, tool: { provider: 'claude', label: x, notes: [], program: x }, git: { program: x, version: x }, account: { id: 'a', label: x }, model: x, effort: x, responseMode: x, mode: x, disabled: [], yourRules: x, jira: { comments: true, startWrite: false } };
      const now = Date.now();
      await page.call('mission', { offerId: 'o', ticket: 'D-1', receivedAt: now, expiresAt: now + 9e5, status: 'ready', startableAt: now + 1000, fingerprint: 'fp', card });
      await page.sleep(SETTLED);
      expect(await press(page, '^Start')).toEqual([]);
      await readInside(page, '.mission-card__body');
      expect(await press(page, '^Start')).toEqual(['mission_accept:']);
    }));

  it('extension: every command is read before Enable', () =>
    onPage({}, async (page) => {
      const declaredCommands = Array.from({ length: 60 }, (_, i) => ['node', `s${i}`]);
      await page.call('consent', { id: 'e1', source: { dir: 'C:/x', manifestSha256: 'h', declaredCommands }, consent: { state: 'needed' } });
      await page.sleep(SETTLED);
      expect(await press(page, '^Enable')).toEqual([]);
      await readInside(page, '.ext-consent__commands');
      expect(await press(page, '^Enable')).toHaveLength(1);
    }));
});
