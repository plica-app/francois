// The new ticket form, in the ticket's place: the project, the need in the user's words, one send
// (FR-5, FR-6). Opening it focuses the project list, or the field when the project is known.

import { useEffect, useRef, type KeyboardEvent } from 'react';
import { canSend, wordsProblem } from '../../lib/cohorte-answers';
import { pickProject, sendNeed, writeNeed } from '../../lib/cohorte-talks';
import { backToTickets, useCohorteStore } from '../../lib/cohorteStore';
import { useStore } from '../../lib/store';
import { Button } from '../../ui/Button';
import { Radio } from '../../ui/Radio';
import { isSendChord } from './cohorte-answer';
import { failureText, projectBlock, TALK_WORDS } from './cohorte-talk';
import { useGrowingField } from './useGrowingField';
import './cohorte-detail.css';
import './cohorte-answer.css';
import './cohorte-talk.css';

export default function CohorteNewTicket() {
  const snapshot = useCohorteStore((s) => s.snapshot);
  const draft = useCohorteStore((s) => s.newTicket);
  const atList = useCohorteStore((s) => s.atList);
  const activeProjectId = useStore((s) => s.activeProjectId);
  const projects = useStore((s) => s.projects);
  const root = useRef<HTMLElement>(null);
  const field = useGrowingField(draft.need, 'new');

  const name = (id: string) => projects.find((p) => p.id === id)?.name ?? id;
  const inView = (snapshot?.projects ?? []).filter((p) => activeProjectId === null || p.projectId === activeProjectId);
  const selected = inView.find((p) => p.projectId === (activeProjectId ?? draft.projectId));
  const blocked = selected ? projectBlock(selected) : null;
  const project = selected && !blocked ? selected.projectId : null;
  const editing = draft.status === 'editing';
  const problem = wordsProblem(draft.need);

  useEffect(() => {
    if (atList) return;
    const own = field.current;
    const first = root.current?.querySelector<HTMLElement>('input:not(:disabled)');
    (own && !own.disabled ? own : first)?.focus();
  }, [atList, field]);

  const send = () => {
    if (project) void sendNeed(project);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    const { key, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat } = e;
    const { isComposing } = e.nativeEvent;
    if (!isSendChord({ key, keyCode, metaKey, ctrlKey, altKey, shiftKey, repeat, isComposing })) return;
    e.preventDefault();
    send();
  };

  return (
    <section ref={root} className="cohorte-detail" aria-label="New ticket">
      <div className="cohorte-detail__back">
        <Button variant="ghost" size="sm" onClick={backToTickets}>
          Back to tickets
        </Button>
      </div>
      <div className="cohorte-detail__main cohorte-new">
        <h2 className="cohorte-detail__title">New ticket</h2>
        {activeProjectId !== null ? (
          <div className="cohorte-new__project">
            <span className="cohorte-new__label">Project</span>
            <span className="cohorte-new__name">{name(activeProjectId)}</span>
          </div>
        ) : (
          <fieldset className="cohorte-new__projects" disabled={!editing}>
            <legend className="cohorte-new__label">Project</legend>
            {inView.map((p) => {
              const reason = projectBlock(p);
              const on = p.projectId === draft.projectId;
              return (
                <label key={p.projectId} className={reason ? 'cohorte-new__option cohorte-new__option--blocked' : 'cohorte-new__option'}>
                  <input
                    type="radio"
                    name="cohorte-new-project"
                    className="cohorte-hidden-input"
                    checked={on && !reason}
                    disabled={reason !== null}
                    onChange={() => pickProject(p.projectId)}
                  />
                  <Radio on={on && !reason} />
                  <span className="cohorte-new__name">{name(p.projectId)}</span>
                  {reason !== null && <span className="cohorte-new__reason">{reason}</span>}
                </label>
              );
            })}
          </fieldset>
        )}
        {activeProjectId !== null && blocked !== null ? (
          <p className="cohorte-answer__note">{blocked}</p>
        ) : (
          <>
            <label className="cohorte-new__field">
              <span className="cohorte-new__label">{TALK_WORDS.need}</span>
              <textarea
                ref={field}
                className="cohorte-answer__field"
                disabled={!project}
                readOnly={!editing}
                value={draft.need}
                onChange={(e) => writeNeed(e.target.value)}
                onKeyDown={onKeyDown}
              />
            </label>
            {!!problem && <p className="cohorte-answer__note">{problem}</p>}
            <div className="cohorte-new__send">
              <Button
                size="sm"
                variant="attention"
                shortcut="⌘⏎"
                busy={draft.status === 'busy'}
                disabled={draft.status !== 'busy' && (!project || !editing || !canSend(draft.need))}
                onClick={send}
              >
                Send to the product owner
              </Button>
            </div>
            {!project && <p className="cohorte-answer__note">{TALK_WORDS.chooseFirst}</p>}
            <p className="cohorte-answer__note">{TALK_WORDS.quiet}</p>
          </>
        )}
        {draft.status === 'waiting' && (
          <p className="cohorte-answer__note" role="status">
            {TALK_WORDS.sent}
          </p>
        )}
        {!!draft.failure && (
          <p className="cohorte-answer__failure" role="alert">
            {failureText(draft.failure)}
          </p>
        )}
      </div>
    </section>
  );
}
