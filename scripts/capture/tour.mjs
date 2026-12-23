// The README GIF: a 20-second tour at 12 fps. Cues are frame indices, so the
// script reads against the same clock the encoder replays.
//
//   node scripts/capture/capture-web.mjs scripts/capture/tour.mjs --width 1280 --height 800
//
// Clicks rather than the single-letter shortcuts: the composer has focus on
// boot and would swallow them.

const NAV = { overview: 1, sessions: 2, github: 3, code: 4 };
const nav = (name) => `.app-bar__nav-item:nth-of-type(${NAV[name]})`;
const view = (label) => `.view-switcher__segment[aria-label="${label}"]`;

export default async (page) => {
  await page.waitFor('.roster-row');
  await page.wait(2500);
  await page.click('.conv-density-hint');
  await page.wait(1500);

  await page.record('frames', {
    frames: 240,
    fps: 12,
    cues: {
      54: () => page.click(view('Changes')),
      70: () => page.click('.diff-tree >> retry.ts'),
      100: () => page.click(view('Terminal')),
      126: () => page.click(nav('github')),
      156: () => page.click(nav('sessions')),
      160: () => page.click('.roster-row__name >> release-0.48'),
      204: () => page.key('k', 'ctrl'),
      210: () => page.type('mod', 160),
      234: () => page.key('Escape'),
    },
  });
};
