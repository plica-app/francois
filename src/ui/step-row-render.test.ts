// FRAN-51 — the outcomes of the asks render as steps of the calm transcript.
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

describe('a pending ask is a reminder that grants nothing (PLIC-31)', () => {
  it.each([['an approval', permission], ['a question', question]] as const)('%s', (_, draw) => {
    const html = draw();
    expect(html).toContain('ask-reminder');
    expect(html).not.toContain('btn--attention');
    expect(html).not.toContain('role="radio"');
  });
});

describe('an outcome is one settled step', () => {
  it('for an approval', () => {
    for (const [state, label] of [['allowed', 'Allowed once'], ['denied', 'Denied'], ['cancelled', 'Cancelled']] as const) {
      const html = permission({ state, isStreaming: false });
      expect(html).toContain(`step-row--${state}`);
      expect(html).toContain(label);
      expect(html).not.toContain('ask-reminder');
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
    expect(html).not.toContain('ask-reminder');
  });
});
