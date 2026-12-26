// What a ticket's draft is, apart from the store: which words can be sent, which ask is on screen,
// and what a later read does to a sent answer (FR-4, FR-8).
import { describe, expect, it } from 'vitest';
import { COHORTE_WORDS_MAX, type CohorteTicketAsk } from '../../contract/cohorte-tickets';
import { askId, canSend, settledDraft, STILL_WAITS, wordsProblem, type CohorteDraft } from './cohorte-answers';

const ask = (over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({
  kind: 'checkpoint',
  checkpoint: 1,
  since: 100,
  questions: [],
  answers: ['reply', 'approve'],
  ...over,
});

describe('wordsProblem', () => {
  it('has nothing to say about ordinary words, line breaks and tabs included', () => {
    expect(wordsProblem('  go on\n\twith "100%" & é 🎉 ')).toBeNull();
    expect(wordsProblem('x'.repeat(COHORTE_WORDS_MAX))).toBeNull();
  });

  it('counts what is over the limit in UTF-16 code units', () => {
    expect(wordsProblem('x'.repeat(COHORTE_WORDS_MAX + 3))).toBe('Too long by 3 characters.');
    expect(wordsProblem('x'.repeat(COHORTE_WORDS_MAX + 1))).toBe('Too long by 1 character.');
    expect(wordsProblem('🎉'.repeat(COHORTE_WORDS_MAX / 2 + 1))).toBe('Too long by 2 characters.');
  });

  it.each(['\u0000', '\u0007', '\r', '\u001b', '\u007f', '\u0085'])('refuses the control character %j', (c) => {
    expect(wordsProblem(`a${c}b`)).toBe('The text holds a hidden control character. Remove it to send.');
  });
});

describe('canSend', () => {
  it('needs words that are not blank and have no problem', () => {
    expect(canSend('go')).toBe(true);
    expect(canSend('')).toBe(false);
    expect(canSend(' \n\t ')).toBe(false);
    expect(canSend('a\u0000')).toBe(false);
  });
});

describe('askId', () => {
  it('is the same for the same kind, checkpoint, since and lead question', () => {
    expect(askId(ask())).toBe(askId(ask({ reason: 'other words', answers: [] })));
  });

  it.each([
    ['kind', ask({ kind: 'lead', checkpoint: undefined })],
    ['checkpoint', ask({ checkpoint: 2 })],
    ['since', ask({ since: 101 })],
    ['no since', ask({ since: undefined })],
    ['what the lead asks', ask({ lead: { message: 'other' } })],
  ])('differs with another %s', (_, other) => {
    expect(askId(other)).not.toBe(askId(ask()));
  });
});

describe('settledDraft', () => {
  const sent: CohorteDraft = { words: 'go', status: 'sent', sent: { ask: askId(ask()), at: 1_000 } };

  it('keeps a draft that was not sent, whatever the ticket shows', () => {
    const editing: CohorteDraft = { words: 'go', status: 'editing' };
    expect(settledDraft(editing, undefined, 99_000)).toBe(editing);
    const busy: CohorteDraft = { words: 'go', status: 'busy' };
    expect(settledDraft(busy, undefined, 99_000)).toBe(busy);
  });

  it('drops a sent draft once the ask is gone or another', () => {
    expect(settledDraft(sent, undefined, 1_000)).toBeNull();
    expect(settledDraft(sent, ask({ since: 200 }), 1_000)).toBeNull();
  });

  it('waits under ten seconds, then gives the words back', () => {
    expect(settledDraft(sent, ask(), 10_999)).toBe(sent);
    expect(settledDraft(sent, ask(), 11_000)).toEqual({ words: 'go', status: 'editing', failure: STILL_WAITS, failedOn: askId(ask()) });
  });
});
