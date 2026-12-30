// extension-install FR-16..FR-18 — the consent gate: `src/ui/Modal`, the
// `RemoveAccountConfirm` register (small, centred, two buttons), deliberately
// NOT the session permission card (design brief §"Consent dialog"). Renders
// every distinct argv the manifest declares, verbatim, one per line, mono,
// wrapped — never truncated nor cut at the side, since a hidden flag is the exact thing this
// dialog exists to prevent. `Cancel` takes the default focus: the whole point
// is that inattention leaves the extension off.

import { useState } from 'react';
import type { AppError } from '../../../contract/common';
import type { ExtensionInfo } from '../../../contract/extensions';
import { extensionsConsent, extensionsList } from '../../lib/api';
import { revealHidden, revealInline } from '../../lib/ask-content';
import { useMounted } from '../../lib/hooks/useMounted';
import { AskFrame } from '../../ui/AskFrame';
import { ClipText } from '../../ui/ClipText';
import { Modal } from '../../ui/Modal';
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

  const commands = current.source.declaredCommands.map(formatArgv);

  const confirm = () => {
    if (busy) return;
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

  const dir = revealHidden(current.source.dir);
  return (
    <Modal ariaLabel="Extension consent" width={440} align="center" closeOnEscape closeOnBackdropClick onClose={onClose}>
      <AskFrame
        // PLIC-31: a manifest that changed under the dialog is another request — read it again.
        request={`${current.id}\n${current.source.manifestSha256}`}
        kind="approval"
        title="An extension wants to run these commands"
        name={revealInline(current.id)}
        from="extension"
        text={`${commands.join('\n')}\n${dir}`}
        lead={commands[0] ?? dir}
        warning={stale ? STALE_DIALOG_NOTICE : null}
        error={error && sanitizeForDisplay(error.message)}
        actions={[
          // FR-16's inverted default: Cancel is the safe path and takes the focus.
          { id: 'cancel', label: 'Cancel', grants: false, variant: 'secondary', autoFocus: true, disabled: busy, run: onClose },
          { id: 'enable', label: 'Enable', grants: true, variant: 'primary', disabled: busy, run: confirm },
        ]}
      >
        {commands.map((argv, i) => (
          <div key={i}>
            <ClipText text={argv} />
          </div>
        ))}
        <div className="ext-consent__path">
          <ClipText text={dir} />
        </div>
      </AskFrame>
    </Modal>
  );
}
