// What the ticket panel shows under the line in hand (spec §8, FR-8, FR-10).
import { describe, expect, it } from 'vitest';
import type { CohorteLineId, CohorteSnapshot, CohorteTicketDetail, CohorteTicketRow } from '../../../contract/cohorte-tickets';
import { actionsBlock, actionsLine, confirmationFocus, failureView, WORDS } from './cohorte-actions';

const detail = (over: Partial<CohorteTicketDetail> = {}): CohorteTicketDetail => ({
  id: 't',
  projectId: 'p',
  title: 'T',
  state: 'autopilot',
  criteria: [],
  dependsOn: [],
  flow: [],
  actions: [],
  decisions: [],
  ...over,
});
const row = (id: string, over: Partial<CohorteTicketRow> = {}): CohorteTicketRow => ({ id, projectId: 'p', title: id, lane: 'running', state: 'x', ...over });
const snapshot = (...tickets: CohorteTicketRow[]): CohorteSnapshot => ({ planned: true, projects: [], tickets, talks: [], epics: [] });
const running = snapshot(row('t'));

describe('the block of §8', () => {
  it('offers Take', () => {
    const d = detail({ state: 'backlog', actions: ['take'] });
    expect(actionsBlock(d, snapshot(row('t', { lane: 'backlog' })), false)).toEqual({ kind: 'take', unfinished: [] });
  });

  it('names unfinished dependencies by key, else title; not the done, unknown or unlisted ones', () => {
    const d = detail({ actions: ['take'], dependsOn: ['a', 'b', 'c', 'd', 'e', 'f'] });
    const s = snapshot(
      row('a', { key: 'FRAN-133', lane: 'needsYou' }),
      row('b', { title: 'Second one', lane: 'backlog' }),
      row('c', { lane: 'done' }),
      row('d', { lane: 'unknown' }),
      row('f', { projectId: 'other' }),
    );
    expect(actionsBlock(d, s, false)).toEqual({ kind: 'take', unfinished: ['FRAN-133', 'Second one'] });
  });

  it('offers pause and stop on a running ticket', () => {
    expect(actionsBlock(detail({ actions: ['pause', 'stop'] }), running, false)).toEqual({ kind: 'running', pause: true, stop: true });
  });

  it('asks to confirm a stop, only while stop is offered', () => {
    expect(actionsBlock(detail({ actions: ['pause', 'stop'] }), running, true)).toEqual({ kind: 'confirm' });
    expect(actionsBlock(detail({ actions: [], pending: 'stop' }), running, true)).toEqual({ kind: 'stopping' });
  });

  it('shows a pending pause, with what it still allows', () => {
    expect(actionsBlock(detail({ actions: ['resume', 'stop'], pending: 'pause' }), running, false)).toEqual({ kind: 'pausing', resume: true, stop: true });
  });

  it('shows a pending stop with no button', () => {
    expect(actionsBlock(detail({ pending: 'stop' }), running, false)).toEqual({ kind: 'stopping' });
  });

  it.each<[CohorteLineId]>([['plan'], ['ship'], ['merge']])('says why a ticket running in %s cannot be held', (current) => {
    expect(actionsBlock(detail({ current }), running, false)).toEqual({ kind: 'reason', text: WORDS.onlyDuring });
  });

  it.each<[CohorteLineId]>([['build'], ['review'], ['verify']])('says Cohorte offers nothing in %s', (current) => {
    expect(actionsBlock(detail({ current }), running, false)).toEqual({ kind: 'reason', text: WORDS.notOffered });
  });

  it('says why a ticket in discussion cannot be taken, under Ticket', () => {
    const d = detail({ state: 'discussion', current: 'plan' });
    expect(actionsBlock(d, snapshot(row('t', { lane: 'backlog' })), false)).toEqual({ kind: 'reason', text: WORDS.discussion });
    expect(actionsLine(d, null)).toBe('ticket');
  });

  it.each<[string, CohorteLineId | undefined]>([['building', undefined], ['framing', 'plan']])(
    'says why a %s ticket Cohorte never took has no action, under Ticket',
    (state, current) => {
      const d = detail({ state, current });
      const s = snapshot(row('t', { lane: 'backlog', state }));
      expect(actionsBlock(d, s, false)).toEqual({ kind: 'reason', text: 'In progress in the tracker. Cohorte can take it once it is back in the backlog.' });
      expect(actionsLine(d, s)).toBe('ticket');
    },
  );

  it('does not say it of a ticket Cohorte has since taken, whatever the list still says', () => {
    const d = detail({ state: 'autopilot', current: 'build' });
    const s = snapshot(row('t', { lane: 'backlog', state: 'building' }));
    expect(actionsBlock(d, s, false)).toBeNull();
    expect(actionsLine(d, s)).toBe('build');
  });

  it('keeps a ticket being framed in your own session as running', () => {
    const d = detail({ state: 'framing', current: 'plan' });
    const s = snapshot(row('t', { state: 'framing' }));
    expect(actionsBlock(d, s, false)).toEqual({ kind: 'reason', text: WORDS.onlyDuring });
    expect(actionsLine(d, s)).toBe('plan');
  });

  it('puts the block under the line in hand otherwise', () => {
    expect(actionsLine(detail({ current: 'review' }), running)).toBe('review');
  });

  it.each(['needsYou', 'readyToMerge', 'done', 'unknown'] as const)('adds nothing to a ticket in %s', (lane) => {
    expect(actionsBlock(detail({ current: 'review' }), snapshot(row('t', { lane })), false)).toBeNull();
  });

  it('adds nothing to a ticket that waits for the user, whatever the list still says', () => {
    const d = detail({ current: 'review', ask: { kind: 'failed', questions: [], answers: [] } });
    expect(actionsBlock(d, running, false)).toBeNull();
  });
});

describe('the focus around the stop confirmation', () => {
  it('goes to Cancel when it opens', () => {
    expect(confirmationFocus(true, false)).toBe('cancel');
  });

  it('goes back to Stop now on Cancel or Escape', () => {
    expect(confirmationFocus(false, false)).toBe('stopNow');
  });

  it('goes to the block once the stop is sent, Stop now being disabled', () => {
    expect(confirmationFocus(false, true)).toBe('block');
  });
});

describe('a failure', () => {
  const failure = (code: string, message: string, action: 'take' | 'pause' | 'resume' | 'stop' = 'pause') => ({ action, code, message });

  it('keeps Cohorte’s words after "Cohorte refused:"', () => {
    expect(failureView(failure('COHORTE_REFUSED', 'a\nb'), detail())).toEqual({ kind: 'alert', title: 'Cohorte refused:', text: 'a\nb' });
  });

  it.each(['COHORTE_ACTION_FAILED', 'COHORTE_READ_FAILED', 'INVALID_INPUT', 'INTERNAL'])('shows the message of %s as is', (code) => {
    expect(failureView(failure(code, 'Said.'), detail())).toEqual({ kind: 'alert', title: null, text: 'Said.' });
  });

  describe('Keep going that came too late (FR-10)', () => {
    const late = [failure('COHORTE_REFUSED', 'needs a note', 'resume'), failure('COHORTE_ACTION_FAILED', WORDS.movedOn, 'resume')];
    const checkpoint2 = detail({ ask: { kind: 'checkpoint', checkpoint: 2, questions: [], answers: [] } });

    it.each(late)('says it has paused at checkpoint 2 ($code)', (f) => {
      expect(failureView(f, checkpoint2)).toEqual({ kind: 'paused' });
    });

    it.each(late)('says nothing when the pause is gone otherwise ($code)', (f) => {
      expect(failureView(f, detail({ actions: ['pause', 'stop'] }))).toBeNull();
    });

    it.each(late)('shows the failure while the pause is pending ($code)', (f) => {
      expect(failureView(f, detail({ pending: 'pause', actions: ['resume', 'stop'] }))?.kind).toBe('alert');
    });

    it('shows any other failure of resume as usual', () => {
      const f = failure('COHORTE_ACTION_FAILED', 'Cohorte did not start. Nothing was done.', 'resume');
      expect(failureView(f, checkpoint2)?.kind).toBe('alert');
    });
  });
});
