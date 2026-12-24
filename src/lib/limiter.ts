/** Runs a task now, or queues it until a slot frees. Settles exactly like the task does. */
export type Limiter = <T>(task: () => Promise<T>) => Promise<T>;

/** At most `max` tasks in flight at once, started in call order. A rejected task frees its slot too. */
export function createLimiter(max: number): Limiter {
  let active = 0;
  const waiting: (() => void)[] = [];
  const release = (): void => {
    const next = waiting.shift();
    if (next) next(); // the slot is handed over, so `active` does not move
    else active -= 1;
  };
  return async (task) => {
    if (active < max) active += 1;
    else await new Promise<void>((resolve) => waiting.push(resolve));
    try {
      return await task();
    } finally {
      release();
    }
  };
}
