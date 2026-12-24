// session-questions — a question in the SESSION transcript, Graphite & Signal. Pending, it is a
// one-line reminder that leads to the approval zone, where it is answered (./QuestionZone — PLIC-31).
// Answered, it collapses to one record per question (Figma 03).

import type { QuestionConversationBlock } from '../../../contract/session-questions';
import { revealHidden, revealInline } from '../../lib/ask-content';
import { useAskZone } from '../../lib/askZoneStore';
import { useParkedBlock } from '../../lib/hooks/useParkedBlock';
import { questionAnswerKey } from '../../lib/question-answers';
import { useStore } from '../../lib/store';
import { AskReminder } from '../../ui/AskReminder';
import { StateIcon } from '../../ui/StateIcon';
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
    <div className={'qdone' + (cancelled ? ' qdone--cancelled' : '')}>
      {block.questions.map((q, i) => {
        // FR-19: the record is rebuilt from the persisted answer string, so it
        // survives hydration with no card-local state.
        const summary = cancelled ? null : answerSummary(q, block.answers?.[questionAnswerKey(q)]);
        return (
          <div key={q.id ?? i} className="qdone__item">
            <div className="qdone__head">
              <StateIcon kind={cancelled ? 'idle' : 'done'} size={14} className="qdone__glyph" />
              <span className="qdone__q">
                <InlineMarkdown text={revealHidden(q.question)} />
              </span>
              {i === 0 && <span className="qdone__meta">{cancelled ? 'cancelled' : 'answered'}</span>}
            </div>
            {summary !== null && summary.text !== '' && (
              <div className="qdone__answer">
                <span className="qdone__value">{revealHidden(summary.text)}</span>
                {summary.recommended && <span className="qdone__note">· recommended</span>}
              </div>
            )}
          </div>
        );
      })}
    </div>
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
