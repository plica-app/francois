// Screen 83, the Catalog tab (mcp-manager FR-52): the core's `mcp_registry` list. Picking a server
// fills in the Command or Address form; what is not a secret is asked here first, because it goes in
// the middle of the command.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import type { McpRegistryEntry } from '../../../contract/mcp-panel';
import { mcpRegistry } from '../../lib/api';
import { useMounted } from '../../lib/hooks/useMounted';
import { Button } from '../../ui/Button';
import { LoaderCaret } from '../../ui/Loaders';
import FormField from './FormField';
import { catalogParams, prefillOf, type CatalogPrefill } from './server-form';
import './server-form.css';

export default function CatalogTab({ onPick }: { onPick: (prefill: CatalogPrefill) => void }): JSX.Element {
  const [entries, setEntries] = useState<McpRegistryEntry[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [entry, setEntry] = useState<McpRegistryEntry | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [checked, setChecked] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const mounted = useMounted();

  useEffect(() => {
    void mcpRegistry().then(
      (res) => {
        if (!mounted.current) return;
        if (res.ok) setEntries(res.data);
        else setFailed(true);
      },
      () => mounted.current && setFailed(true),
    );
  }, [mounted]);

  if (failed) return <p className="mcp-form__text">Francois could not read its catalog. Address and Command still work.</p>;
  if (!entries) return <LoaderCaret label="Reading the catalog" />;

  if (entry) {
    const params = catalogParams(entry);
    const missing = (key: string, required: boolean) => required && !(values[key] ?? '').trim();
    const next = () => {
      setChecked(true);
      if (!params.some((p) => missing(p.key, p.required))) onPick(prefillOf(entry, values));
    };
    return (
      <>
        <p className="mcp-form__text">
          <strong>{entry.name}</strong> · {entry.description}
        </p>
        {params.map((p, i) => (
          <FormField
            key={p.key}
            label={p.required ? p.label : `${p.label}, if you need it`}
            mono
            autoFocus={i === 0}
            value={values[p.key] ?? ''}
            error={checked && missing(p.key, p.required) ? 'This server needs it.' : undefined}
            onChange={(v) => setValues({ ...values, [p.key]: v })}
            // The window's own form adds a server; nothing is ready for that yet.
            onKeyDown={(e) => {
              if (e.key !== 'Enter') return;
              e.preventDefault();
              next();
            }}
          />
        ))}
        <div className="mcp-form__footer">
          <Button variant="ghost" onClick={() => setEntry(null)}>
            Back
          </Button>
          <Button variant="primary" onClick={next}>
            Continue
          </Button>
        </div>
      </>
    );
  }

  const choose = (picked: McpRegistryEntry) => {
    if (catalogParams(picked).length === 0) return onPick(prefillOf(picked, {}));
    setValues({});
    setChecked(false);
    setEntry(picked);
  };
  const move = (e: KeyboardEvent) => {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const rows = [...(list.current?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
    rows[rows.indexOf(document.activeElement as HTMLButtonElement) + step]?.focus();
  };

  if (entries.length === 0) return <p className="mcp-form__text">The catalog is empty. Use Address or Command.</p>;
  return (
    <div ref={list} className="mcp-form__box" role="group" aria-label="Catalog" onKeyDown={move}>
      {entries.map((e) => (
        <button key={e.name} type="button" className="mcp-form__option" onClick={() => choose(e)}>
          <span className="mcp-form__option-title">{e.name}</span>
          <span className="mcp-form__option-detail">{e.description}</span>
        </button>
      ))}
    </div>
  );
}
