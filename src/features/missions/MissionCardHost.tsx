// PLIC-28 (MI-8): the mission card — the only confirmation on the path from a Hameau offer to a
// session. It shows what Francois resolved (never what the caller sent beyond the ticket key and
// the tool) and the ticket text Francois read itself, as untrusted plain text. Refuse is the
// default (Enter and Escape refuse); Start takes a pointer click, after 2 s, with the
// fingerprint of the card on screen.

import { useCallback, useEffect, useState, type MouseEvent } from 'react';
import type { MissionCurrent } from '../../../contract/mission-offer';
import { missionAccept, missionCurrent, missionDecline, missionDismiss, missionShown, onMissionEvent } from '../../lib/api';
import { Button } from '../../ui/Button';
import { Modal } from '../../ui/Modal';
import { ReadBlock } from '../../ui/ReadBlock';
import {
  canStart,
  cardLines,
  isPointerClick,
  isWaiting,
  keyAction,
  timeLeft,
  untrustedMeta,
  untrustedText,
  visibilityReport,
  when,
} from './mission-card';
import './missions.css';

export default function MissionCardHost(): JSX.Element | null {
  const [current, setCurrent] = useState<MissionCurrent>(null);
  const [now, setNow] = useState(() => Date.now());
  const [error, setError] = useState<string | null>(null);
  // PLIC-31 V6-3: Start needs the whole card to have been on screen, the ticket's end included.
  const [seen, setSeen] = useState(false);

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
  const waiting = current ? isWaiting(current) : false;
  // While the person is asked, closing the card is Refuse; afterwards it just closes it.
  const refuse = useCallback(() => {
    if (!offerId) return;
    void (waiting ? missionDecline({ offerId }) : missionDismiss({ offerId })).then(refresh);
  }, [offerId, waiting, refresh]);

  // PLIC-31 (F7): tell the core when the ready card is on screen and when it is hidden again
  // (window minimised, another desktop) — Start's delay counts from the core's own clock.
  const readyId = current?.status === 'ready' ? current.offerId : null;
  useEffect(() => {
    if (!readyId) return;
    const report = () => {
      const visible = visibilityReport('ready', document.visibilityState);
      if (visible !== null) void missionShown({ offerId: readyId, visible }).then(refresh);
    };
    report();
    document.addEventListener('visibilitychange', report);
    return () => document.removeEventListener('visibilitychange', report);
  }, [readyId, refresh]);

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
  // A waiting card closes itself at expiry even before the core says so.
  if (waiting && now >= current.expiresAt) return null;

  const start = (e: MouseEvent<HTMLButtonElement>) => {
    if (current.status !== 'ready' || !isPointerClick(e.detail) || !canStart(current, Date.now()) || !seen) return;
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
        {waiting && (
          <span className="mission-card__clock">
            received {when(current.receivedAt)} · {timeLeft(current, now)} left
          </span>
        )}
      </div>
      <ReadBlock
        text={current.status === 'ready' ? current.fingerprint : `${current.offerId} ${current.status}`}
        className="modal-body mission-card__body"
        noteClassName="mission-card__more"
        onSeen={(s) => setSeen(s === true)}
      >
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
                {untrustedMeta(current.card.ticket)}
              </div>
              <pre className="mission-card__text">{untrustedText(current.card.ticket)}</pre>
            </section>
          </>
        )}
        {current.status === 'starting' && <p className="mission-card__muted">Starting the session…</p>}
        {current.status === 'started' && <p>The session started, read-only. You can close this card.</p>}
        {current.status === 'failed' && (
          <p className="mission-card__blocked">
            The session did not start ({current.code ?? 'error'}): {current.reason}
          </p>
        )}
        {error && <p className="mission-card__blocked">{error}</p>}
      </ReadBlock>
      <div className="modal-footer mission-card__footer">
        {waiting ? (
          <>
            <Button variant="primary" autoFocus onClick={refuse}>
              Refuse
            </Button>
            <Button variant="secondary" disabled={!canStart(current, now) || !seen} onClick={start}>
              Start
            </Button>
          </>
        ) : (
          <Button variant="secondary" autoFocus disabled={current.status === 'starting'} onClick={refuse}>
            Close
          </Button>
        )}
      </div>
    </Modal>
  );
}
