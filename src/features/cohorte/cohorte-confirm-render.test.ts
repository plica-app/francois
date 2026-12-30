// The bar while a decision is in hand (FR-11 to FR-14), and FR-10 over the sources.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import type { DecisionHand } from '../../lib/cohorte-confirm';
import { ConfirmView, UnexpectedView, WordsView } from './CohorteConfirm';
import { decisionLabel, failureText } from './cohorte-decisions';

vi.mock('./CohorteTerminal', () => ({ default: () => null }));

const buttons = (markup: string) => [...markup.matchAll(/<button[^>]*>([^<]*)/g)].map((m) => m[1]);

const detail: CohorteTicketDetail = {
  id: 't',
  projectId: 'p',
  title: 't',
  state: 's',
  criteria: [],
  dependsOn: [],
  feedback: [],
  flow: [],
  actions: [],
  decisions: ['reframe', 'defer'],
};

describe('labels', () => {
  it('marks with an ellipsis the decisions where a step follows', () => {
    const all = ['validate', 'reject', 'ship', 'merge', 'defer', 'reframe', 'abandon', 'takeOver', 'answer'] as const;
    expect(all.map(decisionLabel)).toEqual([
      'Validate',
      'Reject…',
      'Ship…',
      'Merge…',
      'Defer…',
      'Reframe…',
      'Abandon…',
      'Take over…',
      'Open the terminal',
    ]);
  });

  it('names a refusal as Cohorte’s', () => {
    expect(failureText({ code: 'COHORTE_REFUSED', message: 'no' })).toBe('Cohorte refused: no');
    expect(failureText({ code: 'COHORTE_ACTION_FAILED', message: 'moved' })).toBe('moved');
  });
});

describe('to confirm', () => {
  const hand: DecisionHand = { phase: 'confirm', decision: 'ship', token: 'tk', asks: 'Ship <b>it</b>?', shownAt: 0 };
  const render = (h: DecisionHand) => renderToStaticMarkup(createElement(ConfirmView, { hand: h as Extract<DecisionHand, { phase: 'confirm' }> }));

  it('is an alertdialog labelled by the sentence and described by Cohorte’s words', () => {
    const out = render(hand);
    expect(out).toContain('role="alertdialog"');
    expect(out).toContain('Ship this ticket?');
    expect(out).toContain('Ship &lt;b&gt;it&lt;/b&gt;?');
    const labelled = /aria-labelledby="([^"]+)"/.exec(out)?.[1];
    const described = /aria-describedby="([^"]+)"/.exec(out)?.[1];
    expect(out).toContain(`id="${labelled}"`);
    expect(out).toContain(`id="${described}"`);
  });

  it('puts Cancel first, then a filled verb that does not look disabled', () => {
    const out = render(hand);
    expect(buttons(out)).toEqual(['Cancel', 'Ship']);
    expect(out).toContain('btn--attention');
    expect(out).not.toContain('disabled');
  });

  it('gives long or multi-line words their own lines', () => {
    expect(render(hand)).not.toContain('cohorte-confirm__asks--block');
    expect(render({ ...hand, asks: 'one\ntwo' } as DecisionHand)).toContain('cohorte-confirm__asks--block');
  });

  it('has the sentence and the verb of each confirmed decision', () => {
    for (const [decision, sentence, verb] of [
      ['merge', 'Merge this ticket?', 'Merge'],
      ['abandon', 'Abandon this ticket?', 'Abandon'],
      ['reject', 'Reject this ticket?', 'Reject'],
      ['takeOver', 'Take over this ticket?', 'Take over'],
    ] as const) {
      const out = render({ ...hand, decision } as DecisionHand);
      expect(out).toContain(sentence);
      expect(buttons(out)).toEqual(['Cancel', verb]);
    }
  });

  it.each([
    ['reject', 'CP0 — reject "Print the agenda"'],
    ['ship', 'CP3 — ship rate-limit (opens the PR)'],
    ['merge', 'Merge the PR of audit-log'],
    ['abandon', 'Abandon drop-importer'],
    ['takeOver', 'Take over retry-webhooks (no live holder)'],
    ['takeOver', 'Take over retry-mails from another process (pid 45636, still running — it will no longer be obeyed)'],
  ] as const)('%s shows the line without what there is to type', (decision, line) => {
    for (const h of [
      { phase: 'confirm', decision, token: 'tk', asks: `${line} — type yes to confirm: `, shownAt: 0 },
      { phase: 'sending', decision, asks: `${line} — type yes to confirm:`, run: 1 },
    ] as DecisionHand[]) {
      const shown = /class="cohorte-confirm__asks[^"]*"[^>]*>([^<]*)</.exec(render(h))?.[1];
      expect(shown).toBe(line.replace(/"/g, '&quot;'));
    }
  });

  it('disables Cancel while sending', () => {
    const out = render({ phase: 'sending', decision: 'ship', asks: 'q', run: 1 });
    expect(out).toMatch(/<button[^>]*disabled=""[^>]*>Cancel/);
    expect(out).toContain('aria-busy="true"');
  });
});

describe('the words', () => {
  const render = (decision: 'reframe' | 'defer', words: string) =>
    renderToStaticMarkup(createElement(WordsView, { detail, decision, words, busy: false, failure: undefined }));

  it('disables Reframe without words and not Defer', () => {
    expect(render('reframe', ' ')).toMatch(/<button[^>]*disabled=""[^>]*>Reframe/);
    expect(render('reframe', 'why')).not.toContain('disabled=""');
    expect(render('defer', '')).not.toContain('disabled=""');
    expect(buttons(render('defer', ''))).toEqual(['Cancel', 'Defer']);
  });
});

describe('something else asked', () => {
  const render = (confirmed: boolean) =>
    renderToStaticMarkup(createElement(UnexpectedView, { hand: { phase: 'unexpected', decision: 'ship', says: 'Pick 1\n2', confirmed } }));

  it('shows the words in the code face, what happened, and the terminal', () => {
    const out = render(false);
    expect(out).toContain('Cohorte asked something Francois does not answer');
    expect(out).toMatch(/cohorte-unexpected__says[^>]*>Pick 1\n2</);
    expect(out).toContain('Nothing was done');
    expect(buttons(out)).toEqual(['Dismiss', 'Open the terminal']);
  });

  it('says the confirmation was sent', () => {
    expect(render(true)).toContain('Your confirmation was sent. The ticket shows what Cohorte reports');
  });
});

// FR-10, over the sources.
const sources = import.meta.glob<string>(['/src/**/*.{ts,tsx}', '!/src/**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

const matching = (pattern: RegExp) =>
  Object.entries(sources)
    .filter(([, text]) => pattern.test(text))
    .map(([path]) => path)
    .sort();

/** Every `onClick={…}` expression of a source, braces included. */
function onClicks(text: string): string[] {
  return [...text.matchAll(/onClick=\{/g)].map((m) => {
    const from = m.index + m[0].length - 1;
    let depth = 0;
    let to = from;
    do {
      if (text[to] === '{') depth += 1;
      else if (text[to] === '}') depth -= 1;
      to += 1;
    } while (depth > 0 && to < text.length);
    return text.slice(from, to);
  });
}

describe('the confirmation and words views (sources)', () => {
  const source = () => sources['/src/features/cohorte/CohorteConfirm.tsx'];

  it('imports the stylesheets of the classes it borrows', () => {
    expect(source()).toContain("import './cohorte-detail.css';");
    expect(source()).toContain("import './cohorte-terminal.css';");
  });

  it('gives the words field the focus again after a refusal', () => {
    expect(source()).toContain('[field, failure]');
  });
});

describe('only a click on the ticket’s bar decides (FR-10)', () => {
  it('calls the two commands from the store alone', () => {
    expect(matching(/\bcohorte(Start|End)Decision\(/)).toEqual(['/src/lib/cohorteStore.ts']);
    expect(matching(/'cohorte_(start|end)_decision'/)).toEqual(['/src/demo/cohorte-demo.ts', '/src/lib/cohorte-api.ts']);
  });

  it('starts and confirms from the bar’s buttons alone', () => {
    const calling = (name: string) => matching(new RegExp(`\\b${name}\\(`)).filter((p) => p !== '/src/lib/cohorteStore.ts');
    expect(calling('startDecision')).toEqual([
      '/src/features/cohorte/CohorteConfirm.tsx',
      '/src/features/cohorte/CohorteDecisions.tsx',
      '/src/features/cohorte/useCohorteAnswer.tsx',
    ]);
    expect(calling('confirmDecision')).toEqual(['/src/features/cohorte/CohorteConfirm.tsx']);
    // Each from an `onClick`, never an effect or a key handler.
    for (const path of ['CohorteConfirm', 'CohorteDecisions', 'useCohorteAnswer']) {
      const text = sources[`/src/features/cohorte/${path}.tsx`];
      const calls = /\b(startDecision|confirmDecision)\(/g;
      const inClicks = onClicks(text).join('').match(calls);
      expect(inClicks, path).toEqual(text.match(calls));
    }
  });

  it('reads an onClick to its closing brace only', () => {
    const effect = 'useEffect(() => { void startDecision(detail, b.decision); }, []);';
    expect(onClicks(`<B onClick={() => { if (a) { go(); } }} />\n${effect}`)).toEqual(['{() => { if (a) { go(); } }}']);
  });

  it('never confirms from a repeated key', () => {
    expect(sources['/src/features/cohorte/CohorteConfirm.tsx']).toContain('e.repeat');
  });
});
