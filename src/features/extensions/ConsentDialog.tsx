// extension-install FR-16..FR-18 — the consent gate: `src/ui/Modal`, the
// `RemoveAccountConfirm` register (small, centred, two buttons), deliberately
// NOT the session permission card (design brief §"Consent dialog"). Renders
// every distinct argv the manifest declares, verbatim, one per line, mono,
// wrapped — never truncated nor cut at the side, since a hidden flag is the exact thing this
// dialog exists to prevent. `Cancel` takes the default focus: the whole point
// is that inattention leaves the extension off.

import { useRef, useState } from 'react';
import type { AppError } from '../../../contract/common';
import type { ExtensionInfo } from '../../../contract/extensions';
import { extensionsConsent, extensionsList } from '../../lib/api';
import { revealHidden } from '../../lib/ask-content';
import { useAskGuard, useUnseen } from '../../lib/hooks/useAskGuard';
import { useMounted } from '../../lib/hooks/useMounted';
import { Button } from '../../ui/Button';
import { Modal, ModalBody, ModalFooter, ModalHeader } from '../../ui/Modal';
import { ReadBlock } from '../../ui/ReadBlock';
import { STALE_DIALOG_NOTICE, consentRequest, formatArgv, sanitizeForDisplay } from './extensions';
import './extensions.css';

export interface ConsentDialogProps {
  extension: ExtensionInfo;
  /** FR-16: which root the refreshed list should be evaluated against. */
  root: string | null;
  onClose: () => void;
  onApplied: (list: ExtensionInfo[]) => void;
}

export default function ConsentDialog({ extension, root, onClose, onApplied }: ConsentDialogProps): JSX.Element {
  // FR-18: a manifest edited WHILE this dialog is open resolves EXT_CONSENT_STALE
  // rather than closing — the dialog reloads its list in place and shows the
  // new commands, `current` tracks whichever version is on screen.
  const [current, setCurrent] = useState(extension);
  const [staleUnderDialog, setStaleUnderDialog] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const alive = useMounted();

  // PLIC-31: a manifest that changed under the dialog is another request — read it again.
  const commands = current.source.declaredCommands.map(formatArgv).join('\n');
  const actionsRef = useRef<HTMLDivElement>(null);
  const { armed, accepts } = useAskGuard(`${current.id}\n${current.source.manifestSha256}`, actionsRef);
  const { unseen, report } = useUnseen();

  const confirm = () => {
    if (unseen || !accepts()) return;
    setBusy(true);
    setError(null);
    // FR-18: the hash comes off `current` — the version on screen — so the
    // bytes the user read are the bytes the core checks.
    void extensionsConsent(consentRequest(current, root))
      .then((res) => {
        if (!alive.current) return;
        setBusy(false);
        if (res.ok) {
          onApplied(res.data);
          onClose();
          return;
        }
        if (res.error.code === 'EXT_CONSENT_STALE') {
          setStaleUnderDialog(true);
          void extensionsList({ root })
            .then((listRes) => {
              if (!alive.current || !listRes.ok) return;
              onApplied(listRes.data);
              const fresh = listRes.data.find((e) => e.id === current.id);
              if (fresh) setCurrent(fresh);
            })
            .catch(() => {});
          return;
        }
        setError(res.error);
      })
      .catch(() => {
        if (!alive.current) return;
        setBusy(false);
        setError({ code: 'INTERNAL', message: 'Could not reach the core' });
      });
  };

  const stale = staleUnderDialog || current.consent.state === 'stale';

  return (
    <Modal ariaLabel="Extension consent" width={440} align="center" closeOnEscape closeOnBackdropClick onClose={onClose}>
      <ModalHeader>{`${current.id} wants to run these commands`}</ModalHeader>
      <ModalBody>
        {stale && <div className="ext-consent__stale">{STALE_DIALOG_NOTICE}</div>}
        <ReadBlock text={commands} className="ext-consent__commands scz" noteClassName="ext-consent__stale" onSeen={(seen) => report('commands', seen)}>
          {current.source.declaredCommands.map((argv, i) => (
            <div className="ext-consent__command" key={i}>
              {formatArgv(argv)}
            </div>
          ))}
        </ReadBlock>
        <div className="ext-consent__path">{revealHidden(current.source.dir)}</div>
        {error && (
          <div className="ext-consent__error">{sanitizeForDisplay(error.message)}</div>
        )}
      </ModalBody>
      <ModalFooter>
        {/* FR-16's inverted default: Cancel is the safe path and takes the focus. */}
        <Button autoFocus onClick={onClose} disabled={busy}>
          Cancel
        </Button>
        <div ref={actionsRef}>
          <Button variant="primary" onClick={confirm} disabled={busy || !armed || unseen}>
            Enable
          </Button>
        </div>
      </ModalFooter>
    </Modal>
  );
}
