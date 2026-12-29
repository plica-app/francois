// The Jira sync header, its tooltips, the failure lines and the palette's state (FR-7 to FR-9, FR-12).
import { describe, expect, it } from 'vitest';
import type { CohorteProjectState, CohorteSnapshot, CohorteSync } from '../../contract/cohorte-tickets';
import { ageLabel, isNarrowView, syncFailures, syncFocus, syncHeader, syncPalette } from './cohorte-sync';

const NOW = 1_800_000_000_000;
const MIN = 60_000;
const HOUR = 60 * MIN;

const project = (projectId: string, sync?: CohorteSync): CohorteProjectState => ({
  projectId,
  read: 'ready',
  revision: 1,
  source: 1,
  ...(sync ? { tracker: 'jira', sync } : {}),
});
const snap = (...projects: CohorteProjectState[]): CohorteSnapshot => ({ planned: true, projects, tickets: [], talks: [], epics: [] });
const idle = (over: Partial<CohorteSync> = {}): CohorteSync => ({ state: 'idle', ...over });
const NAMES: Record<string, string> = { a: 'Orbit', b: 'ledger', c: 'Acme' };
const name = (id: string) => NAMES[id] ?? id;
const header = (s: CohorteSnapshot | null, active: string | null = null) => syncHeader(s, active, name, NOW);

describe('ageLabel', () => {
  it.each([
    [0, 'just now'],
    [59_000, 'just now'],
    [MIN, '1 min ago'],
    [12 * MIN, '12 min ago'],
    [59 * MIN, '59 min ago'],
    [3 * HOUR, '3 h ago'],
    [23 * HOUR, '23 h ago'],
    [49 * HOUR, '2 d ago'],
  ])('reads %i ms as %s', (age, said) => {
    expect(ageLabel(NOW - age, NOW)).toBe(said);
  });

  it('reads a time in the future as just now', () => {
    expect(ageLabel(NOW + 5 * MIN, NOW)).toBe('just now');
  });
});

describe('the header', () => {
  it('draws nothing without a snapshot, a plan or a project with a tracker', () => {
    expect(header(null)).toBeNull();
    expect(header({ ...snap(project('a', idle())), planned: false })).toBeNull();
    expect(header(snap(project('a'), project('b')))).toBeNull();
    expect(header(snap(project('a', idle()), project('b')), 'b')).toBeNull();
  });

  it('is reading while one is running or waiting, with no button', () => {
    for (const state of ['running', 'waiting'] as const) {
      const got = header(snap(project('a', idle({ error: 'no' })), project('b', { state })));
      expect(got).toMatchObject({ state: 'reading', text: 'Reading Jira…', button: null });
    }
  });

  it('says the sync failed over any time', () => {
    const got = header(snap(project('a', idle({ at: NOW - MIN, error: 'boom' })), project('b', idle({ at: NOW - MIN }))));
    expect(got).toMatchObject({ state: 'failed', text: 'Sync failed' });
    expect(got?.button?.request).toEqual({});
  });

  it('shows the oldest time when all have one', () => {
    const s = snap(project('a', idle({ at: NOW - 2 * MIN })), project('b', idle({ at: NOW - 12 * MIN })));
    expect(header(s)).toMatchObject({ state: 'synced', text: 'Synced 12 min ago' });
    expect(header(s, 'a')).toMatchObject({ state: 'synced', text: 'Synced 2 min ago' });
  });

  it('counts those that have one', () => {
    const s = snap(project('a', idle({ at: NOW })), project('b', idle({ at: NOW })), project('c', idle()), project('d'));
    expect(header(s)).toMatchObject({ state: 'partial', text: '2 of 3 synced' });
  });

  it('says never when none has one, and ignores projects without a tracker', () => {
    expect(header(snap(project('a', idle()), project('b')))).toMatchObject({ state: 'never', text: 'Not synced yet' });
  });

  it('asks for the project in view, or for all', () => {
    const s = snap(project('a', idle()), project('b', idle()));
    expect(header(s, 'b')?.button?.request).toEqual({ projectId: 'b' });
    expect(header(s)?.button?.request).toEqual({});
  });
});

describe('the tooltips', () => {
  it('lists one line per project by name, then what is counted', () => {
    const s = snap(
      project('a', idle({ at: NOW - 12 * MIN })),
      project('b', idle({ error: 'No access' })),
      project('c', idle()),
      project('d', { state: 'running' }),
      project('e', { state: 'waiting' }),
    );
    expect(header(s)?.textTooltip).toBe(
      'Acme · not synced yet\nd · reading\ne · waiting\nledger · failed: No access\nOrbit · 12 min ago\nCounts the syncs started from Francois.',
    );
  });

  it('counts the Claude sessions a click starts', () => {
    expect(header(snap(project('a', idle())))?.button?.tooltip).toBe('Reads Jira again. Starts one Claude session.');
    const three = snap(project('a', idle()), project('b', idle()), project('c', idle()));
    expect(header(three)?.button?.tooltip).toBe('Reads Jira again. Starts 3 Claude sessions, one after the other.');
  });
});

describe('a narrow view', () => {
  it('starts under 760px, and not before the view has a width', () => {
    expect(isNarrowView(759)).toBe(true);
    expect(isNarrowView(760)).toBe(false);
    expect(isNarrowView(0)).toBe(false);
  });

  it('keeps the age in the button tooltip instead of the header', () => {
    const got = syncHeader(snap(project('a', idle({ at: NOW - MIN }))), null, name, NOW, true);
    expect(got).toMatchObject({ hidden: true });
    expect(got?.button?.tooltip).toBe('Synced 1 min ago\nReads Jira again. Starts one Claude session.');
    expect(syncHeader(snap(project('a', idle())), null, name, NOW, true)?.button?.tooltip).toContain('Not synced yet\n');
  });

  it('keeps Sync failed and Reading Jira on screen', () => {
    const failed = syncHeader(snap(project('a', idle({ error: 'x' }))), null, name, NOW, true);
    expect(failed).toMatchObject({ hidden: false, button: { tooltip: 'Reads Jira again. Starts one Claude session.' } });
    expect(syncHeader(snap(project('a', { state: 'running' })), null, name, NOW, true)?.hidden).toBe(false);
  });

  it('hides nothing in a wide view', () => {
    expect(header(snap(project('a', idle())))?.hidden).toBe(false);
  });
});

describe('the failure lines', () => {
  const s = snap(project('a', idle({ error: 'one\ntwo' })), project('b', idle({ error: 'no' })), project('c', idle()), project('d'));

  it('has one per failed project in view, by name', () => {
    expect(syncFailures(s, null, name)).toEqual([
      { projectId: 'b', name: 'ledger', tracker: 'Jira', reason: 'no' },
      { projectId: 'a', name: 'Orbit', tracker: 'Jira', reason: 'one\ntwo' },
    ]);
    expect(syncFailures(s, 'a', name).map((f) => f.projectId)).toEqual(['a']);
    expect(syncFailures(s, 'c', name)).toEqual([]);
    expect(syncFailures(null, null, name)).toEqual([]);
  });

  it('leaves once the project is asked again', () => {
    expect(syncFailures(snap(project('a', { state: 'waiting' })), null, name)).toEqual([]);
  });
});

describe('the palette', () => {
  it('is enabled exactly when the header draws Sync', () => {
    expect(syncPalette(null, null)).toEqual({ enabled: false, hint: '' });
    expect(syncPalette(snap(project('a')), null).enabled).toBe(false);
    expect(syncPalette(snap(project('a', idle()), project('b', { state: 'running' })), null).enabled).toBe(false);
    expect(syncPalette(snap(project('a', idle()), project('b', { state: 'running' })), 'a')).toEqual({
      enabled: true,
      hint: 'starts 1 Claude session',
    });
  });

  it('counts the sessions', () => {
    const three = snap(project('a', idle()), project('b', idle()), project('c', idle()));
    expect(syncPalette(three, null).hint).toBe('starts 3 Claude sessions');
  });
});

describe('the focus', () => {
  it('goes to the text when Sync had it, and back if the text still has it', () => {
    const relay = syncFocus();
    relay.leaving(true);
    expect(relay.next(true, false)).toBe('text');
    expect(relay.next(true, true)).toBeNull();
    expect(relay.next(false, true)).toBe('button');
    expect(relay.next(false, true)).toBeNull();
  });

  it('gives nothing back when the focus moved on', () => {
    const relay = syncFocus();
    relay.leaving(true);
    relay.next(true, false);
    expect(relay.next(false, false)).toBeNull();
  });

  it('takes nothing when Sync did not have it', () => {
    const relay = syncFocus();
    relay.leaving(false);
    expect(relay.next(true, false)).toBeNull();
    expect(relay.next(false, false)).toBeNull();
  });
});
