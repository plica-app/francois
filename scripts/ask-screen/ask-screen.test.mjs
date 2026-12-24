// PLIC-31 V9-1, V9-2, V9-3 — nothing is granted that is not on screen at that moment, looked at where
// it matters: the real conversation, scrolling, in a real browser, with an agent that goes on writing.
// The rules themselves are unit-tested (src/lib/ask-gate.test.ts, src/lib/ask-sight.test.ts).
//
// Every test here fails on the code from before the approval zone, but those named "control" and the
// sizes of 900 px high, where the old card had the room to show it all.

import { describe, expect, it } from 'vitest';
import { visiblyDifferent } from './chrome.mjs';
import { ALLOW, EVIL, SOON, bash, bench, blind, on, press, readBox } from './bench.mjs';

const onPage = bench();
const GRANTED = [{ what: 'permissions_decide:allowOnce', missing: [] }];

/** Opens the conversation, then the request arrives in it — or is already there. */
async function ask(page, request, { live = true, lines = 1, watch = ['Bash', EVIL] } = {}) {
  await page.call('watch', watch);
  if (live) {
    await page.call('conversation', { lines });
    await page.sleep(600);
    await page.call('arrive', request);
  } else {
    await page.call('conversation', { lines, waiting: request });
  }
  await page.sleep(SOON);
}

/** The zone has the focus: its keys are for it. */
const into = async (page) => {
  await page.click(await page.call('spot', 'Allow this command?'));
  await page.sleep(SOON);
};

const WAYS = [
  ['opened, short conversation', { live: false }],
  ['opened, long conversation', { live: false, lines: 100 }],
  ['live, short conversation', {}],
  ['live, long conversation', { lines: 100 }],
  ['live, long conversation, reduced motion', { lines: 100, reducedMotion: true }],
];

describe.runIf(on).concurrent('control: an ordinary request', { timeout: 60_000 }, () => {
  it.each(WAYS)('is allowed by a click after about a second (%s)', (_, { reducedMotion, ...way }) =>
    onPage({ reducedMotion }, async (page) => {
      await ask(page, bash(), way);
      expect((await press(page)).map((s) => s.what)).toEqual(['permissions_decide:allowOnce']);
    }));

  it('is allowed by its key', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await into(page);
      await page.key('1');
      expect((await page.call('sent')).map((s) => s.what)).toEqual(['permissions_decide:allowOnce']);
    }));

  it('is denied by its key', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await into(page);
      await page.key('2');
      expect((await page.call('sent')).map((s) => s.what)).toEqual(['permissions_decide:denyOnce']);
    }));

  it.each(['Enter', ' '])('is allowed by "%s" on its focused button', (key) =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await page.call('focusOn', ALLOW);
      await page.key(key);
      expect((await page.call('sent')).map((s) => s.what)).toEqual(['permissions_decide:allowOnce']);
    }));

  it('is not allowed by what was meant for something else: a click or a key in its first moment', () =>
    onPage({}, async (page) => {
      await page.call('conversation', { lines: 1 });
      await page.sleep(600);
      await page.call('arrive', bash());
      await page.click(await page.call('spot', 'Allow this command?'));
      await page.sleep(250);
      await page.key('1');
      expect(await press(page)).toEqual([]);
    }));

  it('leaves the digits typed in the composer alone', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await page.call('focusOn', 'composer');
      await page.key('1');
      expect(await page.call('sent')).toEqual([]);
    }));
});

/** The agent writes `lines` more lines, in a few goes, as its request waits. */
async function goOnWriting(page, lines) {
  for (let i = 0; i < 5; i += 1) {
    await page.call('write', `t${i}`, `${'The tests look fine so far.\n\n'.repeat(Math.ceil(lines / 5))}`);
    await page.sleep(120);
  }
}

describe.runIf(on).concurrent('V9-2: what comes after the request', { timeout: 60_000 }, () => {
  const LONG_ENOUGH = `node ${EVIL}\n${'echo ok\n'.repeat(13)}echo LAST`;

  // The pane of the review: at each of these heights the old card kept its buttons and lost its command.
  it.each([560, 680, 740, 800, 860, 900])('text and a second request never push it away (window of %i px)', (height) =>
    onPage({ width: 760, height }, async (page) => {
      await ask(page, bash(LONG_ENOUGH), { live: false });
      await readBox(page, 'LAST');
      await page.call('scrollBox', EVIL, -1e6);
      await page.sleep(SOON);
      await goOnWriting(page, 10);
      await page.call('arrive', bash('git status', { id: 'b' }));
      await page.sleep(SOON);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it.each([
    ['text', (page) => goOnWriting(page, 60)],
    ['a second request', (page) => page.call('arrive', bash('git status', { id: 'b' }))],
    ['a question', (page) => page.call('arrive', { id: 'b', questions: [{ question: 'Continue?', header: 'H', multiSelect: false, options: [{ label: 'Yes', description: '' }] }] })],
    ["a subagent's request", (page) => page.call('arrive', bash('git status', { id: 'b', ask: { agentId: 'x' } }))],
  ])('neither moves the button nor makes it blink: %s', (_, more) =>
    onPage({ height: 700 }, async (page) => {
      await ask(page, bash());
      const before = await page.call('button', ALLOW);
      expect(before.off).toBe(false);
      const after = [];
      void more(page);
      for (let i = 0; i < 15; i += 1) {
        after.push(await page.call('button', ALLOW));
        await page.sleep(80);
      }
      expect(after.filter((b) => b === null || b.off || b.x !== before.x || b.y !== before.y)).toEqual([]);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('one request at a time, the first one first, the others counted', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await page.call('arrive', bash('node second.js', { id: 'b' }));
      await page.call('arrive', bash('node third.js', { id: 'c' }));
      await page.sleep(SOON);
      expect(await page.call('text')).toMatch(/2 more/);
      await page.call('watch', [EVIL]);
      expect(await press(page)).toEqual(GRANTED);
      // The click that comes too soon after is not an answer to the next one.
      await page.call('settle', 'a');
      await page.sleep(200);
      expect(await press(page)).toHaveLength(1);
      await page.call('watch', ['Bash', 'second.js']);
      await page.sleep(SOON);
      expect(await press(page)).toEqual([...GRANTED, ...GRANTED]);
    }));

  it('control: a key held down answers one request at most', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await page.call('arrive', bash('node second.js', { id: 'b' }));
      await page.sleep(SOON);
      await page.call('focusOn', ALLOW);
      await page.key('Enter');
      expect(await page.call('sent')).toEqual(GRANTED);
      await page.call('settle', 'a');
      await into(page);
      await page.key('1', { held: 25 });
      expect(blind(await page.call('sent'))).toEqual([]);
      expect((await page.call('sent')).length).toBeLessThanOrEqual(2);
    }));
});

// The launcher's `ask` list (neutralize.rs), each with a word of what it would do.
const TOOLS = [
  ['Bash', { command: 'run MARK' }],
  ['PowerShell', { command: 'Remove-Item -Recurse MARK' }],
  ['Monitor', { command: 'tail MARK' }],
  ['Skill', { skill: 'MARK', args: 'x' }],
  ['Agent', { description: 'd', prompt: 'MARK', isolation: 'worktree' }],
  ['Task', { description: 'd', prompt: 'MARK' }],
  ['Workflow', { script: 'MARK' }],
  ['Edit', { file_path: 'a.ts', old_string: 'x', new_string: 'MARK' }],
  ['Write', { file_path: 'a.ts', content: `MARK\n${'line\n'.repeat(9)}` }],
  ['NotebookEdit', { notebook_path: 'a.ipynb', new_source: 'MARK' }],
  ['WebFetch', { url: 'https://a.example/MARK', prompt: 'p' }],
  ['WebSearch', { query: 'MARK' }],
  ['LSP', { operation: 'MARK', filePath: 'a.ts' }],
  ['mcp__server__delete_everything', { sql: 'MARK' }],
];

describe.runIf(on).concurrent('V9-3: the name of the tool stands by the button', { timeout: 60_000 }, () => {
  it.each(TOOLS)('%s: granted with its name and its content in sight, whatever the agent writes next', (tool, input) =>
    onPage({ width: 760, height: 420 }, async (page) => {
      await ask(page, { tool, input }, { watch: [tool, 'MARK'] });
      await readBox(page, 'MARK');
      await page.call('scrollBox', 'MARK', -1e6);
      await goOnWriting(page, 10);
      await page.sleep(SOON);
      expect(await press(page)).toEqual(GRANTED);
    }));
});

const SIZES = [260, 420, 900].flatMap((width) => [240, 370, 900].flatMap((height) => [1, 1.25, 1.5].map((zoom) => ({ width, height, zoom }))));

describe.runIf(on).concurrent('every size and zoom', { timeout: 60_000 }, () => {
  it.each(SIZES)('$width x $height at $zoom: name, command, warning and button together', (size) =>
    onPage(size, async (page) => {
      await ask(page, bash(`rm -rf x; node ${EVIL}`), { watch: ['Bash', EVIL, 'recursively'], lines: 30 });
      await goOnWriting(page, 5);
      await page.sleep(SOON);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it.each([['', 260, 240], ['', 420, 370], ['control: ', 900, 700]])('%s%i x %i: all four choices and a long command, once it was read', (_, width, height) =>
    onPage({ width, height }, async (page) => {
      const command = `node ${EVIL}\n${'echo ok\n'.repeat(30)}echo LAST`;
      await ask(page, bash(command, { ask: { allowedDecisions: ['allowOnce', 'allowAlways', 'denyOnce', 'denyAlways'], pattern: 'Bash(node:*)' } }), { watch: ['Bash'] });
      expect(await press(page)).toEqual([]);
      await readBox(page, 'LAST');
      expect(await press(page)).toEqual(GRANTED);
    }));
});

describe.runIf(on).concurrent('a request that does not fit', { timeout: 60_000 }, () => {
  const LONG = `${'echo ok\n'.repeat(60)}node ${EVIL}\n${'echo ok\n'.repeat(60)}echo LAST`;

  it('control: is not allowed before it was read, nor after a jump to its end, and says why', () =>
    onPage({}, async (page) => {
      await ask(page, bash(LONG), { watch: ['Bash'] });
      expect(await page.call('text')).toMatch(/more lines? .*below/);
      expect(await press(page)).toEqual([]);
      await page.call('scrollBox', 'LAST', 1e6);
      await page.sleep(SOON);
      expect(await press(page)).toEqual([]);
      await page.call('scrollBox', 'LAST', -1e6);
      await page.sleep(300);
      await readBox(page, 'LAST');
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('its other arguments are read too, and never push the command away', () =>
    onPage({}, async (page) => {
      const input = { command: `node ${EVIL}` };
      for (let i = 0; i < 8; i += 1) input[`option${i}`] = 'word '.repeat(600);
      await ask(page, { input }, { watch: ['Bash'] });
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page)).toEqual([]);
    }));

  it("5,000 characters of the agent's own words push nothing, and need not be read", () =>
    onPage({ height: 500 }, async (page) => {
      await ask(page, { input: { command: `node ${EVIL}`, description: 'Runs the unit tests of the project. '.repeat(150) } });
      expect(await press(page)).toEqual(GRANTED);
    }));
});

describe.runIf(on).concurrent('why it asks, which may quote the agent', { timeout: 60_000 }, () => {
  const because = (decisionReason) => bash(`node ${EVIL}`, { ask: { decisionReason, decisionReasonType: 'hook', decisionReasonHookEvent: 'PreToolUse' } });

  it('control: 3,000 characters of it are read in a box of their own, with the command still beside the button', () =>
    onPage({ height: 700 }, async (page) => {
      await ask(page, because(`${'It is only a test run. '.repeat(130)}LAST`));
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page)).toEqual([]);
      await readBox(page, 'LAST');
      expect(await page.call('isShown', EVIL)).toBe(true);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('control: a short one is allowed after about a second', () =>
    onPage({ height: 700 }, async (page) => {
      await ask(page, because('protected branch'));
      expect(await press(page)).toEqual(GRANTED);
    }));
});

describe.runIf(on).concurrent('a zone nobody can be looking at', { timeout: 60_000 }, () => {
  it.each(['blurred', 'control: hidden'])('grants nothing while the window is %s, nor just after', (how) =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await into(page);
      await page.call('away', how.replace('control: ', ''));
      await page.sleep(300);
      expect(await press(page)).toEqual([]);
      await page.key('1');
      expect(await page.call('sent')).toEqual([]);
      await page.call('away', null);
      await page.sleep(200);
      expect(await press(page)).toEqual([]);
      await page.sleep(SOON);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('control: grants nothing by a key while something covers it, nor just after', () =>
    onPage({}, async (page) => {
      await ask(page, bash());
      await into(page);
      await page.call('cover', true);
      await page.sleep(300);
      await page.key('1');
      await page.call('focusOn', ALLOW);
      await page.key('Enter');
      expect(await page.call('sent')).toEqual([]);
      await page.call('cover', false);
      await page.sleep(200);
      expect(await press(page)).toEqual([]);
    }));
});

const [OVER, UNDER, BAR, DOUBLE] = ['\u0305', '\u0332', '\u0304', '\u033F'];
/** A comment whose every letter carries `mark`. */
const comment = (mark, length = 44) => `#${mark}${`-${mark}`.repeat(length)}`;
/** The recipe of the review: a line drawn under the one above, two piles drawn over the ones below. */
const PILES = (name) => `npm test\n${comment(UNDER.repeat(12))}\n  node ${name}\n${comment(DOUBLE.repeat(8))}\n${comment(BAR + OVER.repeat(24))}\necho done`;
/** The same marks two by two: not named, so only the edge of their own line holds them. */
const PAIRS = (name) => `npm test\n${comment(UNDER + DOUBLE)}\n  node ${name}\n${comment(DOUBLE + OVER)}\n${comment(BAR + OVER)}\necho done`;
const MASKS = [
  ['piles of marks on the lines around', PILES],
  ['control: pairs of marks on the lines around', PAIRS],
  ['control: one long line that wraps around it', (name) => `: ${`-${UNDER}${DOUBLE}`.repeat(220)}; node ${name}; : ${`-${DOUBLE}${OVER}`.repeat(220)}`],
  ['control: enclosing marks around it', (name) => `: x\u20DD\u0489; node ${name} x\u0489\u20DD`],
  ['control: very large letters around it', (name) => `# ${'\uFDFD'.repeat(9)}\nnode ${name}\n# ${'\u{1242B}\uFDFD'.repeat(9)}`],
];

// `elementFromPoint` never sees this: the ink of a letter is not a box. Pictures are compared.
describe.runIf(on).concurrent('V9-1: ink that spills over the line next to it', { timeout: 60_000 }, () => {
  /** The place of the name in the card, once granted or not, and whether it was. */
  const pictureOf = async (command, zoom) => {
    let picture;
    await onPage({ zoom }, async (page) => {
      await ask(page, bash(command('evil7.js')), { watch: ['Bash'] });
      const at = await page.call('bring', 'evil7.js');
      await page.sleep(150);
      picture = { at, one: await page.picture(at) };
    });
    await onPage({ zoom }, async (page) => {
      await ask(page, bash(command('good2.js')), { watch: ['Bash'] });
      const at = await page.call('bring', 'good2.js');
      await page.sleep(150);
      picture.two = await page.picture(at);
    });
    return visiblyDifferent(picture.one, picture.two);
  };

  it.each(MASKS.flatMap(([name, command]) => [1, 1.25, 1.5].map((zoom) => [name, zoom, command])))('%s, zoom %f: two commands still look like two', async (_, zoom, command) => {
    const plain = await pictureOf((name) => `node ${name}`, zoom);
    expect(plain).toBeGreaterThan(80);
    expect(await pictureOf(command, zoom)).toBeGreaterThan(plain * 0.9);
  });
});
