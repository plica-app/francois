// A plain strip of tabs with no track, over one panel the caller draws with id `<idBase>-panel`. It has
// the look of `Tab`, and one tab stop: the arrows, Home and End move and select at once.

import { useEffect, useRef, type KeyboardEvent } from 'react';
import { tabClassName } from './Tab';
import { nextTab } from './tab-strip';
import './ui.css';

export interface StripTab<T extends string = string> {
  id: T;
  label: string;
  count?: number;
  /** What a screen reader says for `count`. */
  countLabel?: string;
}

interface TabStripProps<T extends string> {
  tabs: StripTab<T>[];
  selected: T;
  onSelect: (id: T) => void;
  idBase: string;
  label: string;
}

export function TabStrip<T extends string>({ tabs, selected, onSelect, idBase, label }: TabStripProps<T>): JSX.Element {
  const list = useRef<HTMLDivElement>(null);
  const button = (id: string) => list.current?.querySelector<HTMLElement>(`[data-tab="${id}"]`);

  useEffect(() => {
    list.current?.querySelector(`[data-tab="${selected}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [selected]);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const next = nextTab(
      e.key,
      tabs.map((t) => t.id),
      selected,
    );
    if (next === null) return;
    e.preventDefault();
    onSelect(next);
    button(next)?.focus();
  };

  return (
    <div ref={list} role="tablist" aria-label={label} className="tab-strip" onKeyDown={onKeyDown}>
      {tabs.map((t) => (
        <button
          key={t.id}
          type="button"
          role="tab"
          id={`${idBase}-tab-${t.id}`}
          data-tab={t.id}
          aria-selected={t.id === selected}
          aria-controls={`${idBase}-panel`}
          tabIndex={t.id === selected ? 0 : -1}
          className={tabClassName(t.id === selected)}
          onClick={() => onSelect(t.id)}
        >
          <span className="tab__label">{t.label}</span>
          {!!t.count && (
            <>
              <span className="tab__count" aria-hidden>
                {t.count}
              </span>
              <span className="sr-only">{t.countLabel ?? t.count}</span>
            </>
          )}
        </button>
      ))}
    </div>
  );
}
