import { describe, expect, it } from 'vitest';
import { createLimiter } from './limiter';

const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

describe('createLimiter', () => {
  it('never runs more than `max` tasks at once, and runs them all in order', async () => {
    const run = createLimiter(3);
    const started: number[] = [];
    let active = 0;
    let peak = 0;
    const results = await Promise.all(
      Array.from({ length: 20 }, (_, i) =>
        run(async () => {
          started.push(i);
          active += 1;
          peak = Math.max(peak, active);
          await tick();
          active -= 1;
          return i;
        }),
      ),
    );
    expect(peak).toBe(3);
    expect(started).toEqual(results);
    expect(results).toHaveLength(20);
  });

  it('frees the slot of a task that rejects or throws', async () => {
    const run = createLimiter(1);
    await expect(run(() => Promise.reject(new Error('no core')))).rejects.toThrow('no core');
    await expect(
      run(() => {
        throw new Error('sync');
      }),
    ).rejects.toThrow('sync');
    await expect(run(() => Promise.resolve('next'))).resolves.toBe('next');
  });
});
