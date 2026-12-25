// The headers of an address, or the variables of a command, in screen 83 (mcp-manager FR-46, FR-52).
// A value is hidden as it is typed. In a shared file it has to be a variable, or said not to be a secret.

import type { McpScope } from '../../../contract/common';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icon';
import { IconButton } from '../../ui/IconButton';
import FormField from './FormField';
import { newRow, suggestVariable, type FieldError, type ServerKind, type ValueRow } from './server-form';
import './server-form.css';

export interface ValueRowsProps {
  kind: ServerKind;
  rows: ValueRow[];
  onChange: (rows: ValueRow[]) => void;
  error: FieldError | undefined;
  scope: McpScope;
  serverName: string;
  /** *Only me, in `<project>`*, for a secret that may not be shared. Null when the scope cannot change. */
  keepPrivate: { label: string; choose: () => void } | null;
}

export default function ValueRows({ kind, rows, onChange, error, scope, serverName, keepPrivate }: ValueRowsProps): JSX.Element {
  const what = kind === 'address' ? 'Header' : 'Variable';
  const set = (key: number, over: Partial<ValueRow>) => onChange(rows.map((r) => (r.key === key ? { ...r, ...over } : r)));
  const same = (name: string) => error?.item !== undefined && name.trim().toLowerCase() === error.item.toLowerCase();
  // Two rows may have one name: the core refuses the second.
  const faulty = rows.filter((r) => same(r.name)).pop()?.key;

  return (
    <div className="mcp-form__rows" role="group" aria-label={kind === 'address' ? 'Headers' : 'Environment variables'}>
      {rows.map((row) => {
        const variable = row.kind === 'variable';
        const wrong = row.key === faulty ? error : undefined;
        const useVariable = () => set(row.key, { kind: 'variable', variable: row.variable || suggestVariable(kind, serverName, row.name) });
        return (
          <div key={row.key} className="mcp-form__row">
            <div className="mcp-form__row-fields">
              <FormField
                label={what}
                mono
                value={row.name}
                readOnly={row.stored}
                autoFocus={!row.stored && !row.name}
                placeholder={kind === 'address' ? 'X-Api-Key' : 'API_KEY'}
                onChange={(name) => set(row.key, { name })}
              />
              {variable ? (
                <FormField label="Taken from the variable" mono value={row.variable} onChange={(v) => set(row.key, { variable: v })} aria-invalid={wrong !== undefined || undefined} />
              ) : (
                <FormField
                  label="Value"
                  mono
                  secret={!row.notSecret}
                  value={row.value}
                  placeholder={row.stored ? 'Saved. Leave empty to keep it.' : undefined}
                  onChange={(value) => set(row.key, { value })}
                  aria-invalid={wrong !== undefined || undefined}
                />
              )}
              <IconButton size={24} title={`Remove ${row.name.trim() || `this ${what.toLowerCase()}`}`} onClick={() => onChange(rows.filter((r) => r.key !== row.key))}>
                <Icon name="x" size={14} />
              </IconButton>
            </div>
            {wrong && (
              <span className="mcp-form__hint mcp-form__hint--error" role="alert">
                {wrong.message}
              </span>
            )}
            <div className="mcp-form__row-options">
              {variable ? (
                <>
                  <span className="mcp-form__hint">
                    {scope === 'project' ? 'Each person sets' : 'Set'} {row.variable.trim() || 'it'} on {scope === 'project' ? 'their' : 'this'} machine.
                  </span>
                  <Button size="sm" variant="ghost" onClick={() => set(row.key, { kind: 'value' })}>
                    Type a value
                  </Button>
                </>
              ) : (
                <>
                  <label className="mcp-form__check">
                    <input type="checkbox" checked={row.notSecret} onChange={(e) => set(row.key, { notSecret: e.target.checked })} />
                    Not a secret
                  </label>
                  <Button size="sm" variant={wrong?.problem === 'secretInProject' ? 'secondary' : 'ghost'} onClick={useVariable}>
                    Use a variable
                  </Button>
                  {wrong?.problem === 'secretInProject' && keepPrivate && (
                    <Button size="sm" onClick={keepPrivate.choose}>
                      {keepPrivate.label}
                    </Button>
                  )}
                </>
              )}
            </div>
          </div>
        );
      })}
      {error && faulty === undefined && (
        <span className="mcp-form__hint mcp-form__hint--error" role="alert">
          {error.message}
        </span>
      )}
      <Button size="sm" className="mcp-form__add-row" onClick={() => onChange([...rows, newRow()])}>
        {kind === 'address' ? 'Add a header' : 'Add a variable'}
      </Button>
    </div>
  );
}
