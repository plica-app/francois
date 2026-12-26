// What the ask block offers for an answer (spec §8 table), the chord (FR-9) and the lead's ask.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CohorteAnswer, CohorteTicketAsk } from '../../../contract/cohorte-tickets';
import { askId } from '../../lib/cohorte-answers';
import { answerView, chordAnswer, chordToSend, isSendChord, relayLine } from './cohorte-answer';
import CohorteLeadAsk from './CohorteLeadAsk';
import { noReasonText } from './cohorte-flow';

const ask = (answers: CohorteAnswer[], over: Partial<CohorteTicketAsk> = {}): CohorteTicketAsk => ({
  kind: 'checkpoint',
  checkpoint: 1,
  questions: [],
  answers,
  ...over,
});
const lead = ask(['reply'], { kind: 'lead', checkpoint: undefined });
const typed = { words: 'go', status: 'editing' as const };

const buttons = (a: CohorteTicketAsk, draft = typed) =>
  answerView(a, draft, false).buttons.map((b) => [b.label, b.variant, b.shortcut]);

describe('chordAnswer', () => {
  it.each<[CohorteAnswer[], CohorteAnswer | null]>([
    [[], null],
    [['reply'], 'reply'],
    [['reply', 'approve'], 'approve'],
    [['correct'], null],
    [['correct', 'continue'], 'continue'],
  ])('%j → %s', (answers, expected) => {
    expect(chordAnswer(answers)).toBe(expected);
  });
});

describe('refused words facing another ask', () => {
  const next = ask(['reply', 'approve'], { since: 900 });
  const held = { ...typed, failure: { code: 'COHORTE_ACTION_FAILED', message: 'moved' }, failedOn: askId(ask(['reply', 'approve'])) };

  it('sends nothing from the chord and shows no hint, with the buttons still clickable', () => {
    expect(chordToSend(next, held)).toBeNull();
    expect(buttons(next, held)).toEqual([
      ['Reply to the lead', 'secondary', undefined],
      ['Approve', 'attention', undefined],
    ]);
    expect(answerView(next, held, false).buttons.every((b) => !b.disabled)).toBe(true);
  });

  it('gives both back once the text is edited', () => {
    expect(chordToSend(next, typed)).toBe('approve');
    expect(buttons(next, typed)[1]).toEqual(['Approve', 'attention', '⌘⏎']);
  });
});

describe('isSendChord', () => {
  const key = (over: object) => ({ key: 'Enter', metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, isComposing: false, keyCode: 13, repeat: false, ...over });
  it('takes ⌘⏎ and Ctrl+⏎', () => {
    expect(isSendChord(key({ metaKey: true }))).toBe(true);
    expect(isSendChord(key({ ctrlKey: true }))).toBe(true);
  });
  it.each([
    ['⏎ alone', {}],
    ['a composing key', { metaKey: true, isComposing: true }],
    ['the IME key code', { metaKey: true, keyCode: 229 }],
    ['a held key', { metaKey: true, repeat: true }],
    ['shift', { metaKey: true, shiftKey: true }],
    ['another key', { metaKey: true, key: 'a' }],
  ])('leaves %s', (_, over) => {
    expect(isSendChord(key(over))).toBe(false);
  });
});

describe('answerView', () => {
  it('offers Reply to the lead and Approve at checkpoint 1', () => {
    const view = answerView(ask(['reply', 'approve']), undefined, false);
    expect(view.field?.placeholder).toBe('Your words — required to approve, or to reply to the lead');
    expect(buttons(ask(['reply', 'approve']))).toEqual([
      ['Reply to the lead', 'secondary', undefined],
      ['Approve', 'attention', '⌘⏎'],
    ]);
  });

  it('offers Correct and Continue at checkpoint 2', () => {
    const a = ask(['correct', 'continue'], { checkpoint: 2 });
    expect(answerView(a, undefined, false).field?.placeholder).toBe('Your words — required to continue or to correct');
    expect(buttons(a)).toEqual([
      ['Correct', 'secondary', undefined],
      ['Continue', 'attention', '⌘⏎'],
    ]);
  });

  it('offers Correct alone, in the attention kind, with no hint', () => {
    const a = ask(['correct'], { checkpoint: 2 });
    expect(answerView(a, undefined, false).field?.placeholder).toBe('Your words — required to correct');
    expect(buttons(a)).toEqual([['Correct', 'attention', undefined]]);
  });

  it('offers Reply when the lead waits', () => {
    expect(answerView(lead, undefined, false).field?.placeholder).toBe('Your reply to the lead');
    expect(buttons(lead)).toEqual([['Reply', 'attention', '⌘⏎']]);
  });

  it('says a terminal is needed, with no field and no button', () => {
    const view = answerView(ask([], { terminalOnly: true }), undefined, false);
    expect(view).toMatchObject({ terminalOnly: true, field: null, buttons: [] });
  });

  it('disables every button on a blank field, without a message', () => {
    for (const draft of [undefined, { words: '  \n', status: 'editing' as const }]) {
      const view = answerView(lead, draft, false);
      expect(view.buttons.every((b) => b.disabled)).toBe(true);
      expect(view.problem).toBeNull();
    }
  });

  it('says why words cannot be sent', () => {
    const view = answerView(lead, { words: 'x'.repeat(6002), status: 'editing' }, false);
    expect(view.problem).toBe('Too long by 2 characters.');
    expect(view.buttons[0].disabled).toBe(true);
  });

  it('is read-only and busy on the clicked button while sending', () => {
    const view = answerView(ask(['reply', 'approve']), { words: 'go', status: 'busy', answer: 'approve' }, false);
    expect(view.field?.readOnly).toBe(true);
    expect(view.buttons.map((b) => [b.disabled, b.busy])).toEqual([
      [true, false],
      [false, true],
    ]);
    expect(view.sent).toBe(false);
  });

  it('keeps the words read-only once sent, and disables the buttons', () => {
    const view = answerView(lead, { words: 'go', status: 'sent', sent: { ask: 'x', at: 0 } }, false);
    expect(view).toMatchObject({ sent: true, field: { readOnly: true } });
    expect(view.buttons[0].disabled).toBe(true);
  });

  it('disables the buttons while an action runs', () => {
    expect(answerView(lead, typed, true).buttons[0].disabled).toBe(true);
  });

  it('prefixes a refusal, and shows a failure as it is', () => {
    const view = (code: string) => answerView(lead, { ...typed, failure: { code, message: 'no' } }, false).failure;
    expect(view('COHORTE_REFUSED')).toBe('Cohorte refused: no');
    expect(view('COHORTE_ACTION_FAILED')).toBe('no');
  });

  it('keeps the text and the reason when the ticket has nothing to answer any more', () => {
    const failed = { ...typed, failure: { code: 'COHORTE_ACTION_FAILED', message: 'moved' } };
    expect(answerView(undefined, failed, false)).toMatchObject({ buttons: [], failure: 'moved', field: { readOnly: false } });
    expect(answerView(undefined, typed, false)).toMatchObject({ field: null, buttons: [], failure: null });
    expect(answerView(ask([], { terminalOnly: true }), failed, false)).toMatchObject({ field: null, failure: 'moved' });
  });
});

describe('relayLine', () => {
  it('names the ticket, at checkpoint 1 only', () => {
    expect(relayLine('remind-patients', ['reply', 'approve'])).toBe(
      'Relayed as your words: cohorte checkpoint remind-patients approve --detach --note "…"',
    );
    expect(relayLine('remind-patients', ['reply'])).toBeNull();
  });
});

describe('the lead message sentence', () => {
  const sentence = "The lead's message is not available here";
  it('stays only when Cohorte publishes neither form', () => {
    expect(noReasonText(lead)).toContain(sentence);
    expect(noReasonText({ ...lead, lead: { message: 'hi' } })).not.toContain(sentence);
  });
});

describe('what the lead asks', () => {
  const render = (value: CohorteTicketAsk['lead']) => renderToStaticMarkup(createElement(CohorteLeadAsk, { lead: value! }));

  it('lists every question in full, with nothing that looks like a control', () => {
    const html = render({
      questions: [
        { question: 'Which zone?', header: 'Time zone', multiSelect: true, options: [{ label: 'Clinic', description: 'from settings' }, { label: 'Patient' }] },
        { question: 'Second?', multiSelect: false, options: [] },
      ],
    });
    for (const text of ['The lead asks · 2', 'Time zone', 'Which zone?', 'Several answers are possible', 'Clinic', 'from settings', 'Patient', 'Second?']) {
      expect(html).toContain(text);
    }
    expect(html.split('Several answers').length - 1).toBe(1);
    expect(html).not.toMatch(/<(button|input|a|select|textarea)\b|role="(button|radio|checkbox|option)"/);
    expect(html).not.toContain('Shortened');
  });

  it('shows the message as plain text, and says when it was cut', () => {
    const html = render({ message: '<b>one</b>\ntwo', cut: true });
    expect(html).toContain('The lead&#x27;s last message');
    expect(html).toContain('&lt;b&gt;one&lt;/b&gt;\ntwo');
    expect(html).toContain('Shortened. The rest is in Cohorte.');
  });
});
