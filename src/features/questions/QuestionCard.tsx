// session-questions — a question in the SESSION transcript, Graphite & Signal. Pending, it is a
// one-line reminder that leads to the approval zone, where it is answered (./QuestionZone — PLIC-31).
// Answered, it is one settled `Answered` step per question (FRAN-51, ui/StepRow).

import type { QuestionConversationBlock } from '../../../contract/session-questions';
import { revealHidden, revealInline } from '../../lib/ask-content';
import { useAskZone } from '../../lib/askZoneStore';
import { useParkedBlock } from '../../lib/hooks/useParkedBlock';
import { questionAnswerKey } from '../../lib/question-answers';
import { useStore } from '../../lib/store';
import { AskReminder } from '../../ui/AskReminder';
import { StepRow, StepThread } from '../../ui/StepRow';
import { InlineMarkdown } from '../conversation/MarkdownView';
import { answerSummary } from './question-card';
import './questions.css';

export default function QuestionCard({
  b: block,
  sessionId,
}: {
  b: QuestionConversationBlock;
  sessionId: string;
}) {
  if (block.state !== 'pending') return <ResolvedQuestion block={block} />;
  return <PendingQuestion block={block} sessionId={sessionId} />;
}

// ---------- answered / cancelled (Figma 03) ----------

function ResolvedQuestion({ block }: { block: QuestionConversationBlock }) {
  const cancelled = block.state === 'cancelled';
  return (
    <StepThread>
      {block.questions.map((q, i) => {
        // FR-19: the record is rebuilt from the persisted answer string, so it
        // survives hydration with no card-local state.
        const summary = cancelled ? null : answerSummary(q, block.answers?.[questionAnswerKey(q)]);
        const answer = revealHidden(summary?.text ?? '');
        const question = revealHidden(q.question);
        return (
          <StepRow
            key={q.id ?? i}
            tone={cancelled ? 'cancelled' : 'settled'}
            verb={cancelled ? 'Cancelled' : 'Answered'}
            title={(answer !== '' ? `${answer}${summary?.recommended ? ' (recommended)' : ''} — ` : '') + question}
          >
            {answer !== '' && `${answer} — `}
            <InlineMarkdown text={question} />
          </StepRow>
        );
      })}
    </StepThread>
  );
}

// ---------- pending: a reminder ----------

function PendingQuestion({ block, sessionId }: { block: QuestionConversationBlock; sessionId: string }) {
  const { blockId, questions } = block;
  const text = revealInline(questions[0]?.question ?? '') || 'Asked you a question.';
  const parkQuestion = useStore((s) => s.parkQuestion);
  const waiting = useParkedBlock(sessionId, blockId, () => parkQuestion(sessionId, { blockId, text, questions }));
  return <AskReminder kind="question" label="Asks you" text={text} onReview={waiting ? () => useAskZone.getState().openAsk(sessionId, blockId) : undefined} />;
}
