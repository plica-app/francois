// When the field is measured (no DOM: the two React hooks are stood in for).
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useGrowingField } from './useGrowingField';

const refs: { current: unknown }[] = [];
let slot = 0;

vi.mock('react', () => ({
  useRef: (initial: unknown) => (refs[slot++] ??= { current: initial }),
  useLayoutEffect: (effect: () => void, deps?: unknown[]) => {
    // As React: an effect with dependencies runs again only when one of them changes.
    const last = (refs[slot++] ??= { current: undefined });
    const before = last.current as unknown[] | undefined;
    last.current = deps;
    if (!deps || !before || deps.some((d, i) => d !== before[i])) effect();
  },
}));

const textarea = () => ({ scrollHeight: 100, style: { height: '' } });

/** One render; React attaches `el` before the layout effects run. */
function useRender(el: ReturnType<typeof textarea> | null, value: string, reset = 'a') {
  slot = 0;
  refs[0] ??= { current: null };
  refs[0].current = el;
  useGrowingField(value, reset);
}

beforeEach(() => {
  refs.length = 0;
});

describe('useGrowingField', () => {
  it('measures a textarea mounted again with the kept text', () => {
    useRender(textarea(), 'kept');
    useRender(null, 'kept');
    const again = textarea();
    useRender(again, 'kept');
    expect(again.style.height).toBe('102px');
  });

  it('measures again when the text or the field changes, not on every render', () => {
    const el = textarea();
    useRender(el, 'one');
    el.scrollHeight = 200;
    useRender(el, 'one');
    expect(el.style.height).toBe('102px');
    useRender(el, 'two');
    expect(el.style.height).toBe('202px');
    el.scrollHeight = 300;
    useRender(el, 'two', 'b');
    expect(el.style.height).toBe('302px');
  });
});
