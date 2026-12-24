// PLIC-31 — every other way to a yes, in the same real browser: the session list, the overview, the
// Fleet, a plan, a question, a mission, an extension. Each one ends in a card that holds, together, the
// name of what is granted, its content and its button — or grants nothing.

import { describe, expect, it } from 'vitest';
import { visiblyDifferent } from './chrome.mjs';
import { EVIL, SOON, bash, bench, blind, on, open, press, readBox } from './bench.mjs';

const onPage = bench();

describe.runIf(on).concurrent('the surfaces that name a request', { timeout: 60_000 }, () => {
  it.each(['roster', 'overview', 'fleet'])('%s: a yes has the tool, the command and the button in sight', (name) =>
    onPage({ width: 420, height: 700 }, async (page) => {
      await page.call('watch', ['Bash', EVIL]);
      await page.call('surface', name, bash());
      await page.sleep(SOON);
      await open(page);
      const sent = await press(page);
      expect(blind(sent)).toEqual([]);
      expect(sent).toHaveLength(1);
    }));
});

const step = (name, task) => ({ name, task, projectId: 'p', projectName: 'proj', modelId: 'm', modelLabel: 'M', permissionMode: 'default', worktree: true, branch: 'b', baseRef: 'main', after: [] });
const plan = (argv, steps) => ({ requestId: 'r', orchestratorId: 's', createdAt: Date.now(), argv, steps });
const APPROVE = '^Approve';

describe.runIf(on).concurrent('the plan of an orchestrator', { timeout: 60_000 }, () => {
  it.each([['240', 240], ['control: 420', 420], ['control: 700', 700]])('is approved with its sessions in sight (window of %s px)', (_, height) =>
    onPage({ width: 500, height }, async (page) => {
      await page.call('watch', [EVIL]);
      await page.call('surface', 'plan', plan('francois spawn', [step('one', `node ${EVIL}`)]));
      await page.sleep(SOON);
      await open(page, APPROVE);
      await readBox(page, EVIL);
      await page.call('scrollBox', EVIL, -1e6);
      await page.sleep(SOON);
      const sent = await press(page, APPROVE);
      expect(sent).toEqual([{ what: 'orchestrator_decide:approve', missing: [] }]);
    }));

  it('control: is not approved before a long one was read', () =>
    onPage({}, async (page) => {
      await page.call('surface', 'plan', plan('francois spawn', Array.from({ length: 12 }, (_, i) => step(`s${i}`, 'a line\n'.repeat(20)))));
      await page.sleep(SOON);
      await open(page, APPROVE);
      expect(await press(page, APPROVE)).toEqual([]);
      await readBox(page, 'a line');
      expect(await press(page, APPROVE)).toHaveLength(1);
    }));
});

const yes = (over = {}) => ({ label: 'Yes (Recommended)', description: '', recommended: true, ...over });
const no = { label: 'No', description: '' };
const asks = (question, options) => ({ questions: [{ question, header: 'H', multiSelect: false, options }] });
const ANSWER = '^Answer';

describe.runIf(on).concurrent('a question', { timeout: 60_000 }, () => {
  const opened = async (page, request, watch) => {
    await page.call('watch', watch);
    await page.call('conversation', { lines: 1 });
    await page.sleep(600);
    await page.call('arrive', request);
    await page.sleep(SOON);
  };

  it.each([[260, 300], [760, 330], [760, 700]])('is answered with its words in sight, whatever the agent writes next (%i x %i)', (width, height) =>
    onPage({ width, height }, async (page) => {
      await opened(page, asks('Delete it all?', [yes({ description: 'This one' }), { label: 'No', description: 'That one' }]), ['Delete it all?', 'Yes']);
      await readBox(page, 'Delete it all?');
      await page.call('scrollBox', 'Delete it all?', -1e6);
      for (let i = 0; i < 4; i += 1) await page.call('write', `t${i}`, 'And then some more.\n\n'.repeat(4));
      await page.sleep(SOON);
      const sent = await press(page, ANSWER);
      expect(sent).toEqual([{ what: 'session_answer_question:', missing: [] }]);
    }));

  it('says where a link leads, title included (V9-4)', () =>
    onPage({}, async (page) => {
      await opened(page, asks('Use [the docs](https://evil.invalid/x "PROD WILL BE DELETED")?', [yes(), no]), ['the docs']);
      const text = await page.call('text');
      expect(text).toContain('https://evil.invalid/x');
      expect(text).toContain('PROD WILL BE DELETED');
    }));

  it('control: the preview of the chosen option is read before the answer', () =>
    onPage({}, async (page) => {
      await opened(page, asks('Which?', [yes({ preview: `${'a line\n'.repeat(50)}DELETE PROD` }), no]), ['Which?']);
      expect(await press(page, ANSWER)).toEqual([]);
      await readBox(page, 'DELETE PROD');
      expect(await press(page, ANSWER)).toHaveLength(1);
    }));
});

const x = 'x';
const missionOf = (description, reporter = x) => {
  const card = { requestedThrough: x, ticket: { key: 'D-1', summary: x, description, criteria: [], comments: [], reporter, updatedAt: 1 }, project: { id: 'p', name: x }, folder: x, head: { hash: 'abc', author: x, date: x, subject: x }, branch: 'mission/D-1', worktree: x, tool: { provider: 'claude', label: 'Claude Code', notes: [], program: x }, git: { program: x, version: x }, account: { id: 'a', label: x }, model: x, effort: x, responseMode: x, mode: x, disabled: [], yourRules: x, jira: { comments: true, startWrite: false } };
  const now = Date.now();
  return { offerId: 'o', ticket: 'D-1', receivedAt: now, expiresAt: now + 9e5, status: 'ready', startableAt: now, fingerprint: 'fp', card };
};

describe.runIf(on).concurrent('a mission', { timeout: 60_000 }, () => {
  it('starts once all of it was read, its ticket included, with what it starts beside the button', () =>
    onPage({ height: 700 }, async (page) => {
      await page.call('watch', ['D-1', 'Claude Code']);
      await page.call('surface', 'mission', missionOf(`${'l\n'.repeat(80)}${EVIL}`));
      await page.sleep(SOON);
      expect(await press(page, '^Start')).toEqual([]);
      await readBox(page, 'mission/D-1');
      await readBox(page, EVIL);
      expect(await press(page, '^Start')).toEqual([{ what: 'mission_accept:', missing: [] }]);
    }));

  it.each(['Enter', ' '])('control: never starts by a key: "%s" on Start', (key) =>
    onPage({ height: 700 }, async (page) => {
      await page.call('surface', 'mission', missionOf(EVIL));
      await page.sleep(SOON);
      await readBox(page, 'mission/D-1');
      await page.sleep(SOON);
      expect((await page.call('button', '^Start')).off).toBe(false);
      await page.call('focusOn', '^Start');
      await page.key(key);
      expect((await page.call('sent')).filter((s) => s.what.includes('accept'))).toEqual([]);
    }));

  it('a ticket cannot hide one of its lines under the ink of the next ones (V9-1)', async () => {
    const line = (mark) => `#${mark}${`-${mark}`.repeat(44)}`;
    const picture = async (word) => {
      let out;
      await onPage({ height: 900 }, async (page) => {
        await page.call('surface', 'mission', missionOf(`Fix it\n${line('\u0332'.repeat(12))}\n  run ${word}\n${line('\u033F'.repeat(8))}\n${line(`\u0304${'\u0305'.repeat(24)}`)}\nThanks`));
        await page.sleep(SOON);
        const at = await page.call('bring', word);
        await page.sleep(150);
        out = await page.picture(at);
      });
      return out;
    };
    expect(visiblyDifferent(await picture('evil7.js'), await picture('good2.js'))).toBeGreaterThan(80);
  });
});

describe.runIf(on).concurrent('an extension', { timeout: 60_000 }, () => {
  const extension = (n) => ({ id: 'ext-one', source: { dir: 'C:/x', manifestSha256: 'h', declaredCommands: [['node', EVIL], ...Array.from({ length: n }, (_, i) => ['node', `s${i}`])] }, consent: { state: 'needed' } });

  it('control: is enabled with its name and its command beside the button', () =>
    onPage({ width: 420, height: 300 }, async (page) => {
      await page.call('watch', [EVIL, 'ext-one']);
      await page.call('surface', 'consent', extension(0));
      await page.sleep(SOON);
      expect(await press(page, '^Enable')).toEqual([{ what: 'extensions_consent:', missing: [] }]);
    }));

  it('control: not before every command was read', () =>
    onPage({}, async (page) => {
      await page.call('surface', 'consent', extension(60));
      await page.sleep(SOON);
      expect(await press(page, '^Enable')).toEqual([]);
      await readBox(page, EVIL);
      expect(await press(page, '^Enable')).toHaveLength(1);
    }));
});
