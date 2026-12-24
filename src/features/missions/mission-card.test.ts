import { describe, expect, it } from 'vitest';
import type { MissionCard, MissionCurrent } from '../../../contract/mission-offer';
import { canStart, cardLines, isPointerClick, isWaiting, keyAction, timeLeft, untrustedMeta, untrustedText, visibilityReport, when } from './mission-card';

const card: MissionCard = {
  requestedThrough: 'Hameau',
  ticket: {
    key: 'DEMO-137',
    url: 'https://acme.atlassian.net/browse/DEMO-137',
    site: 'acme.atlassian.net',
    summary: 'Fix the login',
    description: '<b>steps</b>',
    criteria: [],
    reporter: 'Ada',
    updatedAt: 5,
    comments: [],
  },
  project: { id: 'p1', name: 'client-x' },
  folder: 'E:\\dev\\client-x',
  head: { hash: 'a'.repeat(40), author: 'Bob', date: '2026-12-01', subject: 'init' },
  branch: 'mission/DEMO-137',
  worktree: 'E:\\wt\\mission-DEMO-137',
  tool: { provider: 'claude', label: 'Claude Code', notes: [], program: 'C:\\Users\\u\\.local\\bin\\claude.exe' },
  git: { program: 'C:\\Program Files\\Git\\cmd\\git.exe', version: '2.51.2' },
  account: { id: 'default', label: 'Default' },
  model: null,
  effort: null,
  responseMode: null,
  mode: 'plan',
  disabled: ['hooks off'],
  yourRules: 'your rules apply',
  jira: { comments: false, startWrite: false },
};

const ready: MissionCurrent = {
  offerId: 'o',
  ticket: 'DEMO-137',
  receivedAt: 0,
  expiresAt: 600_000,
  status: 'ready',
  startableAt: 2_000,
  fingerprint: 'fp',
  card,
};

describe('mission card', () => {
  it('names every hidden character of the plan and of the ticket (PLIC-31 V6-2)', () => {
    const odd = 'a\u200bb';
    const c: MissionCard = {
      ...card,
      head: { ...card.head, subject: odd },
      ticket: { ...card.ticket, reporter: odd, description: odd, criteria: [odd], comments: [{ author: odd, createdAt: 0, body: odd }] },
    };
    const shown = [...cardLines(c).map((l) => l.value), untrustedMeta(c.ticket), untrustedText(c.ticket)].join('\n');
    expect(shown).not.toContain('\u200b');
    expect(shown.match(/⟨U\+200B⟩/g)).toHaveLength(6);
  });

  it('enables Start only on a ready card shown long enough and not expired', () => {
    expect(canStart(null, 5_000)).toBe(false);
    expect(canStart(ready, 1_999)).toBe(false);
    expect(canStart(ready, 2_000)).toBe(true);
    expect(canStart(ready, 600_000)).toBe(false);
    expect(canStart({ offerId: 'o', ticket: 'T', receivedAt: 0, expiresAt: 9e9, status: 'preparing' }, 5_000)).toBe(false);
    expect(
      canStart({ offerId: 'o', ticket: 'T', receivedAt: 0, expiresAt: 9e9, status: 'blocked', reason: 'x' }, 5_000),
    ).toBe(false);
  });

  it('starts on a pointer click only; Enter and Escape refuse', () => {
    expect(isPointerClick(1)).toBe(true);
    expect(isPointerClick(0)).toBe(false);
    expect(keyAction('Enter')).toBe('refuse');
    expect(keyAction('Escape')).toBe('refuse');
    expect(keyAction(' ')).toBeNull();
    expect(keyAction('s')).toBeNull();
  });

  it('counts down to the expiry', () => {
    expect(timeLeft(ready as Exclude<MissionCurrent, null>, 0)).toBe('10:00');
    expect(timeLeft(ready as Exclude<MissionCurrent, null>, 599_001)).toBe('0:01');
    expect(timeLeft(ready as Exclude<MissionCurrent, null>, 700_000)).toBe('0:00');
    expect(when(null)).toBe('unknown');
  });

  it('shows every value the launch uses, with the read-only mode and repository text marked', () => {
    const lines = cardLines(card);
    const values = lines.map((l) => l.value);
    expect(values).toContain('DEMO-137');
    expect(values).toContain('a'.repeat(40));
    expect(values).toContain('mission/DEMO-137');
    expect(values).toContain('Claude Code');
    expect(values).toContain('Default');
    expect(values).toContain('plan (read-only)');
    expect(lines.find((l) => l.fromRepository)?.value).toContain('init');
    expect(values).toContain('Nothing is written to Jira.');
    // PLIC-31 (M3): the programs launched, by absolute path.
    expect(values).toContain(card.tool.program);
    expect(values).toContain(`${card.git.program} (2.51.2)`);
  });

  it('waits only while the person is asked; an outcome is not a question', () => {
    const base = { offerId: 'o', ticket: 'T', receivedAt: 0, expiresAt: 1 };
    expect(isWaiting(ready as Exclude<MissionCurrent, null>)).toBe(true);
    expect(isWaiting({ ...base, status: 'starting' })).toBe(false);
    expect(isWaiting({ ...base, status: 'failed', code: 'changed', reason: 'x' })).toBe(false);
    expect(canStart({ ...base, status: 'started', sessionId: 's' }, 0)).toBe(false);
  });

  it('shows effort and response mode, which the fingerprint covers', () => {
    const labels = cardLines({ ...card, effort: 'high', responseMode: 'terse' }).map((l) => `${l.label}=${l.value}`);
    expect(labels).toContain('Effort=high');
    expect(labels).toContain('Response mode=terse');
  });

  it('flags a Jira write and the tool notes', () => {
    const lines = cardLines({
      ...card,
      tool: { ...card.tool, notes: ['Network access is not blocked'] },
      jira: { comments: false, startWrite: true },
    });
    expect(lines.filter((l) => l.note).map((l) => l.label)).toEqual(['Note', 'Jira']);
  });
});

describe('the untrusted block (PLIC-31 F8)', () => {
  it("names Jira's reporter as such, never as the text's author", () => {
    const meta = untrustedMeta(card.ticket);
    expect(meta).toBe(`DEMO-137 · Jira reporter: Ada · last modified: ${when(5)}`);
    expect(meta).not.toMatch(/author/i);
    expect(untrustedMeta({ ...card.ticket, reporter: null, updatedAt: null })).toBe(
      'DEMO-137 · Jira reporter: unknown · last modified: unknown',
    );
  });
});

describe('visibility (PLIC-31 F7)', () => {
  it('never enables Start before the core has seen the card visible', () => {
    expect(canStart({ ...ready, startableAt: null }, 5_000)).toBe(false);
  });

  it('reports a ready card visible or hidden, and nothing else', () => {
    expect(visibilityReport(ready.status, 'visible')).toBe(true);
    expect(visibilityReport(ready.status, 'hidden')).toBe(false);
    expect(visibilityReport(undefined, 'visible')).toBeNull();
    expect(visibilityReport('preparing', 'visible')).toBeNull();
    expect(visibilityReport('started', 'visible')).toBeNull();
  });
});
