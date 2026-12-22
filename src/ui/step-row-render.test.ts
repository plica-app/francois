// FRAN-51 — the asks and their outcomes render as steps of the calm transcript.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PermissionConversationBlock } from '../../contract/permission-guardrails';
import type { QuestionConversationBlock } from '../../contract/session-questions';
import PermissionCard from '../features/permissions/PermissionCard';
import QuestionCard from '../features/questions/QuestionCard';

const permission = (over: Partial<PermissionConversationBlock> = {}) => {
  const block: PermissionConversationBlock = {
    kind: 'permission',
    blockId: 'p',
    isStreaming: true,
    state: 'pending',
    ask: {
      toolName: 'Bash',
      summary: 'git push origin x',
      inputJson: '{"command":"git push origin x"}',
      cwd: '/repo',
      pattern: 'Bash(git push:*)',
      patternLabel: 'git push',
    },
    ...over,
  };
  return renderToStaticMarkup(createElement(PermissionCard, { b: block, sessionId: 's' }));
};

const question = (over: Partial<QuestionConversationBlock> = {}) => {
  const block: QuestionConversationBlock = {
    kind: 'question',
    blockId: 'q',
    isStreaming: true,
    state: 'pending',
    questions: [
      {
        question: 'Which base branch?',
        header: 'Base',
        multiSelect: false,
        options: [
          { label: 'main (Recommended)', description: '' },
          { label: 'next', description: '' },
        ],
      },
    ],
    ...over,
  };
  return renderToStaticMarkup(createElement(QuestionCard, { b: block, sessionId: 's' }));
};

const count = (html: string, cls: string) => html.split(cls).length - 1;

describe('a pending ask is a step with one attention block', () => {
  it('draws an approval, with one filled button and the scope as radios', () => {
    const html = permission();
    expect(html).toContain('step-row--attention');
    expect(html).toContain('Wants to run');
    expect(html).toMatch(/role="group"[^>]*aria-label="Permission"|aria-label="Permission"[^>]*role="group"/);
    expect(html).toContain('Allow this command?');
    expect(count(html, 'btn--attention')).toBe(1);
    expect(count(html, 'role="radio"')).toBe(2);
  });

  it('draws a question', () => {
    const html = question();
    expect(html).toContain('Asks');
    expect(html).toContain('1 of 1');
    expect(html).toContain('attention-block');
    expect(html).toContain('Accept recommended');
    expect(count(html, 'btn--attention')).toBe(1);
  });
});

describe('an outcome is one settled step', () => {
  it('for an approval', () => {
    for (const [state, label] of [['allowed', 'Allowed once'], ['denied', 'Denied'], ['cancelled', 'Cancelled']] as const) {
      const html = permission({ state, isStreaming: false });
      expect(html).toContain(`step-row--${state}`);
      expect(html).toContain(label);
      expect(html).not.toContain('attention-block');
    }
  });

  it('with the rule it wrote, and the way back', () => {
    const html = permission({ state: 'allowed', isStreaming: false, rule: { id: 'r', enabled: true, label: 'git push', effect: 'allow', tier: 'local', pattern: 'Bash(git push:*)' } });
    expect(html).toContain('Always allowed');
    expect(html).toContain('Bash(git push:*) added to this project');
    expect(html).toContain('Undo');
    expect(html).toContain('Edit rules');
  });

  it('for a question', () => {
    const html = question({ state: 'answered', isStreaming: false, answers: { 'Which base branch?': 'main (Recommended)' } });
    expect(html).toContain('Answered');
    expect(html).toContain('main — ');
    expect(html).not.toContain('attention-block');
  });
});
