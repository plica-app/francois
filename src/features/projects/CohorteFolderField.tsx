// The project's optional *Cohorte folder*: typed or picked, committed on blur like every
// Identity field, cleared with its own button. A refused path stays in the input.

import { Button } from '../../ui/Button';
import { SettingsField } from '../../ui/Settings';
import { InlineError } from './InlineError';

export function CohorteFolderField({
  draft,
  placeholder,
  canClear,
  error,
  onChange,
  onCommit,
  onPick,
  onClear,
}: {
  draft: string;
  placeholder: string;
  canClear: boolean;
  error: string | null;
  onChange: (value: string) => void;
  onCommit: () => void;
  onPick: () => void;
  onClear: () => void;
}) {
  return (
    <>
      <div className="pj-folder-row">
        <SettingsField label="Cohorte folder" hint="Only needed when this project's tickets are not in its account's folder.">
          <input
            className="settings-input settings-input--mono"
            value={draft}
            placeholder={placeholder}
            spellCheck={false}
            onChange={(e) => onChange(e.target.value)}
            onBlur={onCommit}
            onKeyDown={(e) => {
              if (e.key === 'Enter') e.currentTarget.blur();
            }}
          />
        </SettingsField>
        <div className="pj-folder-row__actions">
          <Button variant="ghost" onClick={onPick}>
            Choose…
          </Button>
          <Button variant="ghost" disabled={!canClear} onClick={onClear}>
            Clear
          </Button>
        </div>
      </div>
      {error !== null && <InlineError>{error}</InlineError>}
    </>
  );
}
