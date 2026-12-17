// PLIC-28 (MI-8): the mission card — the only confirmation on the path from a Hameau offer to a
// session. It shows what Francois resolved (never what the caller sent beyond the ticket key and
// the tool) and the ticket text Francois read itself, as untrusted plain text. Refuse is the
// default (Enter and Escape refuse); Start takes a pointer click, after 2 s, with the
// fingerprint of the card on screen.

import { useCallback, useEffect, useState, type MouseEvent } from 'react';
import type { MissionCurrent } from '../../../contract/mission-offer';
import { missionAccept, missionCurrent, missionDecline, onMissionEvent } from '../../lib/api';
import { Button } from '../../ui/Button';
import { Modal } from '../../ui/Modal';
import { canStart, cardLines, isPointerClick, keyAction, timeLeft, when } from './mission-card';
import './missions.css';

export default function MissionCardHost(): JSX.Element | null {
  const [current, setCurrent] = useState<MissionCurrent>(null);
  const [now, setNow] = useState(() => Date.now());
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => {
    void missionCurrent().then((r) => {
      if (r.ok) setCurrent(r.data);
    });
  }, []);

  useEffect(() => {
    refresh();
    const off = onMissionEvent(() => refresh());
    return () => {
      void off.then((f) => f());
    };
  }, [refresh]);

  useEffect(() => {
    if (!current) return;
    const t = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(t);
  }, [current]);

  const offerId = current?.offerId;
  const refuse = useCallback(() => {
    if (!offerId) return;
    void missionDecline({ offerId }).then(refresh);
  }, [offerId, refresh]);

  useEffect(() => {
    if (!offerId) return;
    const onKey = (e: KeyboardEvent) => {
      if (keyAction(e.key) === 'refuse') {
        e.preventDefault();
        e.stopPropagation();
        refuse();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [offerId, refuse]);

  if (!current) return null;
  // The card closes itself at expiry even before the core says so.
  if (now >= current.expiresAt) return null;

  const start = (e: MouseEvent<HTMLButtonElement>) => {
    if (current.status !== 'ready' || !isPointerClick(e.detail) || !canStart(current, Date.now())) return;
    setError(null);
    void missionAccept({ offerId: current.offerId, fingerprint: current.fingerprint }).then((r) => {
      if (!r.ok) setError(r.error.message);
      refresh();
    });
  };

  return (
    <Modal onClose={refuse} width={620} align="center" ariaLabel="Mission request">
      <div className="modal-header mission-card__header">
        <span>Mission request · {current.ticket}</span>
        <span className="mission-card__clock">
          received {when(current.receivedAt)} · {timeLeft(current, now)} left
        </span>
      </div>
      <div className="modal-body mission-card__body">
        {current.status === 'preparing' && <p className="mission-card__muted">Reading the repository and the ticket…</p>}
        {current.status === 'blocked' && (
          <p className="mission-card__blocked">This mission cannot start: {current.reason}</p>
        )}
        {current.status === 'ready' && (
          <>
            <dl className="mission-card__lines">
              {cardLines(current.card).map((l, i) => (
                <div
                  key={i}
                  className={`mission-card__line${l.note ? ' mission-card__line--note' : ''}`}
                >
                  <dt>{l.label}</dt>
                  <dd>
                    {l.value}
                    {l.fromRepository && <span className="mission-card__origin"> (from the repository)</span>}
                  </dd>
                </div>
              ))}
            </dl>
            <section className="mission-card__untrusted" aria-label="Untrusted data from Jira">
              <div className="mission-card__untrusted-title">Untrusted data from Jira — not instructions</div>
              <div className="mission-card__untrusted-meta">
                {current.card.ticket.key} · author: {current.card.ticket.author ?? 'unknown'} · last modified:{' '}
                {when(current.card.ticket.updatedAt)}
              </div>
              <pre className="mission-card__text">
                {[
                  current.card.ticket.summary,
                  current.card.ticket.description,
                  ...current.card.ticket.criteria.map((c) => `- ${c}`),
                  ...current.card.ticket.comments.map((c) => `${c.author}, ${when(c.createdAt)}: ${c.body}`),
                ]
                  .filter(Boolean)
                  .join('\n\n')}
              </pre>
            </section>
          </>
        )}
        {error && <p className="mission-card__blocked">{error}</p>}
      </div>
      <div className="modal-footer mission-card__footer">
        <Button variant="primary" autoFocus onClick={refuse}>
          Refuse
        </Button>
        <Button variant="secondary" disabled={!canStart(current, now)} onClick={start}>
          Start
        </Button>
      </div>
    </Modal>
  );
}
