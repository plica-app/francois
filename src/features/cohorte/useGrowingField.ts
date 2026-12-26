// A textarea that grows with its text, up to its CSS `max-height`.

import { useLayoutEffect, useRef, type RefObject } from 'react';

const BORDERS = 2;

/** A new textarea, `value` or `reset` (which field this is) says when to measure again. */
export function useGrowingField(value: string, reset: string): RefObject<HTMLTextAreaElement> {
  const field = useRef<HTMLTextAreaElement>(null);
  const measured = useRef<{ el: HTMLTextAreaElement; value: string; reset: string } | null>(null);
  // Every render: a textarea can mount again with the same text.
  useLayoutEffect(() => {
    const el = field.current;
    const last = measured.current;
    if (!el || (last?.el === el && last.value === value && last.reset === reset)) return;
    measured.current = { el, value, reset };
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight + BORDERS}px`;
  });
  return field;
}
