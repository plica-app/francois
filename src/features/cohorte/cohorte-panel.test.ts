// Which panel the Cohorte view shows, whether it takes a narrow screen and whether the list holds
// the focus.
import { describe, expect, it } from 'vitest';
import type { CohorteEpicRow, CohorteTalk, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import type { CohorteList } from './cohorte-list';
import { cohortePanel, type CohortePanelInput } from './cohorte-panel';

const talk: CohorteTalk & { lane: 'needsYou' } = {
  runId: 'r1',
  projectId: 'p1',
  title: 'r1',
  need: 'r1',
  state: 'asks',
  lane: 'needsYou',
  questions: [],
  tickets: [],
};
const ticket: CohorteTicketRow = { id: 't1', projectId: 'p1', title: 't1', lane: 'needsYou', state: 'validate' };
const epic: CohorteEpicRow = { id: 'e1', projectId: 'p1', title: 'e1', lane: 'backlog', state: 'backlog' };
const groups: CohorteList['groups'] = [{ lane: 'needsYou', epics: [epic], rows: [talk, ticket] }];

const at = (over: Partial<CohortePanelInput> = {}) =>
  cohortePanel({ groups, chosen: null, talk: null, epic: null, composing: false, atList: false, epicAtList: false, ...over });

const T = { chosen: { projectId: 'p1', id: 't1' } };
const K = { talk: { projectId: 'p1', runId: 'r1' } };
const E = { epic: { projectId: 'p1', id: 'e1' } };

describe('cohortePanel', () => {
  it.each<[string, Partial<CohortePanelInput>, string]>([
    ['nothing', {}, 'none'],
    ['a ticket', T, 'ticket'],
    ['a conversation', K, 'talk'],
    ['an epic', E, 'epic'],
    ['the form over a ticket', { ...T, composing: true }, 'form'],
    ['the form over an epic', { ...E, composing: true }, 'form'],
    ['a ticket that left the list', { chosen: { projectId: 'p1', id: 'gone' } }, 'none'],
    ['a conversation without a row', { talk: { projectId: 'p1', runId: 'gone' } }, 'none'],
  ])('shows %s', (_name, over, panel) => {
    expect(at(over).panel).toBe(panel);
  });

  it('gives the talk row of the talk panel', () => {
    expect(at(K).talk).toBe(talk);
    expect(at(T).talk).toBeNull();
  });

  it.each<[string, Partial<CohortePanelInput>, boolean, boolean]>([
    ['a chosen ticket', T, true, false],
    ['a ticket left for the list', { ...T, atList: true }, false, true],
    ['a conversation left for the list', { ...K, atList: true }, false, true],
    ['nothing chosen', {}, false, false],
    ['nothing, after closing the form', { atList: true }, false, true],
    ['a chosen epic', E, true, false],
    ['an epic, whatever the ticket list says', { ...E, atList: true }, true, false],
    ['an epic left for the list', { ...E, epicAtList: true }, false, true],
    ['the form', { composing: true }, true, false],
    ['the form over an epic that was on the list', { ...E, composing: true, epicAtList: true }, true, false],
    ['the form over a ticket', { ...T, composing: true }, true, false],
    ['the form, never giving the list the focus', { composing: true, atList: true }, false, false],
  ])('%s: narrow %s, list focus %s', (_name, over, paged, listFocus) => {
    expect(at(over)).toMatchObject({ paged, listFocus });
  });
});
