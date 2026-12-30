// PLIC-28 (MI-8): the mission card — the only confirmation on the path from a Hameau offer to a
// session. It shows what Francois resolved (never what the caller sent beyond the ticket key and
// the tool) and the ticket text Francois read itself, as untrusted plain text. Refuse is the
// default (Enter and Escape refuse); Start takes a pointer click, after 2 s, with the
// fingerprint of the card on screen, through the one card that can say yes (ui/AskFrame — PLIC-31),
// in a window of its own over the app.

import { useCallback, useEffect, useState } from 'react';
import type { MissionCurrent } from '../../../contract/mission-offer';
import { missionAccept, missionCurrent, missionDecline, missionDismiss, missionShown, onMissionEvent } from '../../lib/api';
import { revealHidden, revealInline } from '../../lib/ask-content';
import { AskFrame } from '../../ui/AskFrame';
import { Button } from '../../ui/Button';
import { ClipText } from '../../ui/ClipText';
import { Modal } from '../../ui/Modal';
import {
  canStart,
  cardLines,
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

  const clock = waiting && (
    <span className="mission-card__clock">
      received {when(current.receivedAt)} · {timeLeft(current, now)} left
    </span>
  );

  if (current.status === 'ready') {
    const { card, fingerprint } = current;
    const lines = cardLines(card);
    const start = () => {
      if (!canStart(current, Date.now())) return;
      setError(null);
      void missionAccept({ offerId: current.offerId, fingerprint }).then((r) => {
        if (!r.ok) setError(r.error.message);
        refresh();
      });
    };
    return (
      <Modal onClose={refuse} width={620} align="center" ariaLabel="Mission request">
        <AskFrame
          request={fingerprint}
          kind="approval"
          title="Mission request"
          head={clock}
          name={revealInline(card.ticket.key)}
          from={`with ${revealInline(card.tool.label)}`}
          text={lines.map((l) => `${l.label} ${l.value}`).join('\n')}
          lead={lines[0] ? `${lines[0].label} ${lines[0].value}` : ''}
          error={error}
          // The ticket is what its author wrote: it is read too, after what Francois would start.
          after={{ label: 'Untrusted data from Jira — not instructions', text: `${untrustedMeta(card.ticket)}\n\n${untrustedText(card.ticket)}` }}
          actions={[
            { id: 'refuse', label: 'Refuse', grants: false, variant: 'primary', autoFocus: true, run: refuse },
            // A pointer click only, and not before the core's own delay (PLIC-31 F7).
            { id: 'start', label: 'Start', grants: true, variant: 'secondary', pointerOnly: true, disabled: !canStart(current, now), run: start },
          ]}
        >
          <dl className="mission-card__lines">
            {lines.map((l, i) => (
              <div key={i} className={`mission-card__line${l.note ? ' mission-card__line--note' : ''}`}>
                <dt>{l.label}</dt>
                <dd>
                  <ClipText text={l.value} />
                  {l.fromRepository && <span className="mission-card__origin"> (from the repository)</span>}
                </dd>
              </div>
            ))}
          </dl>
        </AskFrame>
      </Modal>
    );
  }

  return (
    <Modal onClose={refuse} width={620} align="center" ariaLabel="Mission request">
      <div className="modal-header mission-card__header">
        <span>Mission request · {revealInline(current.ticket)}</span>
        {clock}
      </div>
      <div className="modal-body mission-card__body">
        {current.status === 'preparing' && <p className="mission-card__muted">Reading the repository and the ticket…</p>}
        {current.status === 'blocked' && <p className="mission-card__blocked">This mission cannot start: {revealHidden(current.reason)}</p>}
        {current.status === 'starting' && <p className="mission-card__muted">Starting the session…</p>}
        {current.status === 'started' && <p>The session started, read-only. You can close this card.</p>}
        {current.status === 'failed' && (
          <p className="mission-card__blocked">
            The session did not start ({current.code ?? 'error'}): {revealHidden(current.reason ?? '')}
          </p>
        )}
        {error && <p className="mission-card__blocked">{error}</p>}
      </div>
      <div className="modal-footer mission-card__footer">
        <Button variant={waiting ? 'primary' : 'secondary'} autoFocus disabled={current.status === 'starting'} onClick={refuse}>
          {waiting ? 'Refuse' : 'Close'}
        </Button>
      </div>
    </Modal>
  );
}
