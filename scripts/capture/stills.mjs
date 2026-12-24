// The stills the README and the docs embed. Run at 2x so they stay sharp:
//
//   node scripts/capture/capture-web.mjs scripts/capture/stills.mjs --scale 2 --out docs/public/screenshots
//
// Order matters: the session shots come first because the demo boots on
// `orbit-api`, and the orchestrator comes last because its fleet repeats the
// names the earlier steps click on.

const NAV = { overview: 1, sessions: 2, github: 3, code: 4 };
const nav = (name) => `.app-bar__nav-item:nth-of-type(${NAV[name]})`;

export default async (page) => {
  await page.waitFor('.roster-row');
  await page.wait(2500);

  // Detailed density shows the step thread; Focus would fold it to one line.
  await page.click('.conv-density-hint');
  await page.wait(13500);
  await page.shot('session');

  await page.click('[title="Switch to light theme"]');
  await page.wait(1200);
  await page.shot('session-light');
  await page.click('[title="Switch to dark theme"]');
  await page.wait(600);

  await page.click('.view-switcher__segment[aria-label="Changes"]');
  await page.wait(1500);
  await page.shot('changes');
  await page.click('.view-switcher__segment[aria-label="Conversation"]');

  await page.click(nav('github'));
  await page.wait(2500);
  await page.shot('github');

  await page.click(nav('sessions'));
  await page.wait(600);
  await page.click('.roster-row__name >> release-0.48');
  await page.wait(3000);
  await page.shot('orchestrator');
};
