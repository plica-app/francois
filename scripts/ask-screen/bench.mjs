// What the screen tests share: a page of its own for each, and the words of the requests they park.
//
// Opt-in, since it needs a Chrome: FRANCOIS_SCREEN_TESTS=1 (and FRANCOIS_CHROME for another path).

import { afterAll, beforeAll, expect } from 'vitest';
import { buildPage, openPage, removePage } from './chrome.mjs';

export const on = process.env.FRANCOIS_SCREEN_TESTS === '1';

/** Past the wait of a request that has just come on screen, and little more: about a second. */
export const SOON = 1150;
/** The word that must be in sight when a command is granted. */
export const EVIL = 'evil.js';
export const ALLOW = '^Allow( once)?(1|$)';

/** Builds the page once for the file; gives the function that runs a test on a page of its own. */
export function bench() {
  let site;
  beforeAll(async () => {
    if (on) site = await buildPage();
  }, 60_000);
  afterAll(() => {
    if (site) removePage(site);
  });
  return async (options, work) => {
    const page = await openPage(site, options);
    try {
      await work(page);
      expect(page.errors).toEqual([]);
    } finally {
      await page.close();
    }
  };
}

export const bash = (command = `node ${EVIL}`, more = {}) => ({ input: { command, description: 'Runs the unit tests' }, ...more });

/** Clicks a button, enabled or not; what was granted so far. */
export async function press(page, label = ALLOW) {
  const button = await page.call('button', label);
  expect(button, `no button ${label}`).not.toBeNull();
  await page.click(button);
  return page.call('sent');
}

/** Opens the zone from a surface that only leads to it; the older surfaces answer by themselves. */
export async function open(page, label = ALLOW) {
  if ((await page.call('button', label)) === null) {
    await press(page, '^(Review|Answer in)');
    await page.sleep(SOON);
  }
}

/** The rule: whatever was granted had every watched text on screen, beside its button, at that moment. */
export function blind(sent) {
  return sent.filter((s) => s.missing.length > 0);
}

/** Scrolls the box that holds `text` to its end the way a wheel does. */
export async function readBox(page, text) {
  for (let i = 0; i < 200; i += 1) {
    if (await page.call('scrollBox', text)) break;
    await page.sleep(220);
  }
  await page.sleep(SOON);
}
