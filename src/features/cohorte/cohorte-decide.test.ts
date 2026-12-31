// The words and sections of the Decide tab (FR-5 to FR-13).
import { describe, expect, it } from 'vitest';
import type {
  CohorteChanges,
  CohorteDecide,
  CohorteProof,
  CohorteRedChecks,
  CohorteRepair,
  CohorteTicketDetail,
} from '../../../contract/cohorte-tickets';
import { decideView, redView, workText, type DecideInput } from './cohorte-decide';

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});
const cp3 = { kind: 'checkpoint' as const, checkpoint: 3 as const, since: 10, reason: 'The review is clean.', questions: [], answers: [] };
const proof = (over: Partial<CohorteProof> = {}): CohorteProof => ({
  total: 0,
  notProven: 0,
  proven: 0,
  unknown: 0,
  open: [],
  provenIds: [],
  provenBy: [],
  ...over,
});
const decide = (over: Partial<CohorteDecide> = {}): CohorteDecide => ({ since: 10, points: [], items: [], criteria: proof(), choices: [], ...over });
const view = (over: Partial<DecideInput> = {}) =>
  decideView({ detail: detail({ ask: cp3 }), decide: decide(), red: undefined, changes: null, reading: false, ...over });
const section = (v: ReturnType<typeof view>, key: string) => v.sections.find((s) => s.key === key);
const keys = (v: ReturnType<typeof view>) => v.sections.map((s) => s.key);

describe('the heading (FR-6)', () => {
  it('is the ask title and Cohorte reason, when the tab holds the ask', () => {
    expect(view().heading).toMatchObject({ title: 'Ready to ship', reason: 'The review is clean.' });
  });

  it('drops a reason that only says the title again, and says a missing one', () => {
    expect(view({ detail: detail({ ask: { ...cp3, reason: 'Ready to ship.' } }) }).heading?.reason).toBeNull();
    expect(view({ detail: detail({ ask: { ...cp3, reason: undefined } }) }).heading?.missing).toEqual(['Cohorte gives no reason']);
  });

  it('is absent for a ticket that asks nothing', () => {
    expect(view({ detail: detail(), decide: undefined }).heading).toBeNull();
  });
});

describe('an old account (FR-5)', () => {
  it('draws nothing of decide, and says it is reading, then that it could not', () => {
    const stale = decide({ since: 9, choices: [{ question: 'q?', chosen: 'a' }], costUsd: 1 });
    const reading = view({ decide: stale, reading: true });
    expect(reading.status).toBe('Reading what there is to decide…');
    expect(reading.sections).toEqual([]);
    expect(reading.costs).toEqual([]);
    expect(reading.heading?.reason).toBe('The review is clean.');
    expect(view({ decide: stale }).status).toBe('Could not read what there is to decide.');
  });

  it('does not say it is reading when no read runs, though the dates still differ', () => {
    // A `lost` ask is dated by its waiting entry, `decide` by the checkpoint: they may never match.
    const stale = decide({ since: 9 });
    expect(view({ decide: stale }).status).toBe('Could not read what there is to decide.');
  });

  it('keeps the changes, with no status, for an ask the tab does not hold', () => {
    const asking = detail({ ask: { kind: 'question', since: 10, questions: [], answers: [] } });
    const stale = decide({ since: 9 });
    const changes: CohorteChanges = { groups: [], files: 1, more: 0 };
    for (const held of [asking, detail()]) {
      const v = view({ detail: held, decide: stale, changes });
      expect(v.status).toBeNull();
      expect(v.changes?.figure).toBe('1 file');
    }
    expect(view({ detail: asking, decide: stale, reading: true }).status).toBe('Reading what there is to decide…');
  });

  it('never leaves the tab empty', () => {
    const asking = detail({ ask: { kind: 'question', since: 10, questions: [], answers: [] } });
    const stale = decide({ since: 9 });
    expect(view({ detail: asking, decide: stale }).status).toBe('Could not read what there is to decide.');
    expect(view({ detail: asking, decide: stale, red: { pr: 1 } as CohorteRedChecks }).status).toBeNull();
  });

  it('compares a missing date too', () => {
    expect(view({ decide: decide({ since: undefined }) }).status).not.toBeNull();
    expect(view({ detail: detail(), decide: decide({ since: undefined }) }).status).toBeNull();
  });

  it('says nothing when the dates match', () => {
    expect(view().status).toBeNull();
  });
});

describe('unknown is said (FR-7)', () => {
  it('shows what Cohorte could not read', () => {
    expect(view({ decide: decide({ unread: 'the plan is gone' }) }).unread).toBe('the plan is gone');
    expect(view().unread).toBeNull();
  });

  it('counts unknown apart, never under Proven', () => {
    const v = view({ decide: decide({ criteria: proof({ total: 3, unknown: 2, proven: 1, provenIds: [{ id: 'C1' }] }) }) });
    expect(section(v, 'unknown')).toMatchObject({ label: 'Not known', figure: '2 of 3 criteria' });
    expect(section(v, 'proven')).toMatchObject({ figure: '1 of 3 criteria' });
    expect(section(v, 'proven')?.items).toHaveLength(1);
  });

  it('with no criterion says it only when something was unread or the ticket is ready', () => {
    for (const over of [{ unread: 'x' }, { ready: true as const }, { unread: 'x', ready: true as const }]) {
      const v = view({ decide: decide(over) });
      expect(section(v, 'unknown')?.items.map((i) => i.text)).toEqual(['What is proven is not known']);
      expect(section(v, 'proven')).toBeUndefined();
    }
    expect(keys(view())).toEqual([]);
  });
});

describe('criteria (FR-8)', () => {
  it('lists the open ones with why and the deferral, and counts the others', () => {
    const v = view({
      decide: decide({
        criteria: proof({ total: 4, notProven: 3, proven: 1, open: [{ text: 'one', why: 'no data', deferred: true }, { text: 'two' }] }),
      }),
    });
    const not = section(v, 'notProven');
    expect(not).toMatchObject({ label: 'Not proven', figure: '3 of 4 criteria', tone: 'attention', more: 'and 1 more' });
    expect(not?.items.map((i) => [i.text, i.why, i.deferred])).toEqual([
      ['one', 'no data', true],
      ['two', undefined, undefined],
    ]);
  });

  it('lists the proven by plan text, else id, saying by what once', () => {
    const v = view({
      decide: decide({
        criteria: proof({ total: 3, proven: 3, provenIds: [{ id: 'C1', text: 'It works' }, { id: 'C2' }], provenBy: ['tests', 'review'] }),
      }),
    });
    const proven = section(v, 'proven');
    expect(proven).toMatchObject({ figure: '3 of 3 criteria', tone: 'success', provenBy: ['tests', 'review'], more: 'and 1 more' });
    expect(proven?.items.map((i) => i.text)).toEqual(['It works', 'C2']);
  });

  it('has no Proven section when nothing is', () => {
    expect(keys(view({ decide: decide({ criteria: proof({ total: 1, notProven: 1 }) }) }))).toEqual(['notProven']);
  });

  it('says one criterion as one', () => {
    expect(section(view({ decide: decide({ criteria: proof({ total: 1, notProven: 1 }) }) }), 'notProven')?.figure).toBe('1 of 1 criterion');
  });
});

describe('decided for you (FR-9)', () => {
  const choices = [{ question: 'Where?', chosen: 'Here', why: 'The plan said so' }];
  it('says shipping confirms them only when ready, and counts the small ones', () => {
    const v = view({ decide: decide({ ready: true, choices, smallChoices: 3 }) });
    expect(section(v, 'decided')).toMatchObject({ figure: 'shipping confirms them', more: 'and 3 small choices made without a question' });
    expect(section(v, 'decided')?.items[0]).toMatchObject({ text: 'Where?', chosen: 'Here', why: 'The plan said so' });
    expect(section(view({ decide: decide({ choices, smallChoices: 1 }) }), 'decided')?.figure).toBeUndefined();
    expect(section(view({ decide: decide({ choices, smallChoices: 1 }) }), 'decided')?.more).toBe('and 1 small choice made without a question');
  });

  it('is there for small choices alone, and absent with none', () => {
    expect(section(view({ decide: decide({ smallChoices: 2 }) }), 'decided')?.items).toEqual([]);
    expect(section(view(), 'decided')).toBeUndefined();
  });
});

describe('a stop (FR-10)', () => {
  it('says what each point and item is and needs', () => {
    const v = view({
      decide: decide({
        points: [{ what: 'A', where: 'src/a.ts', needs: 'a choice' }, { what: 'B' }],
        items: [{ item: 'C', why: 'no key' }],
      }),
    });
    expect(section(v, 'points')).toMatchObject({ label: 'Open points' });
    expect(section(v, 'points')?.items).toEqual([
      { glyph: 'approval', text: 'A', where: 'src/a.ts', needs: 'a choice' },
      { glyph: 'approval', text: 'B', where: undefined, needs: null },
    ]);
    expect(section(v, 'items')?.items[0]).toMatchObject({ text: 'C', why: 'no key', needs: null });
    expect(section(v, 'items')?.label).toBe('No stage can do this');
  });

  it('keeps the order of FR-6', () => {
    const v = view({
      decide: decide({
        points: [{ what: 'p' }],
        items: [{ item: 'i' }],
        choices: [{ question: 'q', chosen: 'c' }],
        criteria: proof({ total: 3, notProven: 1, proven: 1, unknown: 1, provenIds: [{ id: 'C' }] }),
      }),
    });
    expect(keys(v)).toEqual(['points', 'items', 'notProven', 'unknown', 'decided', 'proven']);
  });
});

describe('beside (FR-11)', () => {
  const changes: CohorteChanges = {
    files: 7,
    more: 0,
    groups: [{ name: 'core', additions: 160, deletions: 40, files: Array.from({ length: 5 }, (_, i) => ({ path: `${i}`, status: 'modified' as const, additions: 1, deletions: 0, binary: false })) }],
  };

  it('gives the changes by part, the review left-overs and the figures', () => {
    const v = view({
      changes,
      decide: decide({ leftAside: { counts: [{ severity: 'low', n: 2 }], first: 'Rename it' }, costUsd: 3.4, workMs: 23 * 60_000, waitedMs: 70_000 }),
    });
    expect(v.changes).toEqual({ figure: '7 files', parts: [{ name: 'core', files: '5 files', additions: 160, deletions: 40 }], error: null });
    expect(v.leftAside).toEqual({ figure: '2 low', first: 'Rename it' });
    expect(v.costs).toEqual([
      { label: 'Cost', value: '$3.40' },
      { label: 'Work', value: '23 min' },
      { label: 'Waiting for you', value: '1 min' },
    ]);
  });

  it('counts the files a shortened list leaves out', () => {
    expect(view({ changes: { ...changes, files: 12, more: 7 } }).changes?.more).toBe('and 7 more files');
    expect(view({ changes: { ...changes, files: 6, more: 1 } }).changes?.more).toBe('and 1 more file');
    expect(view({ changes }).changes?.more).toBeUndefined();
  });

  it('leaves out what is not published, and never a 0 in its place', () => {
    const v = view({ decide: decide({ costUsd: 0 }) });
    expect(v.costs).toEqual([{ label: 'Cost', value: '$0.00' }]);
    expect(v.changes).toBeNull();
    expect(v.leftAside).toBeNull();
    expect(view({ changes: { files: 0, more: 0, groups: [] } }).changes).toBeNull();
    expect(view({ decide: decide({ leftAside: { counts: [] } }) }).leftAside).toBeNull();
  });

  it('says changes that could not be read', () => {
    const v = view({ changes: { files: 0, more: 0, groups: [], error: 'gone' } });
    expect(v.changes).toMatchObject({ error: 'The changes could not be read.', figure: null, parts: [] });
  });

  it('words a duration', () => {
    expect(workText(10_000)).toBe('under 1 min');
    expect(workText(60_000)).toBe('1 min');
    expect(workText(3_900_000)).toBe('1 h 05 min');
  });
});

describe('red checks (FR-12, FR-13)', () => {
  const red = (over: Partial<CohorteRedChecks> = {}): CohorteRedChecks => ({ pr: 352, failed: [], other: [], repair: 'start', ...over });

  it('counts the failed jobs, or says the checks did not pass', () => {
    expect(redView(red()).title).toBe('#352: the checks did not pass');
    expect(redView(red({ failed: [{ name: 'a', errors: [] }] })).title).toBe('#352: 1 job failed');
    expect(redView(red({ failed: [{ name: 'a', errors: [] }, { name: 'b', errors: [] }], passed: 14 }))).toMatchObject({
      title: '#352: 2 jobs failed',
      figure: '14 passed',
    });
    expect(redView(red()).figure).toBeNull();
  });

  it('gives each job its errors, else why, else that they could not be read', () => {
    const v = redView(
      red({
        failed: [
          { name: 'a', errors: ['x', 'y'], why: 'ignored', tookMs: 65_000 },
          { name: 'b', errors: [], why: 'the log expired' },
          { name: 'c', errors: [] },
        ],
        other: [{ name: 'd', conclusion: 'cancelled' }],
      }),
    );
    expect(v.jobs.map((j) => [j.took, j.errors, j.why])).toEqual([
      ['1m 05s', 'x\ny', null],
      [null, null, 'the log expired'],
      [null, null, 'Cohorte could not read its errors.'],
    ]);
    expect(v.other).toEqual([{ name: 'd', conclusion: 'cancelled' }]);
  });

  it.each<[CohorteRepair, string]>([
    ['start', 'Cohorte can repair it.'],
    ['ask', 'Continue lets Cohorte repair it.'],
    ['off', 'Cohorte cannot repair it: automatic repair is turned off in its settings.'],
    ['other', 'Nothing to repair: no job failed.'],
    ['gone', 'Cohorte cannot repair it: the ticket’s worktree is gone.'],
    ['unpushed', 'Cohorte cannot repair it: the worktree holds commits that are not pushed.'],
    ['late', 'GitHub still shows the commit before the last push. The new checks will appear by themselves.'],
    ['elsewhere', 'The checks are of a commit this worktree does not have.'],
    ['unknown', 'Cohorte cannot repair it from here.'],
  ])('says how %s can be repaired', (repair, sentence) => {
    expect(redView(red({ repair })).sentence).toBe(sentence);
  });

  it('adds the note unless it says the same', () => {
    expect(redView(red({ note: 'Cohorte can repair it' })).note).toBeNull();
    expect(redView(red({ note: 'Two rounds left.' })).note).toBe('Two rounds left.');
  });
});
