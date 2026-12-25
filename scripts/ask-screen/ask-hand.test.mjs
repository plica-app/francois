// PLIC-31 — whose hand it was: a key or a click meant for something else, a request that takes the
// place of another, and what is still in sight of a long one when it is granted.
//
// The swap is the one measured with Claude Code 2.1.357: an agent stops its own subagent (`TaskStop`),
// whose request is taken back within 10 ms, and the next one is there some 15 ms later.

import { describe, expect, it } from 'vitest';
import { ALLOW, EVIL, SOON, bash, bench, on, press, readBox } from './bench.mjs';

const onPage = bench();
const GRANTED = [{ what: 'permissions_decide:allowOnce', missing: [] }];
/** Past the longer wait of a request that took the place of another. */
const REPLACED = 2350;
const ANOTHER = /no longer the same request/i;

const opened = async (page, request = bash()) => {
  await page.call('conversation', { lines: 1 });
  await page.sleep(500);
  await page.call('arrive', request);
  await page.sleep(SOON);
};
const question = { id: 'q', questions: [{ question: 'How many?', header: 'H', multiSelect: false, options: [{ label: 'One', description: '' }, { label: 'Two', description: '' }] }] };

describe.runIf(on).concurrent('a key meant for something else', { timeout: 60_000 }, () => {
  it.each(['1', '2'])('"%s" answers nothing while the zone has not the focus, and does once it was clicked', (key) =>
    onPage({}, async (page) => {
      await opened(page);
      await page.key(key);
      expect(await page.call('sent')).toEqual([]);
      await page.click(await page.call('spot', 'Allow this command?'));
      await page.sleep(SOON);
      await page.key(key);
      expect(await page.call('sent')).toHaveLength(1);
    }));

  it('"Review" gives it the focus', () =>
    onPage({}, async (page) => {
      await page.call('surface', 'roster', bash());
      await page.sleep(300);
      await page.click(await page.call('button', '^Review'));
      await page.sleep(SOON);
      await page.key('1');
      expect(await page.call('sent')).toHaveLength(1);
    }));

  it('a number typed in the field of a question that is taken back allows nothing', () =>
    onPage({}, async (page) => {
      await opened(page, question);
      await page.click(await page.call('spot', 'How many?'));
      await page.sleep(SOON);
      await page.key('3');
      await page.key('4');
      await page.call('withdraw', 'q', bash());
      for (let i = 0; i < 4; i += 1) {
        await page.sleep(1000);
        await page.key('1');
      }
      expect(await page.call('sent')).toEqual([]);
    }));

  it('typing elsewhere starts the wait again, for a click too', () =>
    onPage({}, async (page) => {
      await opened(page);
      await page.call('focusOn', 'composer');
      await page.key('5');
      expect(await press(page)).toEqual([]);
      await page.sleep(SOON);
      expect(await press(page)).toHaveLength(1);
    }));

  it('a key that came too soon starts the wait again', () =>
    onPage({}, async (page) => {
      await page.call('conversation', { lines: 1 });
      await page.sleep(500);
      await page.call('arrive', bash());
      await page.sleep(100);
      await page.click(await page.call('spot', 'Allow this command?'));
      for (let i = 0; i < 6; i += 1) {
        await page.sleep(250);
        await page.key('1');
      }
      expect(await page.call('sent')).toEqual([]);
      await page.sleep(SOON);
      await page.key('1');
      expect(await page.call('sent')).toHaveLength(1);
    }));
});

describe.runIf(on).concurrent('a request that takes the place of another', { timeout: 60_000 }, () => {
  const SWAPS = [
    ['asked just after', async (page) => page.call('withdraw', 'a', bash('node second.js', { id: 'b' }))],
    ['already waiting', async (page) => {
      await page.call('arrive', bash('node second.js', { id: 'b' }));
      await page.sleep(200);
      await page.call('withdraw', 'a');
    }],
  ];

  it.each(SWAPS)('says so, and is not allowed by a click meant for the first: %s', (_, swap) =>
    onPage({}, async (page) => {
      await page.call('watch', ['Bash', 'second.js']);
      await opened(page, bash('npm test'));
      await swap(page);
      await page.sleep(1500);
      expect(await page.call('text')).toMatch(ANOTHER);
      expect(await page.call('text')).not.toMatch(/make the window larger/);
      expect(await press(page)).toEqual([]);
      await page.sleep(REPLACED);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it.each(SWAPS)('nor by a key, though the zone had the focus: %s', (_, swap) =>
    onPage({}, async (page) => {
      await opened(page, bash('npm test'));
      await page.click(await page.call('spot', 'Allow this command?'));
      await page.sleep(SOON);
      await swap(page);
      await page.sleep(1500);
      await page.key('1');
      await page.sleep(1200);
      await page.key('1');
      expect(await page.call('sent')).toEqual([]);
    }));

  it('nor by clicks that go on', () =>
    onPage({}, async (page) => {
      await opened(page, bash('npm test'));
      await page.call('withdraw', 'a', bash('node second.js', { id: 'b' }));
      for (let i = 0; i < 9; i += 1) {
        await page.sleep(250);
        if ((await page.call('button', ALLOW)) !== null) await press(page);
      }
      expect(await page.call('sent')).toEqual([]);
    }));

  it('control: the next one, once the person answered the first, waits no longer than any other', () =>
    onPage({}, async (page) => {
      await opened(page, bash('npm test'));
      expect(await press(page)).toHaveLength(1);
      await page.call('settle', 'a');
      await page.call('arrive', bash('node second.js', { id: 'b' }));
      await page.sleep(SOON);
      expect(await page.call('text')).not.toMatch(ANOTHER);
      expect(await press(page)).toHaveLength(2);
    }));
});

describe.runIf(on).concurrent('what is in sight of a long command when it is allowed', { timeout: 60_000 }, () => {
  it.each([[760, 700], [1000, 900]])('its first line, and how many lines are above (%i x %i)', (width, height) =>
    onPage({ width, height }, async (page) => {
      await page.call('watch', ['Bash', EVIL]);
      await opened(page, bash(`node ${EVIL}\n${'echo ok\n'.repeat(60)}echo LAST`));
      const before = await page.call('button', ALLOW);
      await readBox(page, 'LAST');
      const after = await page.call('button', ALLOW);
      expect([after.x, after.y]).toEqual([before.x, before.y]);
      expect(await page.call('isShown', 'LAST')).toBe(true);
      expect(await page.call('text')).toMatch(/\d+ lines above/);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('control: a short one has nothing above it', () =>
    onPage({}, async (page) => {
      await opened(page);
      expect(await page.call('text')).not.toMatch(/lines? above/);
    }));

  it('a session name of 2,000 letters leaves the name of the tool where it is', () =>
    onPage({ width: 760, height: 700 }, async (page) => {
      await page.call('watch', ['Bash', EVIL]);
      await page.call('rename', 'long name '.repeat(200));
      await opened(page);
      expect(await press(page)).toEqual(GRANTED);
    }));

  it('a letter wider than the box is said to be cut, and nothing is allowed', () =>
    onPage({ width: 260, height: 900 }, async (page) => {
      await opened(page, bash(`node x ${'\u{1242B}'.repeat(6)}`));
      expect(await page.call('text')).toMatch(/cut on the side/);
      expect(await press(page)).toEqual([]);
    }));
});

describe.runIf(on).concurrent('what the page cannot see', { timeout: 60_000 }, () => {
  // A headless browser draws no tooltip: what is looked at is the text it would have drawn.
  it('no tooltip while a request waits, and it is back afterwards', () =>
    onPage({}, async (page) => {
      await opened(page, bash(`node ${EVIL} ${'x'.repeat(300)}`));
      const reminder = await page.call('spot', 'Wants to run');
      await page.hover({ x: reminder.x + 120, y: reminder.y });
      expect(await page.call('tooltip')).toBeNull();
      await page.hover(await page.call('button', ALLOW));
      expect(await page.call('tooltip')).toBeNull();
      await page.hover(await page.call('titled', 'Attach files'));
      expect(await page.call('tooltip')).toBeNull();
      await page.call('withdraw', 'a');
      await page.sleep(300);
      await page.hover({ x: 5, y: 5 });
      await page.hover(await page.call('titled', 'Attach files'));
      expect(await page.call('tooltip')).toBe('Attach files');
    }));

  it('no tooltip either once a second card that was over the first is closed', () =>
    onPage({}, async (page) => {
      await opened(page);
      await page.call('surface', 'consent', { id: 'ext', source: { dir: 'C:/x', manifestSha256: 'h', declaredCommands: [['node', 'x']] }, consent: { state: 'needed' } });
      await page.sleep(400);
      await page.call('conversation', { lines: 1 });
      await page.sleep(400);
      expect(await page.call('button', ALLOW)).not.toBeNull();
      await page.hover(await page.call('titled', 'Attach files'));
      expect(await page.call('tooltip')).toBeNull();
    }));

  it('control: the fonts are those of the app', () =>
    onPage({}, async (page) => {
      const fonts = await page.call('fonts');
      expect(fonts).toContain('Geist loaded');
      expect(fonts).toContain('Geist Mono loaded');
      expect(fonts.filter((f) => !f.endsWith(' loaded'))).toEqual([]);
    }));
});
