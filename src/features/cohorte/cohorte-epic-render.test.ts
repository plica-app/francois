// The epic page's tabs and the Backlog's lines, as markup: what is not published is absent, and no
// title or goal is ever HTML (SEC-1).
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CohorteEpicDetail, CohorteEpicRow, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import CohorteBacklog from './CohorteBacklog';
import { backlogTree, epicFoldKey, restFoldKey } from './cohorte-backlog';
import CohorteEpicGoal from './CohorteEpicGoal';
import CohorteEpicTickets from './CohorteEpicTickets';

const NOW = new Date(2026, 11, 31, 17).getTime();

const detail = (over: Partial<CohorteEpicDetail> = {}): CohorteEpicDetail => ({
  id: 'long-epic-id',
  projectId: 'p',
  title: 'Billing export',
  state: 'backlog',
  tickets: [],
  left: 0,
  notValidated: 0,
  parallel: 2,
  actions: [],
  progress: { done: 0, total: 5 },
  ...over,
});
const goal = (d: CohorteEpicDetail) => renderToStaticMarkup(createElement(CohorteEpicGoal, { detail: d, now: NOW }));

describe('the Goal tab', () => {
  it('says nothing is written, and keeps the record it has', () => {
    const out = goal(detail());
    expect(out).toContain('Nothing is written for this epic yet');
    expect(out).toContain('0 of 5 merged');
    for (const word of ['Tracker', 'Asked by', 'Priority', 'Written', '>Value<', '>Goal<']) expect(out).not.toContain(word);
  });

  it('draws the goal, the value and each published line of the record', () => {
    const out = goal(detail({ goal: 'One file.', value: 'Half a day saved.', key: 'AGD-70', requester: 'Claire', priority: 'medium', createdAt: new Date(2026, 11, 28, 9).getTime() }));
    for (const word of ['>Goal<', 'One file.', '>Value<', 'Half a day saved.', 'AGD-70', 'Claire', 'medium', 'Monday']) expect(out).toContain(word);
    expect(out).not.toContain('Nothing is written');
  });

  it('draws no HTML from a goal or a value', () => {
    const out = goal(detail({ goal: '<img src=x>', value: '<b>v</b>' }));
    expect(out).not.toContain('<img');
    expect(out).not.toContain('<b>');
    expect(out).toContain('&lt;b&gt;v&lt;');
  });
});

describe('the Tickets tab', () => {
  const tickets = (d: CohorteEpicDetail, rows: CohorteTicketRow[] = []) =>
    renderToStaticMarkup(createElement(CohorteEpicTickets, { detail: d, tickets: rows, grouped: true, now: NOW }));

  it('draws the order alone without a run', () => {
    const out = tickets(detail({ tickets: [{ id: 'a', key: 'AGD-1', title: '<i>a</i>', state: 'backlog', dependsOn: [], inRun: true }] }));
    expect(out).toContain('AGD-1');
    expect(out).toContain('title="a"');
    expect(out).not.toContain('<i>a');
    expect(out).not.toContain('<dl');
    expect(out).not.toContain('>Run<');
  });

  it('draws the figures and the facts of the run', () => {
    const run = { running: true, paused: false, total: 6, merged: 3, active: 1, waiting: 0, totals: { costUsd: 1 } };
    const out = tickets(detail({ run }));
    expect(out).toContain('Merged');
    expect(out).toContain('>Run<');
    expect(out).toContain('$1.00');
    expect(out).toContain('This epic has no ticket yet');
  });
});

describe('the Backlog lines', () => {
  const rows: CohorteTicketRow[] = [
    { id: 'under', projectId: 'p', title: '<b>Under</b>', lane: 'backlog', state: 'backlog', epic: 'e', key: 'AGD-46' },
    { id: 'alone', projectId: 'p', title: 'Alone', lane: 'backlog', state: 'discussion' },
  ];
  const epics: CohorteEpicRow[] = [
    { id: 'e', projectId: 'p', title: 'Agenda v2', key: 'AGD-40', lane: 'backlog', state: 'backlog', progress: { done: 3, total: 6 }, run: { running: true, total: 6, merged: 3, active: 1, waiting: 1 } },
  ];
  const tree = backlogTree(epics, rows, new Set(['p']), rows)!;
  const draw = (folded: Record<string, true> = {}) =>
    renderToStaticMarkup(createElement(CohorteBacklog, { tree, folded, scope: null, chosenEpic: null, chosenTicket: null, projectName: null }));

  it('draws an epic with its progress and two buttons, then its tickets and the rest', () => {
    const out = draw();
    expect(out).toContain('aria-expanded="true"');
    expect(out).toContain('AGD-40');
    expect(out).toContain('3/6');
    expect(out).toContain('Running · 1 waits for you');
    expect(out).toContain('AGD-46');
    expect(out).toContain('Without an epic');
    expect(out).toContain('discussion');
    expect(out).not.toContain('<b>Under');
    expect(out).not.toContain('<button></button>');
  });

  it('hides what is folded, and only that', () => {
    const out = draw({ [epicFoldKey({ projectId: 'p', id: 'e' })]: true });
    expect(out).toContain('aria-expanded="false"');
    expect(out).not.toContain('AGD-46');
    expect(out).toContain('Alone');
    const rest = draw({ [restFoldKey(null)]: true });
    expect(rest).toContain('AGD-46');
    expect(rest).not.toContain('Alone');
  });
});
