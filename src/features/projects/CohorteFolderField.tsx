// The project's optional *Claude folder for Cohorte tickets*: typed or picked, committed on blur
// like every Identity field, cleared with its own button. A refused path stays in the input. Under
// it, the folders of this computer that hold the project's tickets.

import { useDelayedFlag } from '../../lib/hooks/useDelayedFlag';
import { Button } from '../../ui/Button';
import { LOADER_DELAY_MS } from '../../ui/Loaders';
import { SettingsField } from '../../ui/Settings';
import { offerWords, type FolderOffers } from './cohorte-folder';
import { InlineError } from './InlineError';
import './project-settings.css';

const HELP = (
  <>
    The Claude folder where Cohorte keeps this project&apos;s tickets, for example <code className="pj-cohorte__example">~/.claude-perso</code>.
    Leave it empty to use the one of the project&apos;s account.
  </>
);

export function CohorteFolderField({
  draft,
  placeholder,
  canClear,
  error,
  offers,
  home,
  onChange,
  onCommit,
  onPick,
  onClear,
  onUse,
}: {
  draft: string;
  placeholder: string;
  canClear: boolean;
  error: string | null;
  offers: FolderOffers;
  home: string;
  onChange: (value: string) => void;
  onCommit: () => void;
  onPick: () => void;
  onClear: () => void;
  onUse: (path: string) => void;
}) {
  const looking = useDelayedFlag(offers.looking, LOADER_DELAY_MS);
  return (
    <div className="pj-cohorte">
      <div className="pj-folder-row">
        <SettingsField label="Claude folder for Cohorte tickets" hint={HELP}>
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
      <div className="pj-cohorte__offers" role="status">
        {looking && offers.looking && <p className="pj-cohorte__looking">Looking for this project&apos;s tickets…</p>}
        {offers.folders.map((folder) => {
          const words = offerWords(folder, home);
          return (
            <div key={folder.path} className="pj-cohorte__offer">
              <span className="pj-cohorte__words">
                <span className="pj-cohorte__fixed">{words.lead} </span>
                <code className="pj-cohorte__path" title={folder.path}>
                  {words.path}
                </code>
                {words.count !== null && <span className="pj-cohorte__fixed"> {words.count}</span>}
              </span>
              <Button variant="ghost" size="sm" onClick={() => onUse(folder.path)}>
                Use this folder
              </Button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
